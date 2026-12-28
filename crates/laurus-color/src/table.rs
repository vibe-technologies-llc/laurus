use crate::{
    developing::CONTRAST,
    grade::{BRIGHTEST_GRADED, brightest_of, contrasted},
    matrix::Matrix,
    primaries::{Chromaticity, Primaries},
    transfer::Transfer,
};

const LEAST_LIGHT_A_TABLE_ENDS_AT: f64 = 1e-6;
const MOST_CODE_OF_TEN_BITS: f32 = 1023.0;
const BLACK_OF_VIDEO_IN_TEN_BITS: f32 = 64.0;
const SPAN_OF_VIDEO_IN_TEN_BITS: f32 = 876.0;
const D60_OF_THE_ACADEMY: Chromaticity = Chromaticity::at(0.32168, 0.33767);
const AP1: Primaries = Primaries {
    red: Chromaticity::at(0.713, 0.293),
    green: Chromaticity::at(0.165, 0.830),
    blue: Chromaticity::at(0.128, 0.044),
    white: D60_OF_THE_ACADEMY,
};
const ALEXA_WIDE_GAMUT: Primaries = Primaries {
    red: Chromaticity::at(0.6840, 0.3130),
    green: Chromaticity::at(0.2210, 0.8480),
    blue: Chromaticity::at(0.0861, -0.1020),
    white: Chromaticity::D65,
};
const STOPS_OF_ACES_CCT: f64 = 17.52;
const STOPS_BELOW_ONE_OF_ACES_CCT: f64 = 9.72;
const ACES_CCT: LogCurve = LogCurve {
    cut: 0.007_812_5,
    a: 1.0,
    b: 0.0,
    c: std::f64::consts::LOG2_10 / STOPS_OF_ACES_CCT,
    d: STOPS_BELOW_ONE_OF_ACES_CCT / STOPS_OF_ACES_CCT,
    e: 10.540_237_741_654_5,
    f: 0.072_905_534_195_835_5,
};
const LOG_C3_AT_800: LogCurve = LogCurve {
    cut: 0.010_591,
    a: 5.555_556,
    b: 0.052_272,
    c: 0.247_190,
    d: 0.385_537,
    e: 5.367_655,
    f: 0.092_809,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogCurve {
    pub cut: f64,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expects {
    FinishedPicture,
    AcesCct,
    LogC3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runs {
    AlongEachChannel,
    ThroughACube,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GradingTable {
    curve: Option<Box<GradingTable>>,
    runs: Runs,
    across: u32,
    reads: [[f32; 3]; 2],
    nodes: Vec<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub into_it: Matrix,
    pub out_of_it: Matrix,
    pub least: [f64; 3],
    pub most: [f64; 3],
    pub curve: Option<LogCurve>,
}

impl LogCurve {
    fn encoded(self, light: f64) -> f64 {
        if light > self.cut {
            self.c * (self.a * light + self.b).log10() + self.d
        } else {
            self.e * light + self.f
        }
    }

    fn decoded(self, code: f64) -> f64 {
        if code > self.e * self.cut + self.f {
            (10.0_f64.powf((code - self.d) / self.c) - self.b) / self.a
        } else {
            (code - self.f) / self.e
        }
    }
}

impl Expects {
    pub const fn curve(self) -> Option<LogCurve> {
        match self {
            Self::FinishedPicture => None,
            Self::AcesCct => Some(ACES_CCT),
            Self::LogC3 => Some(LOG_C3_AT_800),
        }
    }

    const fn primaries(self) -> Primaries {
        match self {
            Self::FinishedPicture => Primaries::BT709,
            Self::AcesCct => AP1,
            Self::LogC3 => ALEXA_WIDE_GAMUT,
        }
    }

    pub fn encoded(self, light: f64) -> f64 {
        self.curve().map_or_else(
            || Transfer::Srgb.encoded(light),
            |curve| curve.encoded(light),
        )
    }

    pub fn decoded(self, code: f64) -> f64 {
        self.curve()
            .map_or_else(|| Transfer::Srgb.decoded(code), |curve| curve.decoded(code))
            .clamp(-BRIGHTEST_GRADED, BRIGHTEST_GRADED)
    }
}

pub fn full_of_video(code: f32) -> f32 {
    (code * MOST_CODE_OF_TEN_BITS - BLACK_OF_VIDEO_IN_TEN_BITS) / SPAN_OF_VIDEO_IN_TEN_BITS
}

impl GradingTable {
    pub fn of(
        runs: Runs,
        across: u32,
        [from, up_to]: [[f32; 3]; 2],
        nodes: Vec<[f32; 3]>,
    ) -> Option<Self> {
        let wanted = match runs {
            Runs::AlongEachChannel => Some(across),
            Runs::ThroughACube => across.checked_pow(3),
        };
        let is_finite = [from, up_to]
            .iter()
            .chain(&nodes)
            .flatten()
            .all(|number| number.is_finite());

        let spans_something = from.iter().zip(up_to).all(|(from, up_to)| *from < up_to);
        let is_whole = across >= 2 && wanted.is_some_and(|wanted| wanted as usize == nodes.len());

        (is_finite && spans_something && is_whole).then_some(Self {
            curve: None,
            runs,
            across,
            reads: [from, up_to],
            nodes,
        })
    }

    pub fn after(self, curve: Self) -> Option<Self> {
        let is_a_curve = curve.runs == Runs::AlongEachChannel && curve.curve.is_none();
        let is_a_bare_cube = self.runs == Runs::ThroughACube && self.curve.is_none();

        (is_a_curve && is_a_bare_cube).then(|| Self {
            curve: Some(Box::new(curve)),
            ..self
        })
    }

    pub fn curve(&self) -> Option<&Self> {
        self.curve.as_deref()
    }

    pub const fn runs(&self) -> Runs {
        self.runs
    }

    pub const fn across(&self) -> u32 {
        self.across
    }

    pub const fn reads(&self) -> [[f32; 3]; 2] {
        self.reads
    }

    pub fn nodes(&self) -> &[[f32; 3]] {
        &self.nodes
    }

    pub fn laid_for(&self, expects: Expects) -> Option<Laid> {
        let read_first = self.curve().unwrap_or(self);
        let [least, most] = read_first
            .reads
            .map(|code| code.map(|code| expects.decoded(f64::from(code))));

        Some(Laid {
            into_it: Primaries::WORKING.adapted_to(expects.primaries())?,
            out_of_it: expects.primaries().adapted_to(Primaries::WORKING)?,
            least,
            most: most.map(|most| most.max(LEAST_LIGHT_A_TABLE_ENDS_AT)),
            curve: expects.curve(),
        })
    }

    fn node(&self, at: usize) -> [f64; 3] {
        self.nodes[at].map(f64::from)
    }

    pub fn gives(&self, code: [f64; 3]) -> [f64; 3] {
        let code = self.curve().map_or(code, |curve| curve.gives(code));
        let [from, up_to] = self.reads.map(|side| side.map(f64::from));
        let last = f64::from(self.across - 1);

        let along = [0, 1, 2].map(|channel| {
            let share = (code[channel] - from[channel]) / (up_to[channel] - from[channel]);

            share.clamp(0.0, 1.0) * last
        });

        let low = along.map(|along| (along as usize).min(self.across as usize - 2));
        let part = [0, 1, 2].map(|channel| along[channel] - low[channel] as f64);

        match self.runs {
            Runs::AlongEachChannel => [0, 1, 2].map(|channel| {
                let [here, next] = [0, 1].map(|step| self.node(low[channel] + step)[channel]);

                here + (next - here) * part[channel]
            }),

            Runs::ThroughACube => self.within_the_cube(low, part),
        }
    }

    fn within_the_cube(&self, low: [usize; 3], part: [f64; 3]) -> [f64; 3] {
        let across = self.across as usize;
        let steps = [1, across, across * across];
        let mut axes = [0, 1, 2];

        axes.sort_by(|one, other| part[*other].total_cmp(&part[*one]));

        let [first, second, third] = axes.map(|axis| (steps[axis], part[axis]));
        let begins: usize = low.iter().zip(steps).map(|(low, step)| low * step).sum();

        let corners = [
            (begins, 1.0 - first.1),
            (begins + first.0, first.1 - second.1),
            (begins + first.0 + second.0, second.1 - third.1),
            (begins + first.0 + second.0 + third.0, third.1),
        ];

        [0, 1, 2].map(|channel| {
            corners
                .iter()
                .map(|(at, share)| self.node(*at)[channel] * share)
                .sum()
        })
    }

    pub fn led(&self, expects: Expects, light: [f64; 3]) -> Option<[f64; 3]> {
        let laid = self.laid_for(expects)?;
        let is_finished = expects == Expects::FinishedPicture;

        let there = laid.into_it * light;
        let there = if is_finished {
            contrasted(there, CONTRAST)
        } else {
            there
        };

        let over =
            brightest_of([0, 1, 2].map(|channel| there[channel] / laid.most[channel])).max(1.0);
        let shrunk = there.map(|part| part / over);
        let held =
            [0, 1, 2].map(|channel| shrunk[channel].clamp(laid.least[channel], laid.most[channel]));

        let given = self.gives(held.map(|part| expects.encoded(part)));
        let led = [0, 1, 2].map(|channel| {
            (expects.decoded(given[channel]) + shrunk[channel] - held[channel]) * over
        });

        let led = if is_finished {
            contrasted(led, 1.0 / CONTRAST)
        } else {
            led
        };

        Some(laid.out_of_it * led)
    }
}

#[cfg(test)]
mod tests {
    use super::{Expects, GradingTable, Runs};
    use crate::{primaries::Primaries, transfer::Transfer};

    const WHOLE: [[f32; 3]; 2] = [[0.0; 3], [1.0; 3]];
    const ALL: [Expects; 3] = [Expects::FinishedPicture, Expects::AcesCct, Expects::LogC3];
    const LIGHTS: [[f64; 3]; 8] = [
        [0.0; 3],
        [0.001, 0.002, 0.0005],
        [0.18; 3],
        [0.42, 0.27, 0.19],
        [0.9, 0.05, 0.02],
        [1.0; 3],
        [12.0, 7.0, 3.0],
        [900.0, 4.0, 0.0],
    ];

    fn cube(across: u32, gives: impl Fn([f32; 3]) -> [f32; 3]) -> GradingTable {
        let share = |step: u32| step as f32 / (across - 1) as f32;

        let nodes = (0..across.pow(3))
            .map(|at| {
                gives([
                    share(at % across),
                    share(at / across % across),
                    share(at / across.pow(2)),
                ])
            })
            .collect();

        GradingTable::of(Runs::ThroughACube, across, WHOLE, nodes).expect("a table")
    }

    fn curves(across: u32, gives: impl Fn(f32) -> [f32; 3]) -> GradingTable {
        let nodes = (0..across)
            .map(|step| gives(step as f32 / (across - 1) as f32))
            .collect();

        GradingTable::of(Runs::AlongEachChannel, across, WHOLE, nodes).expect("a table")
    }

    fn close(found: [f64; 3], wanted: [f64; 3], tolerance: f64) -> bool {
        (0..3).all(|part| {
            (found[part] - wanted[part]).abs() < tolerance * wanted[part].abs().max(1.0)
        })
    }

    #[test]
    fn the_log_curves_put_light_where_their_makers_publish_it() {
        for (expects, light, published) in [
            (Expects::AcesCct, 0.0, 0.072_905_5),
            (Expects::AcesCct, 0.18, 0.413_588),
            (Expects::AcesCct, 1.0, 0.554_795),
            (Expects::LogC3, 0.0, 0.092_809),
            (Expects::LogC3, 0.18, 0.391_007),
        ] {
            let found = expects.encoded(light);

            assert!((found - published).abs() < 1e-5, "{expects:?} {found}");
        }

        for expects in ALL {
            for light in [0.0, 0.0001, 0.0078, 0.0079, 0.0105, 0.0106, 0.18, 1.0, 40.0] {
                let again = expects.decoded(expects.encoded(light));

                assert!((again - light).abs() < 1e-6 * light.max(1.0), "{expects:?}");
            }
        }
    }

    #[test]
    fn a_table_that_changes_nothing_leaves_every_light_and_every_colour_of_it() {
        for expects in ALL {
            for table in [cube(17, |code| code), curves(64, |code| [code; 3])] {
                for light in LIGHTS {
                    let found = table.led(expects, light).expect("a matrix");

                    assert!(
                        close(found, light, 1e-5),
                        "{expects:?} {:?} {light:?} {found:?}",
                        table.runs()
                    );
                }
            }
        }
    }

    #[test]
    fn a_table_is_read_red_first_and_between_its_nodes_along_a_straight_line() {
        let mixes = cube(2, |[red, green, blue]| [green, blue, red]);
        let bends = curves(3, |code| [code * code, code, 1.0 - code]);

        assert!(close(mixes.gives([0.2, 0.5, 0.9]), [0.5, 0.9, 0.2], 1e-7));
        assert!(close(
            bends.gives([0.25, 0.25, 0.25]),
            [0.125, 0.25, 0.75],
            1e-7
        ));
        assert!(close(bends.gives([-1.0, 2.0, 7.0]), [0.0, 1.0, 0.0], 1e-7));
    }

    #[test]
    fn what_a_table_for_a_finished_picture_gives_is_what_that_picture_has() {
        let table = cube(2, |[red, green, blue]| {
            [red * 0.8 + 0.1, green * 0.5, blue * 0.5 + 0.2]
        });

        let light = [0.12, 0.09, 0.05];
        let shown = |light: [f64; 3]| {
            let there = Primaries::WORKING.to(Primaries::BT709).expect("a matrix");

            super::contrasted(there * light, super::CONTRAST)
                .map(|part| Transfer::Srgb.encoded(part))
        };

        let [red, green, blue] = shown(light);
        let found = shown(
            table
                .led(Expects::FinishedPicture, light)
                .expect("a matrix"),
        );

        assert!(
            close(
                found,
                [red * 0.8 + 0.1, green * 0.5, blue * 0.5 + 0.2],
                1e-6
            ),
            "{found:?}"
        );
    }

    #[test]
    fn light_past_the_end_of_a_table_is_led_as_its_brightest_is_and_kept_as_bright() {
        for expects in ALL {
            let table = cube(9, |[red, green, blue]| [red, green * 0.95, blue * 0.9]);
            let [_, most] = [0, 1].map(|_| table.laid_for(expects).expect("a matrix").most[0]);

            let mut before = 0.0;

            for times in [0.25, 0.5, 0.99, 1.0, 1.01, 2.0, 20.0] {
                let [red, _, blue] = table.led(expects, [most * times; 3]).expect("a matrix");

                assert!(red > before, "{expects:?} {times}");
                assert!(blue < red);

                before = red;
            }

            let [near, far] =
                [1.0, 50.0].map(|times| table.led(expects, [most * times; 3]).expect("a matrix"));

            assert!(far[0] > near[0] * 20.0, "{expects:?} {near:?} {far:?}");
        }
    }

    #[test]
    fn what_is_no_whole_table_is_none() {
        let runs = Runs::ThroughACube;

        assert!(GradingTable::of(runs, 2, WHOLE, vec![[0.0; 3]; 7]).is_none());
        assert!(GradingTable::of(runs, 1, WHOLE, vec![[0.0; 3]; 1]).is_none());
        assert!(GradingTable::of(runs, u32::MAX, WHOLE, vec![[0.0; 3]; 8]).is_none());
        assert!(GradingTable::of(runs, 2, WHOLE, vec![[f32::NAN; 3]; 8]).is_none());
        assert!(GradingTable::of(runs, 2, [[0.0; 3]; 2], vec![[0.0; 3]; 8]).is_none());
        assert!(GradingTable::of(runs, 2, WHOLE, vec![[0.5; 3]; 8]).is_some());
    }

    #[test]
    fn a_curve_that_changes_nothing_before_a_cube_changes_nothing_of_it() {
        let bent = |[red, green, blue]: [f32; 3]| [green, blue * 0.5, red];
        let alone = cube(5, bent);
        let after = cube(5, bent)
            .after(curves(17, |code| [code; 3]))
            .expect("a curve before a cube");

        for expects in ALL {
            for light in LIGHTS {
                let [wanted, found] =
                    [&alone, &after].map(|table| table.led(expects, light).expect("a matrix"));

                assert!(close(found, wanted, 1e-6), "{expects:?} {light:?}");
            }
        }
    }

    #[test]
    fn what_a_curve_gives_is_what_the_cube_after_it_reads() {
        let table = cube(2, |[red, green, blue]| [blue, red * 0.5, green])
            .after(curves(3, |code| [code * code, code, 1.0 - code]))
            .expect("a curve before a cube");

        assert!(close(
            table.gives([0.25, 0.25, 0.25]),
            [0.75, 0.0625, 0.25],
            1e-7
        ));
        assert!(close(table.gives([1.0, 0.5, 0.0]), [1.0, 0.5, 0.5], 1e-7));
    }

    #[test]
    fn what_a_curve_gives_past_the_range_of_its_cube_is_held_to_it() {
        let table = cube(2, |code| code)
            .after(curves(2, |code| [code * 3.0 - 1.0; 3]))
            .expect("a curve before a cube");

        assert!(close(table.gives([0.0, 0.5, 1.0]), [0.0, 0.5, 1.0], 1e-7));
    }

    #[test]
    fn light_is_held_to_the_range_of_the_curve_that_is_read_first() {
        let wide = [[0.0; 3], [2.0; 3]];
        let curve = GradingTable::of(Runs::AlongEachChannel, 2, wide, vec![[0.0; 3], [1.0; 3]])
            .expect("a curve");
        let table = cube(2, |code| code)
            .after(curve)
            .expect("a curve before a cube");

        let laid = table.laid_for(Expects::AcesCct).expect("a matrix");

        assert_eq!(laid.most, [Expects::AcesCct.decoded(2.0); 3]);
    }

    #[test]
    fn only_a_curve_goes_before_a_cube_and_only_one() {
        let curve = || curves(2, |code| [code; 3]);
        let bare = || cube(2, |code| code);

        let both = || bare().after(curve()).expect("a curve before a cube");

        assert!(curve().after(curve()).is_none());
        assert!(bare().after(bare()).is_none());
        assert!(curve().after(bare()).is_none());
        assert!(both().after(curve()).is_none());
        assert!(bare().after(both()).is_none());
    }

    #[test]
    fn a_table_that_changes_nothing_of_video_codes_changes_nothing_once_they_are_full() {
        let range = [0.0, 1.0].map(|end| [super::full_of_video(end); 3]);
        let nodes = cube(5, |code| code.map(super::full_of_video))
            .nodes()
            .to_vec();

        let table = GradingTable::of(Runs::ThroughACube, 5, range, nodes).expect("a table");

        for expects in ALL {
            for light in LIGHTS {
                let found = table.led(expects, light).expect("a matrix");

                assert!(close(found, light, 1e-5), "{expects:?} {light:?} {found:?}");
            }
        }
    }

    #[test]
    fn whatever_a_table_holds_the_light_it_gives_is_a_number() {
        for expects in ALL {
            for held in [-65_504.0, 65_504.0] {
                let table = cube(2, |_| [held; 3]);

                for light in LIGHTS {
                    let found = table.led(expects, light).expect("a matrix");

                    assert!(found.iter().all(|part| (*part as f32).is_finite()));
                }
            }
        }
    }
}
