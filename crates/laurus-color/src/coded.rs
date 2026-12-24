mod tabled;

pub use self::tabled::{Raised, Tabled};
use crate::{matrix::Matrix, primaries::Primaries, transfer::Transfer};

pub const REFERENCE_WHITE_NITS: f64 = 203.0;

const BT1886_GAMMA: f64 = 2.4;
const HLG_A: f64 = 0.178_832_77;
const HLG_B: f64 = 1.0 - 4.0 * HLG_A;
const HLG_C: f64 = 0.559_910_73;
const HLG_PEAK_NITS: f64 = 1000.0;
const HLG_SYSTEM_GAMMA: f64 = 1.2;
const BLACK_OF_LIMITED_LUMA: f64 = 16.0;
const SPAN_OF_LIMITED_LUMA: f64 = 219.0;
const MIDDLE_OF_LIMITED_CHROMA: f64 = 128.0;
const SPAN_OF_LIMITED_CHROMA: f64 = 224.0;
const BITS_LIMITED_RANGE_IS_COUNTED_IN: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Bt1886,
    Srgb,
    Pq,
    Hlg,
    Linear,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mixing {
    Ycbcr { red: f64, blue: f64 },
    Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Full,
    Limited,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coded {
    pub primaries: Primaries,
    pub curve: Curve,
    pub mixing: Mixing,
    pub range: Range,
}

fn mirrored(value: f64, curve: impl Fn(f64) -> f64) -> f64 {
    curve(value.abs()).copysign(value)
}

impl Curve {
    pub const fn numbered(code: u8) -> Option<Self> {
        match code {
            1 | 6 | 14 | 15 => Some(Self::Bt1886),
            8 => Some(Self::Linear),
            13 => Some(Self::Srgb),
            16 => Some(Self::Pq),
            18 => Some(Self::Hlg),
            _ => None,
        }
    }

    pub fn channel(self, signal: f64) -> f64 {
        match self {
            Self::Bt1886 => mirrored(signal, |signal| signal.powf(BT1886_GAMMA)),
            Self::Srgb => Transfer::Srgb.decoded(signal),
            Self::Linear => signal,

            Self::Pq => {
                Transfer::Pq.decoded(signal) * Transfer::PQ_PEAK_NITS / REFERENCE_WHITE_NITS
            }

            Self::Hlg => hlg_scene_light(signal),
        }
    }

    pub fn signal(self, light: f64) -> f64 {
        match self {
            Self::Bt1886 => mirrored(light, |light| light.powf(1.0 / BT1886_GAMMA)),
            Self::Srgb => Transfer::Srgb.encoded(light),
            Self::Linear => light,

            Self::Pq => Transfer::Pq.encoded(light * REFERENCE_WHITE_NITS / Transfer::PQ_PEAK_NITS),

            Self::Hlg => hlg_signal(light),
        }
    }

    pub fn displayed(self, channels: [f64; 3], weights: [f64; 3]) -> [f64; 3] {
        if self != Self::Hlg {
            return channels;
        }

        let luminance: f64 = channels
            .iter()
            .zip(weights)
            .map(|(part, by)| part * by)
            .sum();
        let by =
            HLG_PEAK_NITS * luminance.max(0.0).powf(HLG_SYSTEM_GAMMA - 1.0) / REFERENCE_WHITE_NITS;

        channels.map(|part| part * by)
    }

    pub fn light(self, signal: [f64; 3], weights: [f64; 3]) -> [f64; 3] {
        self.displayed(signal.map(|part| self.channel(part)), weights)
    }
}

fn hlg_scene_light(signal: f64) -> f64 {
    let signal = signal.clamp(0.0, 1.0);

    if signal <= 0.5 {
        signal * signal / 3.0
    } else {
        (((signal - HLG_C) / HLG_A).exp() + HLG_B) / 12.0
    }
}

fn hlg_signal(scene_light: f64) -> f64 {
    let scene_light = scene_light.clamp(0.0, 1.0);

    if scene_light <= 1.0 / 12.0 {
        (3.0 * scene_light).sqrt()
    } else {
        HLG_A * (12.0 * scene_light - HLG_B).ln() + HLG_C
    }
}

impl Mixing {
    pub fn weighed_as(primaries: Primaries) -> Option<Self> {
        let [red, _, blue] = primaries.luminance_weights()?;

        Some(Self::Ycbcr { red, blue })
    }

    pub const BT601: Self = Self::Ycbcr {
        red: 0.299,
        blue: 0.114,
    };

    const fn is_chroma(self, index: usize) -> bool {
        index > 0 && matches!(self, Self::Ycbcr { .. })
    }

    pub fn to_rgb(self) -> Matrix {
        match self {
            Self::Rgb => Matrix::of_rows([[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),

            Self::Ycbcr { red, blue } => {
                let green = 1.0 - red - blue;
                let red_of_cr = 2.0 * (1.0 - red);
                let blue_of_cb = 2.0 * (1.0 - blue);

                Matrix::of_rows([
                    [1.0, 0.0, red_of_cr],
                    [1.0, -blue * blue_of_cb / green, -red * red_of_cr / green],
                    [1.0, blue_of_cb, 0.0],
                ])
            }
        }
    }
}

impl Range {
    pub fn codes(self, signal: [f64; 3], bits: u32, mixing: Mixing) -> [f64; 3] {
        let most = f64::from((1u32 << bits.min(16)) - 1);
        let middle = f64::from(1u32 << bits.clamp(1, 16).saturating_sub(1));
        let steps = f64::from(1u32 << bits.saturating_sub(BITS_LIMITED_RANGE_IS_COUNTED_IN));

        [0, 1, 2].map(|index| {
            let part = signal[index];

            match (self, mixing.is_chroma(index)) {
                (Self::Full, false) => part * most,
                (Self::Full, true) => part * most + middle,

                (Self::Limited, false) => {
                    (part * SPAN_OF_LIMITED_LUMA + BLACK_OF_LIMITED_LUMA) * steps
                }

                (Self::Limited, true) => {
                    (part * SPAN_OF_LIMITED_CHROMA + MIDDLE_OF_LIMITED_CHROMA) * steps
                }
            }
        })
    }

    pub fn signal(self, codes: [u32; 3], bits: u32, mixing: Mixing) -> [f64; 3] {
        let most = f64::from((1u32 << bits.min(16)) - 1);
        let middle = f64::from(1u32 << bits.clamp(1, 16).saturating_sub(1));
        let steps = f64::from(1u32 << bits.saturating_sub(BITS_LIMITED_RANGE_IS_COUNTED_IN));

        [0, 1, 2].map(|index| {
            let code = f64::from(codes[index]);

            match (self, mixing.is_chroma(index)) {
                (Self::Full, false) => code / most,
                (Self::Full, true) => (code - middle) / most,

                (Self::Limited, false) => {
                    (code / steps - BLACK_OF_LIMITED_LUMA) / SPAN_OF_LIMITED_LUMA
                }

                (Self::Limited, true) => {
                    (code / steps - MIDDLE_OF_LIMITED_CHROMA) / SPAN_OF_LIMITED_CHROMA
                }
            }
        })
    }
}

impl Coded {
    pub fn signal(self, codes: [u32; 3], bits: u32) -> [f64; 3] {
        self.mixing.to_rgb() * self.range.signal(codes, bits, self.mixing)
    }

    pub fn codes(self, signal: [f64; 3], bits: u32) -> Option<[f64; 3]> {
        let mixed = self.mixing.to_rgb().inverse()? * signal;

        Some(self.range.codes(mixed, bits, self.mixing))
    }

    pub fn to_working(self) -> Option<Matrix> {
        self.primaries.adapted_to(Primaries::WORKING)
    }

    pub fn weights(self) -> Option<[f64; 3]> {
        self.primaries.luminance_weights()
    }

    pub fn tabled(self, bits: u32) -> Option<Tabled> {
        Tabled::of(self, bits)
    }

    pub fn working(self, codes: [u32; 3], bits: u32) -> Option<[f64; 3]> {
        let light = self.curve.light(self.signal(codes, bits), self.weights()?);

        Some(self.to_working()? * light)
    }
}

#[cfg(test)]
mod tests;
