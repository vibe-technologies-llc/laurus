use laurus_color::{Coded, Curve, Matrix};
use laurus_core::av1::Subsampled;
use rayon::prelude::*;

use crate::half::half_of;

const READ_FROM: f32 = -1.25;
const READ_UP_TO: f32 = 2.25;
const STEPS_OF_A_CURVE: usize = 16_384;
const OPAQUE: u16 = 0x3c00;
const BYTES_OF_A_TEXEL: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planes {
    pub size: [u32; 2],
    pub bits: u32,
    pub subsampled: Subsampled,
    pub samples: [Vec<u16>; 3],
}

pub struct Converter {
    coded: Coded,
    scale: [f32; 3],
    offset: [f32; 3],
    to_rgb: [[f32; 3]; 3],
    to_working: [[f32; 3]; 3],
    weights: [f64; 3],
    curve: Box<[f32]>,
}

#[derive(Clone, Copy)]
struct Sited {
    halved_across: bool,
    halved_down: bool,
}

impl Planes {
    pub fn chroma_size(&self) -> [u32; 2] {
        let sited = Sited::of(self.subsampled);
        let [width, height] = self.size;

        match self.subsampled {
            Subsampled::Monochrome => [0, 0],
            _ => [
                if sited.halved_across {
                    width.div_ceil(2)
                } else {
                    width
                },
                if sited.halved_down {
                    height.div_ceil(2)
                } else {
                    height
                },
            ],
        }
    }

    pub fn is_whole(&self) -> bool {
        let [width, height] = self.size;
        let [chroma_width, chroma_height] = self.chroma_size();

        let luma = width as usize * height as usize;
        let chroma = chroma_width as usize * chroma_height as usize;

        self.samples[0].len() == luma
            && self.samples[1].len() == chroma
            && self.samples[2].len() == chroma
    }
}

impl Sited {
    const fn of(subsampled: Subsampled) -> Self {
        Self {
            halved_across: matches!(subsampled, Subsampled::Both | Subsampled::Across),
            halved_down: matches!(subsampled, Subsampled::Both),
        }
    }
}

fn as_floats(matrix: Matrix) -> [[f32; 3]; 3] {
    matrix.rows.map(|row| row.map(|entry| entry as f32))
}

fn times(matrix: &[[f32; 3]; 3], vector: [f32; 3]) -> [f32; 3] {
    matrix.map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
}

impl Converter {
    pub fn of(coded: Coded, bits: u32) -> Option<Self> {
        let at_nothing = coded.range.signal([0; 3], bits, coded.mixing);
        let at_one = coded.range.signal([1; 3], bits, coded.mixing);
        let step = (READ_UP_TO - READ_FROM) / (STEPS_OF_A_CURVE - 1) as f32;

        Some(Self {
            coded,
            scale: [0, 1, 2].map(|part| (at_one[part] - at_nothing[part]) as f32),
            offset: at_nothing.map(|part| part as f32),
            to_rgb: as_floats(coded.mixing.to_rgb()),
            to_working: as_floats(coded.to_working()?),
            weights: coded.weights()?,
            curve: (0..STEPS_OF_A_CURVE)
                .map(|step_of| {
                    coded
                        .curve
                        .channel(f64::from(READ_FROM + step * step_of as f32))
                        as f32
                })
                .collect(),
        })
    }

    pub const fn coded(&self) -> Coded {
        self.coded
    }

    fn channel(&self, signal: f32) -> f32 {
        let at = ((signal - READ_FROM) / (READ_UP_TO - READ_FROM) * (STEPS_OF_A_CURVE - 1) as f32)
            .clamp(0.0, (STEPS_OF_A_CURVE - 1) as f32);
        let below = (at as usize).min(STEPS_OF_A_CURVE - 2);

        let between = at - below as f32;

        self.curve[below] * (1.0 - between) + self.curve[below + 1] * between
    }

    pub fn working(&self, codes: [f32; 3]) -> [f32; 3] {
        let signal = [0, 1, 2].map(|part| codes[part] * self.scale[part] + self.offset[part]);
        let rgb = times(&self.to_rgb, signal);
        let light = rgb.map(|part| self.channel(part));

        let light = if self.coded.curve == Curve::Hlg {
            self.coded
                .curve
                .displayed(light.map(f64::from), self.weights)
                .map(|part| part as f32)
        } else {
            light
        };

        times(&self.to_working, light)
    }

    fn neutral(&self) -> [f32; 2] {
        [1, 2].map(|part| -self.offset[part] / self.scale[part])
    }

    pub fn halves(&self, planes: &Planes) -> Vec<u8> {
        let [width, height] = planes.size.map(|side| side as usize);
        let [chroma_width, chroma_height] = planes.chroma_size().map(|side| side as usize);
        let sited = Sited::of(planes.subsampled);
        let neutral = self.neutral();

        let mut texels = vec![0u8; width * height * BYTES_OF_A_TEXEL];

        if !planes.is_whole() || width == 0 {
            return texels;
        }

        let chroma_at = |part: usize, x: usize, y: usize| {
            f32::from(
                planes.samples[part]
                    [y.min(chroma_height - 1) * chroma_width + x.min(chroma_width - 1)],
            )
        };
        let chroma = |x: usize, y: usize| -> [f32; 2] {
            if planes.subsampled == Subsampled::Monochrome {
                return neutral;
            }

            let across = if sited.halved_across {
                x as f32 / 2.0
            } else {
                x as f32
            };
            let down = if sited.halved_down {
                ((y as f32 + 0.5) / 2.0 - 0.5).max(0.0)
            } else {
                y as f32
            };

            let [left, top] = [across.floor() as usize, down.floor() as usize];
            let [right_share, low_share] = [across.fract(), down.fract()];

            [1, 2].map(|part| {
                let upper = chroma_at(part, left, top) * (1.0 - right_share)
                    + chroma_at(part, left + 1, top) * right_share;
                let lower = chroma_at(part, left, top + 1) * (1.0 - right_share)
                    + chroma_at(part, left + 1, top + 1) * right_share;

                upper * (1.0 - low_share) + lower * low_share
            })
        };

        texels
            .par_chunks_mut(width * BYTES_OF_A_TEXEL)
            .enumerate()
            .for_each(|(y, row)| {
                for (x, texel) in row
                    .as_chunks_mut::<BYTES_OF_A_TEXEL>()
                    .0
                    .iter_mut()
                    .enumerate()
                {
                    let [blue, red] = chroma(x, y);
                    let luma = f32::from(planes.samples[0][y * width + x]);

                    let [r, g, b] = self.working([luma, blue, red]);

                    for (at, half) in [r, g, b]
                        .into_iter()
                        .map(half_of)
                        .chain([OPAQUE])
                        .enumerate()
                    {
                        texel[at * 2..at * 2 + 2].copy_from_slice(&half.to_ne_bytes());
                    }
                }
            });

        texels
    }
}

#[cfg(test)]
mod tests;
