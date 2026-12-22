use super::{Coded, Curve, HLG_PEAK_NITS, HLG_SYSTEM_GAMMA, REFERENCE_WHITE_NITS};
use crate::matrix::Matrix;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Raised {
    pub weights: [f32; 3],
    pub gain: f32,
    pub power: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tabled {
    pub to_signal: [[f32; 4]; 3],
    pub to_working: [[f32; 3]; 3],
    pub raised: Option<Raised>,
    pub curve: Box<[f32]>,
    colourless: [f32; 2],
}

fn as_floats(matrix: Matrix) -> [[f32; 3]; 3] {
    matrix.rows.map(|row| row.map(|entry| entry as f32))
}

fn times(matrix: &[[f32; 3]; 3], vector: [f32; 3]) -> [f32; 3] {
    matrix.map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
}

impl Tabled {
    pub const READ_FROM: f32 = -1.25;
    pub const READ_UP_TO: f32 = 2.25;
    pub const STEPS: usize = Self::ACROSS * Self::ACROSS;
    pub const ACROSS: usize = 128;

    pub(super) fn of(coded: Coded, bits: u32) -> Option<Self> {
        let at_nothing = coded.range.signal([0; 3], bits, coded.mixing);
        let at_one = coded.range.signal([1; 3], bits, coded.mixing);

        let scale = [0, 1, 2].map(|part| at_one[part] - at_nothing[part]);
        let step = (Self::READ_UP_TO - Self::READ_FROM) / (Self::STEPS - 1) as f32;

        let to_signal = coded.mixing.to_rgb().rows.map(|row| {
            let of_nothing: f64 = row.iter().zip(at_nothing).map(|(by, part)| by * part).sum();

            [
                (row[0] * scale[0]) as f32,
                (row[1] * scale[1]) as f32,
                (row[2] * scale[2]) as f32,
                of_nothing as f32,
            ]
        });
        let weights = coded.weights()?.map(|weight| weight as f32);

        Some(Self {
            to_signal,
            to_working: as_floats(coded.to_working()?),
            raised: (coded.curve == Curve::Hlg).then_some(Raised {
                weights,
                gain: (HLG_PEAK_NITS / REFERENCE_WHITE_NITS) as f32,
                power: (HLG_SYSTEM_GAMMA - 1.0) as f32,
            }),
            curve: (0..Self::STEPS)
                .map(|step_of| {
                    coded
                        .curve
                        .channel(f64::from(Self::READ_FROM + step * step_of as f32))
                        as f32
                })
                .collect(),
            colourless: [1, 2].map(|part| (-at_nothing[part] / scale[part]) as f32),
        })
    }

    pub const fn colourless(&self) -> [f32; 2] {
        self.colourless
    }

    fn channel(&self, signal: f32) -> f32 {
        let last = (Self::STEPS - 1) as f32;
        let at = ((signal - Self::READ_FROM) / (Self::READ_UP_TO - Self::READ_FROM) * last)
            .clamp(0.0, last);
        let below = (at as usize).min(Self::STEPS - 2);

        let between = at - below as f32;

        self.curve[below] * (1.0 - between) + self.curve[below + 1] * between
    }

    pub fn working(&self, codes: [f32; 3]) -> [f32; 3] {
        let light = self.to_signal.map(|[luma, blue, red, of_nothing]| {
            self.channel(luma * codes[0] + blue * codes[1] + red * codes[2] + of_nothing)
        });
        let by = self.raised.map_or(1.0, |raised| {
            let [red, green, blue] = raised.weights;

            let luminance = red * light[0] + green * light[1] + blue * light[2];

            raised.gain * luminance.max(0.0).powf(raised.power)
        });

        times(&self.to_working, light.map(|part| part * by))
    }
}
