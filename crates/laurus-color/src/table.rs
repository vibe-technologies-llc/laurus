use std::f64::consts::{LN_2, LOG2_10};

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
const S_GAMUT3_CINE: Primaries = Primaries {
    red: Chromaticity::at(0.766, 0.275),
    green: Chromaticity::at(0.225, 0.800),
    blue: Chromaticity::at(0.089, -0.087),
    white: Chromaticity::D65,
};
const V_GAMUT: Primaries = Primaries {
    red: Chromaticity::at(0.730, 0.280),
    green: Chromaticity::at(0.165, 0.840),
    blue: Chromaticity::at(0.100, -0.030),
    white: Chromaticity::D65,
};
const ARRI_WIDE_GAMUT_4: Primaries = Primaries {
    red: Chromaticity::at(0.7347, 0.2653),
    green: Chromaticity::at(0.1424, 0.8576),
    blue: Chromaticity::at(0.0991, -0.0308),
    white: Chromaticity::D65,
};
const RED_WIDE_GAMUT: Primaries = Primaries {
    red: Chromaticity::at(0.780_308, 0.304_253),
    green: Chromaticity::at(0.121_595, 1.493_994),
    blue: Chromaticity::at(0.095_612, -0.084_589),
    white: Chromaticity::D65,
};
const DA_VINCI_WIDE_GAMUT: Primaries = Primaries {
    red: Chromaticity::at(0.8000, 0.3130),
    green: Chromaticity::at(0.1682, 0.9877),
    blue: Chromaticity::at(0.0790, -0.1155),
    white: Chromaticity::D65,
};
const STOPS_OF_ACES_CCT: f64 = 17.52;
const STOPS_BELOW_ONE_OF_ACES_CCT: f64 = 9.72;
const ACES_CCT: LogCurve = LogCurve {
    cut: 0.007_812_5,
    a: 1.0,
    b: 0.0,
    c: LOG2_10 / STOPS_OF_ACES_CCT,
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

const MOST_CODE_OF_S_LOG3: f64 = 1023.0;
const CUT_OF_S_LOG3: f64 = 0.011_250_00;
const CODE_AT_THE_CUT_OF_S_LOG3: f64 = 171.210_294_692_9;
const CODE_OF_BLACK_IN_S_LOG3: f64 = 95.0;
const S_LOG3: LogCurve = LogCurve {
    cut: CUT_OF_S_LOG3,
    a: 1.0 / (0.18 + 0.01),
    b: 0.01 / (0.18 + 0.01),
    c: 261.5 / MOST_CODE_OF_S_LOG3,
    d: 420.0 / MOST_CODE_OF_S_LOG3,
    e: (CODE_AT_THE_CUT_OF_S_LOG3 - CODE_OF_BLACK_IN_S_LOG3) / CUT_OF_S_LOG3 / MOST_CODE_OF_S_LOG3,
    f: CODE_OF_BLACK_IN_S_LOG3 / MOST_CODE_OF_S_LOG3,
};
const V_LOG: LogCurve = LogCurve {
    cut: 0.01,
    a: 1.0,
    b: 0.008_73,
    c: 0.241_514,
    d: 0.598_206,
    e: 5.6,
    f: 0.125,
};

const GAIN_OF_LOG_C4: f64 = ((1_u32 << 18) - 16) as f64 / 117.45;
const SPAN_OF_LOG_C4: f64 = (1023.0 - 95.0) / 1023.0;
const BLACK_OF_LOG_C4: f64 = 95.0 / 1023.0;

const OFFSET_OF_LOG3G10: f64 = 0.01;
const A_OF_LOG3G10: f64 = 0.224_282;
const B_OF_LOG3G10: f64 = 155.975_327;
const GRADIENT_OF_LOG3G10: f64 = 15.1927;
const LOG3G10: LogCurve = LogCurve {
    cut: -OFFSET_OF_LOG3G10,
    a: B_OF_LOG3G10,
    b: B_OF_LOG3G10 * OFFSET_OF_LOG3G10 + 1.0,
    c: A_OF_LOG3G10,
    d: 0.0,
    e: GRADIENT_OF_LOG3G10,
    f: GRADIENT_OF_LOG3G10 * OFFSET_OF_LOG3G10,
};

const DI_A: f64 = 0.0075;
const DI_B: f64 = 7.0;
const DI_C: f64 = 0.073_292_48;
const DI_M: f64 = 10.444_268_55;
const DI_LIN_CUT: f64 = 0.002_624_09;
const DA_VINCI_INTERMEDIATE: LogCurve = LogCurve {
    cut: DI_LIN_CUT,
    a: 1.0,
    b: DI_A,
    c: DI_C * LOG2_10,
    d: DI_B * DI_C,
    e: DI_M,
    f: 0.0,
};

fn log_c4() -> LogCurve {
    let stops_below_black = 14.0 * (-BLACK_OF_LOG_C4 / SPAN_OF_LOG_C4);
    let cut = ((stops_below_black + 6.0).exp2() - 64.0) / GAIN_OF_LOG_C4;
    let inverse_slope =
        7.0 * LN_2 * (stops_below_black + 7.0).exp2() / (GAIN_OF_LOG_C4 * SPAN_OF_LOG_C4);

    LogCurve {
        cut,
        a: GAIN_OF_LOG_C4,
        b: 64.0,
        c: SPAN_OF_LOG_C4 * LOG2_10 / 14.0,
        d: BLACK_OF_LOG_C4 - 6.0 * SPAN_OF_LOG_C4 / 14.0,
        e: inverse_slope.recip(),
        f: -cut / inverse_slope,
    }
}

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
    SLog3,
    VLog,
    LogC4,
    Log3G10,
    DaVinciIntermediate,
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
    pub const ALL: [Self; 8] = [
        Self::FinishedPicture,
        Self::AcesCct,
        Self::LogC3,
        Self::SLog3,
        Self::VLog,
        Self::LogC4,
        Self::Log3G10,
        Self::DaVinciIntermediate,
    ];

    pub fn curve(self) -> Option<LogCurve> {
        match self {
            Self::FinishedPicture => None,
            Self::AcesCct => Some(ACES_CCT),
            Self::LogC3 => Some(LOG_C3_AT_800),
            Self::SLog3 => Some(S_LOG3),
            Self::VLog => Some(V_LOG),
            Self::LogC4 => Some(log_c4()),
            Self::Log3G10 => Some(LOG3G10),
            Self::DaVinciIntermediate => Some(DA_VINCI_INTERMEDIATE),
        }
    }

    const fn primaries(self) -> Primaries {
        match self {
            Self::FinishedPicture => Primaries::BT709,
            Self::AcesCct => AP1,
            Self::LogC3 => ALEXA_WIDE_GAMUT,
            Self::SLog3 => S_GAMUT3_CINE,
            Self::VLog => V_GAMUT,
            Self::LogC4 => ARRI_WIDE_GAMUT_4,
            Self::Log3G10 => RED_WIDE_GAMUT,
            Self::DaVinciIntermediate => DA_VINCI_WIDE_GAMUT,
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
mod tests;
