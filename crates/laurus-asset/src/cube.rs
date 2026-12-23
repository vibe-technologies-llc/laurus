use std::path::Path;

use laurus_color::{GradingTable, Runs};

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
const RANGES: [&str; 2] = ["LUT_1D_INPUT_RANGE", "LUT_3D_INPUT_RANGE"];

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
    size: Option<(Runs, u32)>,
    wanted: u32,
    reads: [[f32; 3]; 2],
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

impl Reading {
    const fn new() -> Self {
        Self {
            size: None,
            wanted: 0,
            reads: [[0.0; 3], [1.0; 3]],
            nodes: Vec::new(),
        }
    }

    fn sized(&mut self, runs: Runs, size: u32) -> std::result::Result<(), Garbled> {
        if self.size.is_some() {
            return Err(Garbled::TwoSizes);
        }

        self.size = Some((runs, size));
        self.wanted = match runs {
            Runs::AlongEachChannel => size,
            Runs::ThroughACube => size.pow(3),
        };

        Ok(())
    }

    fn takes(&mut self, line: &str) -> std::result::Result<(), Garbled> {
        let mut words = line.split_whitespace();

        let Some(first) = words.clone().next().filter(|word| !word.starts_with('#')) else {
            return Ok(());
        };

        if is_a_number(first) {
            if self.size.is_none() {
                return Err(Garbled::NoSize);
            }

            if self.nodes.len() == self.wanted as usize {
                return Err(Garbled::TooManyNodes);
            }

            self.nodes.push(numbers_of(words)?);

            return Ok(());
        }

        words.next();

        match first {
            TITLE => {}

            SIZE_ALONG_EACH_CHANNEL => {
                self.sized(
                    Runs::AlongEachChannel,
                    size_of(words, MOST_ALONG_A_CHANNEL)?,
                )?;
            }

            SIZE_THROUGH_A_CUBE => {
                self.sized(Runs::ThroughACube, size_of(words, MOST_ACROSS_A_CUBE)?)?;
            }

            DOMAIN_FROM => self.reads[0] = numbers_of(words)?,
            DOMAIN_UP_TO => self.reads[1] = numbers_of(words)?,

            word if RANGES.contains(&word) => {
                let range: [f32; 2] = numbers_of(words)?;

                self.reads = range.map(|end| [end; 3]);
            }

            _ => return Err(Garbled::Word),
        }

        Ok(())
    }

    fn whole(self) -> std::result::Result<GradingTable, Garbled> {
        let (runs, size) = self.size.ok_or(Garbled::NoSize)?;
        let [from, up_to] = self.reads;

        let still_to_come = self.wanted - self.nodes.len() as u32;

        if still_to_come > 0 {
            return Err(Garbled::TooFewNodes(still_to_come));
        }

        if (0..3).any(|channel| up_to[channel] - from[channel] < LEAST_SPAN) {
            return Err(Garbled::SpansNothing);
        }

        GradingTable::of(runs, size, self.reads, self.nodes).ok_or(Garbled::SpansNothing)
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

    use super::{Garbled, SIZE_ALONG_EACH_CHANNEL, SIZE_THROUGH_A_CUBE, read};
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

    pub(crate) fn written(table: &GradingTable) -> String {
        let word = match table.runs() {
            Runs::AlongEachChannel => SIZE_ALONG_EACH_CHANNEL,
            Runs::ThroughACube => SIZE_THROUGH_A_CUBE,
        };
        let [from, up_to] = table.reads();
        let row = |[red, green, blue]: [f32; 3]| format!("{red} {green} {blue}");

        let mut text = format!(
            "{word} {}\nDOMAIN_MIN {}\nDOMAIN_MAX {}\n",
            table.across(),
            row(from),
            row(up_to)
        );

        for node in table.nodes() {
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
    fn a_damaged_table_says_in_which_line_and_what_is_wrong() {
        for (text, line, why) in [
            ("", 0, Garbled::NoSize),
            ("0 0 0", 1, Garbled::NoSize),
            ("LUT_3D_SIZE 1", 1, Garbled::Size(1)),
            ("LUT_3D_SIZE 130", 1, Garbled::Size(130)),
            ("LUT_1D_SIZE 4000000000", 1, Garbled::Size(4_000_000_000)),
            ("LUT_3D_SIZE two", 1, Garbled::Numbers),
            ("LUT_1D_SIZE 2\nLUT_3D_SIZE 2", 2, Garbled::TwoSizes),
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
            ("LUT_IN_VIDEO_RANGE", 1, Garbled::Word),
        ] {
            assert_eq!(garbled(text), (line, why), "{text}");
        }
    }
}
