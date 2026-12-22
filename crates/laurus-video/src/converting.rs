use std::sync::Arc;

use laurus_color::Tabled;
use laurus_core::{av1::Subsampled, span};
use rayon::prelude::*;

use crate::half::half_of;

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
    tabled: Arc<Tabled>,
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

impl Converter {
    pub const fn of(tabled: Arc<Tabled>) -> Self {
        Self { tabled }
    }

    pub fn working(&self, codes: [f32; 3]) -> [f32; 3] {
        self.tabled.working(codes)
    }

    pub fn halves(&self, planes: &Planes) -> Vec<u8> {
        let [width, height] = planes.size.map(|side| side as usize);
        let [chroma_width, chroma_height] = planes.chroma_size().map(|side| side as usize);
        let sited = Sited::of(planes.subsampled);
        let neutral = self.tabled.colourless();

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
            .for_each_init(
                || span("convert rows of a picture"),
                |_, (y, row)| {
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
                },
            );

        texels
    }
}

#[cfg(test)]
mod tests;
