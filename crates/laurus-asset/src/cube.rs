use std::path::Path;

use laurus_color::{GradingTable, Runs, full_of_video};

use crate::{
    error::{Error, Result},
    files,
};

const MOST_BYTES: u64 = 96 << 20;
const MOST_ALONG_A_CHANNEL: u32 = 65_536;
const MOST_ACROSS_A_CUBE: u32 = 129;
const FEWEST: u32 = 2;
const FARTHEST_FROM_NOTHING: f32 = 65_504.0;
const LEAST_SPAN: f32 = 1e-4;
const BYTE_ORDER_MARK: char = '\u{feff}';

const TITLE: &str = "TITLE";
const SIZE_ALONG_EACH_CHANNEL: &str = "LUT_1D_SIZE";
const SIZE_THROUGH_A_CUBE: &str = "LUT_3D_SIZE";
const DOMAIN_FROM: &str = "DOMAIN_MIN";
const DOMAIN_UP_TO: &str = "DOMAIN_MAX";
const RANGE_OF_THE_CURVE: &str = "LUT_1D_INPUT_RANGE";
const RANGE_OF_THE_CUBE: &str = "LUT_3D_INPUT_RANGE";
const READS_VIDEO: &str = "LUT_IN_VIDEO_RANGE";
const GIVES_VIDEO: &str = "LUT_OUT_VIDEO_RANGE";
const UNLESS_IT_SAYS: [[f32; 3]; 2] = [[0.0; 3], [1.0; 3]];

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Garbled {
    #[error("a word that is none of a table's")]
    Word,
    #[error("something else than the numbers that belong there")]
    Numbers,
    #[error("a number that is not finite or beyond {FARTHEST_FROM_NOTHING}")]
    TooFar,
    #[error("a second size")]
    TwoSizes,
    #[error("a table of {0} nodes across, which is too few or too many")]
    Size(u32),
    #[error("nodes before their size")]
    NoSize,
    #[error("a table that reads from no less than it reads up to")]
    SpansNothing,
    #[error("more nodes than its size says")]
    TooManyNodes,
    #[error("the end, with {0} nodes still to come")]
    TooFewNodes(u32),
}

struct Reading {
    curve: Option<u32>,
    cube: Option<u32>,
    reads_of_the_only_one: [[f32; 3]; 2],
    reads_of_the_curve: [[f32; 3]; 2],
    reads_of_the_cube: [[f32; 3]; 2],
    reads_video: bool,
    gives_video: bool,
    nodes: Vec<[f32; 3]>,
}

fn numbers_of<'a, const COUNT: usize>(
    words: impl Iterator<Item = &'a str>,
) -> std::result::Result<[f32; COUNT], Garbled> {
    let mut numbers = [0.0; COUNT];
    let mut found = 0;

    for word in words {
        let number: f32 = word.parse().map_err(|_| Garbled::Numbers)?;

        if !number.is_finite() || number.abs() > FARTHEST_FROM_NOTHING {
            return Err(Garbled::TooFar);
        }

        *numbers.get_mut(found).ok_or(Garbled::Numbers)? = number;
        found += 1;
    }

    if found == COUNT {
        Ok(numbers)
    } else {
        Err(Garbled::Numbers)
    }
}

fn size_of<'a>(
    mut words: impl Iterator<Item = &'a str>,
    most: u32,
) -> std::result::Result<u32, Garbled> {
    let size = words
        .next()
        .and_then(|word| word.parse().ok())
        .filter(|_| words.next().is_none())
        .ok_or(Garbled::Numbers)?;

    if (FEWEST..=most).contains(&size) {
        Ok(size)
    } else {
        Err(Garbled::Size(size))
    }
}

fn is_a_number(word: &str) -> bool {
    word.starts_with(|letter: char| letter.is_ascii_digit() || "+-.".contains(letter))
}

fn alone(word: Option<&str>) -> std::result::Result<bool, Garbled> {
    match word {
        None => Ok(true),
        Some(_) => Err(Garbled::Numbers),
    }
}

fn within_reach<'a>(
    numbers: impl IntoIterator<Item = &'a [f32; 3]>,
) -> std::result::Result<(), Garbled> {
    let is_within = numbers
        .into_iter()
        .flatten()
        .all(|number| number.abs() <= FARTHEST_FROM_NOTHING);

    if is_within {
        Ok(())
    } else {
        Err(Garbled::TooFar)
    }
}

fn table_of(
    runs: Runs,
    across: u32,
    reads: [[f32; 3]; 2],
    nodes: Vec<[f32; 3]>,
) -> std::result::Result<GradingTable, Garbled> {
    let [from, up_to] = reads;

    within_reach(&reads)?;
    within_reach(&nodes)?;

    if (0..3).any(|channel| up_to[channel] - from[channel] < LEAST_SPAN) {
        return Err(Garbled::SpansNothing);
    }

    GradingTable::of(runs, across, reads, nodes).ok_or(Garbled::SpansNothing)
}

impl Reading {
    const fn new() -> Self {
        Self {
            curve: None,
            cube: None,
            reads_of_the_only_one: UNLESS_IT_SAYS,
            reads_of_the_curve: UNLESS_IT_SAYS,
            reads_of_the_cube: UNLESS_IT_SAYS,
            reads_video: false,
            gives_video: false,
            nodes: Vec::new(),
        }
    }

    fn wanted(&self) -> u32 {
        self.curve.unwrap_or(0) + self.cube.map_or(0, |across| across.pow(3))
    }

    fn takes(&mut self, line: &str) -> std::result::Result<(), Garbled> {
        let mut words = line.split_whitespace();

        let Some(first) = words.clone().next().filter(|word| !word.starts_with('#')) else {
            return Ok(());
        };

        if is_a_number(first) {
            if self.wanted() == 0 {
                return Err(Garbled::NoSize);
            }

            if self.nodes.len() == self.wanted() as usize {
                return Err(Garbled::TooManyNodes);
            }

            self.nodes.push(numbers_of(words)?);

            return Ok(());
        }

        words.next();

        match first {
            TITLE => {}

            SIZE_ALONG_EACH_CHANNEL => {
                let size = size_of(words, MOST_ALONG_A_CHANNEL)?;

                if self.curve.replace(size).is_some() {
                    return Err(Garbled::TwoSizes);
                }
            }

            SIZE_THROUGH_A_CUBE => {
                let size = size_of(words, MOST_ACROSS_A_CUBE)?;

                if self.cube.replace(size).is_some() {
                    return Err(Garbled::TwoSizes);
                }
            }

            DOMAIN_FROM => {
                let from = numbers_of(words)?;

                self.reads_of_the_only_one[0] = from;
                self.reads_of_the_curve[0] = from;
            }

            DOMAIN_UP_TO => {
                let up_to = numbers_of(words)?;

                self.reads_of_the_only_one[1] = up_to;
                self.reads_of_the_curve[1] = up_to;
            }

            RANGE_OF_THE_CURVE => {
                let range = numbers_of::<2>(words)?.map(|end| [end; 3]);

                self.reads_of_the_only_one = range;
                self.reads_of_the_curve = range;
            }

            RANGE_OF_THE_CUBE => {
                let range = numbers_of::<2>(words)?.map(|end| [end; 3]);

                self.reads_of_the_only_one = range;
                self.reads_of_the_cube = range;
            }

            READS_VIDEO => self.reads_video = alone(words.next())?,
            GIVES_VIDEO => self.gives_video = alone(words.next())?,

            _ => return Err(Garbled::Word),
        }

        Ok(())
    }

    fn whole(mut self) -> std::result::Result<GradingTable, Garbled> {
        if self.wanted() == 0 {
            return Err(Garbled::NoSize);
        }

        let still_to_come = self.wanted() - self.nodes.len() as u32;

        if still_to_come > 0 {
            return Err(Garbled::TooFewNodes(still_to_come));
        }

        let in_full = |reads: [[f32; 3]; 2]| {
            if self.reads_video {
                reads.map(|side| side.map(full_of_video))
            } else {
                reads
            }
        };

        if self.gives_video {
            let of_the_last_stage = match self.cube {
                Some(_) => self.curve.unwrap_or(0) as usize,
                None => 0,
            };

            for node in &mut self.nodes[of_the_last_stage..] {
                *node = node.map(full_of_video);
            }
        }

        match (self.curve, self.cube) {
            (Some(along), Some(across)) => {
                let through = self.nodes.split_off(along as usize);
                let curve = table_of(
                    Runs::AlongEachChannel,
                    along,
                    in_full(self.reads_of_the_curve),
                    self.nodes,
                )?;
                let cube = table_of(Runs::ThroughACube, across, self.reads_of_the_cube, through)?;

                cube.after(curve).ok_or(Garbled::TwoSizes)
            }

            (Some(along), None) => table_of(
                Runs::AlongEachChannel,
                along,
                in_full(self.reads_of_the_only_one),
                self.nodes,
            ),

            (None, Some(across)) => table_of(
                Runs::ThroughACube,
                across,
                in_full(self.reads_of_the_only_one),
                self.nodes,
            ),

            (None, None) => Err(Garbled::NoSize),
        }
    }
}

pub(crate) fn read(bytes: &[u8]) -> Result<GradingTable> {
    let text = String::from_utf8_lossy(bytes);
    let mut reading = Reading::new();
    let mut last = 0;

    for (number, line) in (1..).zip(text.trim_start_matches(BYTE_ORDER_MARK).lines()) {
        reading
            .takes(line)
            .map_err(|why| Error::GarbledTable { line: number, why })?;
        last = number;
    }

    reading
        .whole()
        .map_err(|why| Error::GarbledTable { line: last, why })
}

pub fn grading_table(path: &Path) -> Result<GradingTable> {
    let reading = |source| Error::Reading {
        path: path.to_owned(),
        source,
    };
    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            bytes,
            most: MOST_BYTES,
        });
    }

    read(&files::read(path).map_err(reading)?)
}

#[cfg(test)]
pub(crate) mod tests {
    use std::fmt::Write as _;

    use laurus_color::{GradingTable, Runs};

    use super::{Garbled, RANGE_OF_THE_CUBE, SIZE_ALONG_EACH_CHANNEL, SIZE_THROUGH_A_CUBE, read};
    use crate::error::Error;

    pub(crate) const A_CUBE: &str = "\u{feff}TITLE \"warm # dusk\"\r
# made by hand\r
LUT_3D_SIZE 2\r
DOMAIN_MIN 0.0 0.0 0.0\r
DOMAIN_MAX 1.0 1.0 2.0\r
\r
0 0 0\r
1 0 0\r
0 1 0\r
1 1 0\r
0 0 .5\r
1 0 5e-1\r
0 1 +0.5\r
1 1 0.5\r
";
    pub(crate) const CURVES: &str = "LUT_1D_SIZE 3
LUT_1D_INPUT_RANGE -0.5 1.5
0.0 0.1 0.2
0.5 0.5 0.5
1.0 0.9 0.8
";

    pub(crate) const BOTH: &str = "LUT_1D_SIZE 2
LUT_3D_SIZE 2
LUT_3D_INPUT_RANGE -1 2
LUT_1D_INPUT_RANGE 0 4
0 0 0
1 0.5 0.25
0 0 0
1 0 0
0 1 0
1 1 0
0 0 1
1 0 1
0 1 1
1 1 1
";

    fn row([red, green, blue]: [f32; 3]) -> String {
        format!("{red} {green} {blue}")
    }

    fn domain(table: &GradingTable) -> String {
        let [from, up_to] = table.reads();

        format!("DOMAIN_MIN {}\nDOMAIN_MAX {}\n", row(from), row(up_to))
    }

    pub(crate) fn written(table: &GradingTable) -> String {
        let word = match table.runs() {
            Runs::AlongEachChannel => SIZE_ALONG_EACH_CHANNEL,
            Runs::ThroughACube => SIZE_THROUGH_A_CUBE,
        };
        let mut text = format!("{word} {}\n", table.across());

        match table.curve() {
            None => text.push_str(&domain(table)),

            Some(curve) => {
                let [[from, ..], [up_to, ..]] = table.reads();

                writeln!(text, "{SIZE_ALONG_EACH_CHANNEL} {}", curve.across()).ok();
                writeln!(text, "{RANGE_OF_THE_CUBE} {from} {up_to}").ok();
                text.push_str(&domain(curve));
            }
        }

        let first = table.curve().map_or(&[][..], GradingTable::nodes);

        for node in first.iter().chain(table.nodes()) {
            writeln!(text, "{}", row(*node)).ok();
        }

        text
    }

    fn garbled(text: &str) -> (u32, Garbled) {
        match read(text.as_bytes()) {
            Err(Error::GarbledTable { line, why }) => (line, why),
            read => panic!("{read:?}"),
        }
    }

    #[test]
    fn a_cube_is_read_red_first_with_its_title_its_notes_and_its_domain() {
        let table = read(A_CUBE.as_bytes()).expect("a table");

        assert_eq!((table.runs(), table.across()), (Runs::ThroughACube, 2));
        assert_eq!(table.reads(), [[0.0; 3], [1.0, 1.0, 2.0]]);
        assert_eq!(table.nodes()[1], [1.0, 0.0, 0.0]);
        assert_eq!(table.nodes()[4], [0.0, 0.0, 0.5]);
        assert_eq!(
            read(written(&table).as_bytes()).expect("the same table"),
            table
        );
    }

    #[test]
    fn a_curve_for_each_channel_is_read_with_the_range_it_is_over() {
        let table = read(CURVES.as_bytes()).expect("a table");

        assert_eq!((table.runs(), table.across()), (Runs::AlongEachChannel, 3));
        assert_eq!(table.reads(), [[-0.5; 3], [1.5; 3]]);
        assert_eq!(table.nodes()[2], [1.0, 0.9, 0.8]);
    }

    #[test]
    fn a_curve_before_a_cube_is_read_with_its_own_range_and_its_rows_first() {
        let table = read(BOTH.as_bytes()).expect("a table");
        let curve = table.curve().expect("a curve");

        assert_eq!((curve.runs(), curve.across()), (Runs::AlongEachChannel, 2));
        assert_eq!(curve.reads(), [[0.0; 3], [4.0; 3]]);
        assert_eq!(curve.nodes(), [[0.0; 3], [1.0, 0.5, 0.25]]);

        assert_eq!((table.runs(), table.across()), (Runs::ThroughACube, 2));
        assert_eq!(table.reads(), [[-1.0; 3], [2.0; 3]]);
        assert_eq!(table.nodes()[1], [1.0, 0.0, 0.0]);
        assert_eq!(table.nodes().len(), 8);

        assert_eq!(
            read(written(&table).as_bytes()).expect("the same table"),
            table
        );
    }

    #[test]
    fn a_cube_said_before_its_curve_still_has_the_rows_of_the_curve_first() {
        let turned = BOTH.replacen(
            "LUT_1D_SIZE 2\nLUT_3D_SIZE 2",
            "LUT_3D_SIZE 2\nLUT_1D_SIZE 2",
            1,
        );

        assert_ne!(turned, BOTH);
        assert_eq!(
            read(turned.as_bytes()).expect("a table"),
            read(BOTH.as_bytes()).expect("a table")
        );
    }

    #[test]
    fn a_domain_said_beside_both_is_that_of_the_curve_which_is_read_first() {
        let text = format!("{BOTH}DOMAIN_MIN -2 -3 -4\nDOMAIN_MAX 5 6 7\n");

        let table = read(text.as_bytes()).expect("a table");

        assert_eq!(
            table.curve().expect("a curve").reads(),
            [[-2.0, -3.0, -4.0], [5.0, 6.0, 7.0]]
        );
        assert_eq!(table.reads(), [[-1.0; 3], [2.0; 3]]);
    }

    #[test]
    fn a_table_that_reads_video_codes_has_the_range_read_first_in_full_ones() {
        let video = |code: f32| (code * 1023.0 - 64.0) / 876.0;

        let one = read(format!("LUT_IN_VIDEO_RANGE\n{CURVES}").as_bytes()).expect("a table");
        let two = read(format!("LUT_IN_VIDEO_RANGE\n{BOTH}").as_bytes()).expect("a table");

        assert_eq!(one.reads(), [[video(-0.5); 3], [video(1.5); 3]]);
        assert_eq!(one.nodes()[2], [1.0, 0.9, 0.8]);
        assert_eq!(
            two.curve().expect("a curve").reads(),
            [[video(0.0); 3], [video(4.0); 3]]
        );
        assert_eq!(two.reads(), [[-1.0; 3], [2.0; 3]]);
    }

    #[test]
    fn a_table_that_gives_video_codes_has_the_nodes_of_its_last_stage_in_full_ones() {
        let video = |code: f32| (code * 1023.0 - 64.0) / 876.0;

        let one = read(format!("{CURVES}LUT_OUT_VIDEO_RANGE\n").as_bytes()).expect("a table");
        let two = read(format!("LUT_OUT_VIDEO_RANGE\n{BOTH}").as_bytes()).expect("a table");

        assert_eq!(one.reads(), [[-0.5; 3], [1.5; 3]]);
        assert_eq!(one.nodes()[2], [1.0, 0.9, 0.8].map(video));
        assert_eq!(two.curve().expect("a curve").nodes()[1], [1.0, 0.5, 0.25]);
        assert_eq!(two.nodes()[1], [1.0, 0.0, 0.0].map(video));
    }

    #[test]
    fn a_damaged_table_with_a_curve_and_a_cube_says_what_is_wrong() {
        let short = BOTH.strip_suffix("1 1 1\n").expect("a last row");
        let long = format!("{BOTH}1 1 1\n");

        assert_eq!(garbled(short), (13, Garbled::TooFewNodes(1)));
        assert_eq!(garbled(&long), (15, Garbled::TooManyNodes));
    }

    #[test]
    fn a_damaged_table_says_in_which_line_and_what_is_wrong() {
        for (text, line, why) in [
            ("", 0, Garbled::NoSize),
            ("0 0 0", 1, Garbled::NoSize),
            ("LUT_3D_SIZE 1", 1, Garbled::Size(1)),
            ("LUT_3D_SIZE 130", 1, Garbled::Size(130)),
            ("LUT_1D_SIZE 4000000000", 1, Garbled::Size(4_000_000_000)),
            ("LUT_3D_SIZE two", 1, Garbled::Numbers),
            ("LUT_1D_SIZE 2\nLUT_1D_SIZE 2", 2, Garbled::TwoSizes),
            ("LUT_3D_SIZE 2\nLUT_3D_SIZE 3", 2, Garbled::TwoSizes),
            ("LUT_1D_SIZE 2\nLUT_3D_SIZE 2", 2, Garbled::TooFewNodes(10)),
            ("LUT_1D_SIZE 2\n0 0 0", 2, Garbled::TooFewNodes(1)),
            ("LUT_1D_SIZE 2\n0 0 0\n0 0", 3, Garbled::Numbers),
            ("LUT_1D_SIZE 2\n0 0 0\n0 0 0 0", 3, Garbled::Numbers),
            ("LUT_1D_SIZE 2\n0 0 0\n0 0 1e39", 3, Garbled::TooFar),
            ("LUT_1D_SIZE 2\n0 0 0\nnan 0 0", 3, Garbled::Word),
            (
                "LUT_1D_SIZE 2\n0 0 0\n0 0 0\n0 0 0",
                4,
                Garbled::TooManyNodes,
            ),
            (
                "LUT_1D_SIZE 2\nDOMAIN_MAX 1 0 1\n0 0 0\n0 0 0",
                4,
                Garbled::SpansNothing,
            ),
            ("LUT_IN_VIDEO_RANGE", 1, Garbled::NoSize),
            ("LUT_IN_VIDEO_RANGE 1", 1, Garbled::Numbers),
            ("LUT_OUT_VIDEO_RANGE 0 1", 1, Garbled::Numbers),
            (
                "LUT_OUT_VIDEO_RANGE\nLUT_1D_SIZE 2\n0 0 0\n65504 0 0",
                4,
                Garbled::TooFar,
            ),
        ] {
            assert_eq!(garbled(text), (line, why), "{text}");
        }
    }
}
