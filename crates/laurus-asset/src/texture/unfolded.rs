#[cfg(test)]
pub(super) mod tests;

use laurus_core::Coding;
use rayon::prelude::*;

use super::{LEVELS_AT_ONCE, Role, Texture};
use crate::{
    block,
    picture::{Coloured, Picture},
};

const ACROSS: usize = 4;

pub struct Cover {
    width: u32,
    height: u32,
    alphas: Vec<u8>,
}

type Unfolded = [[u8; 4]; block::PIXELS];

fn four_channels(block: &[u8; block::BYTES]) -> Unfolded {
    let mut pixels = [[0; 4]; block::PIXELS];

    bcdec_rs::bc7(block, pixels.as_flattened_mut(), ACROSS * 4);

    pixels
}

fn two_channels(block: &[u8; block::BYTES]) -> Unfolded {
    let mut pairs = [[0; 2]; block::PIXELS];

    bcdec_rs::bc5(block, pairs.as_flattened_mut(), ACROSS * 2, false);

    pairs.map(|[first, second]| [first, second, 0, 255])
}

fn standing_out([across, up, _, alpha]: [u8; 4]) -> [u8; 4] {
    let [x, y] = [across, up].map(|part| f32::from(part) / 255.0 * 2.0 - 1.0);

    let out = (1.0 - x * x - y * y).max(0.0).sqrt();

    [across, up, ((out * 0.5 + 0.5) * 255.0).round() as u8, alpha]
}

impl Cover {
    pub fn alpha_at(&self, shares: [f32; 2]) -> u8 {
        let [column, row] = [(shares[0], self.width), (shares[1], self.height)]
            .map(|(share, texels)| ((share * texels as f32) as u32).min(texels.saturating_sub(1)));

        self.alphas
            .get(row as usize * self.width as usize + column as usize)
            .copied()
            .unwrap_or_default()
    }
}

impl Texture {
    fn pixels(
        &self,
        level: usize,
        block_of: fn(&[u8; block::BYTES]) -> Unfolded,
    ) -> Option<Picture> {
        let (blocks, _) = self.levels.get(level)?.as_chunks::<{ block::BYTES }>();
        let sides = Coding::level_of(self.width, self.height, level as u32);
        let (width, height) = (sides.0 as usize, sides.1 as usize);
        let across = width.div_ceil(ACROSS);

        let unfolded: Vec<Unfolded> = blocks
            .par_iter()
            .with_min_len(LEVELS_AT_ONCE)
            .map(block_of)
            .collect();

        let pixels = (0..width * height)
            .map(|at| {
                let (x, y) = (at % width, at / width);

                unfolded[y / ACROSS * across + x / ACROSS][y % ACROSS * ACROSS + x % ACROSS]
            })
            .collect();

        Some(Picture {
            width: sides.0,
            height: sides.1,
            pixels,
        })
    }

    pub(super) fn pixels_of(&self, level: usize) -> Option<Picture> {
        match self.coding {
            Coding::FourBytes | Coding::FourCurvedBytes => {
                let bytes = self.levels.get(level)?;
                let (width, height) = Coding::level_of(self.width, self.height, level as u32);
                let (pixels, rest) = bytes.as_chunks::<4>();

                (rest.is_empty() && pixels.len() == width as usize * height as usize).then(|| {
                    Picture {
                        width,
                        height,
                        pixels: pixels.to_vec(),
                    }
                })
            }

            Coding::TwoChannelBlocks => self.pixels(level, two_channels),

            Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks => {
                self.pixels(level, four_channels)
            }

            Coding::SharedExponent | Coding::LightBlocks => None,
        }
    }

    pub fn metalness(&self) -> f32 {
        let Some(coarsest) = self.levels.len().checked_sub(1) else {
            return 0.0;
        };

        let metalness: Vec<u8> = match self.coding {
            Coding::FourBytes | Coding::FourCurvedBytes => {
                let (texels, _) = self.levels[coarsest].as_chunks::<4>();

                texels.iter().map(|[_, _, metal, _]| *metal).collect()
            }

            Coding::SharedExponent | Coding::LightBlocks => Vec::new(),

            Coding::TwoChannelBlocks => self
                .pixels(coarsest, two_channels)
                .into_iter()
                .flat_map(|picture| picture.pixels)
                .map(|[_, metal, ..]| metal)
                .collect(),

            Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks => self
                .pixels(coarsest, four_channels)
                .into_iter()
                .flat_map(|picture| picture.pixels)
                .map(|[_, _, metal, _]| metal)
                .collect(),
        };
        let all: u64 = metalness.iter().map(|metal| u64::from(*metal)).sum();

        all as f32 / 255.0 / metalness.len().max(1) as f32
    }

    pub fn cover(&self, texels_wanted: u32) -> Option<Cover> {
        let size_of = |level: usize| Coding::level_of(self.width, self.height, level as u32);
        let level = (0..self.levels.len())
            .rev()
            .find(|level| {
                let (wide, high) = size_of(*level);

                wide.max(high) >= texels_wanted
            })
            .unwrap_or(0);

        let alphas = match self.coding {
            Coding::FourBytes | Coding::FourCurvedBytes => {
                let (texels, _) = self.levels.get(level)?.as_chunks::<4>();

                texels.iter().map(|[.., alpha]| *alpha).collect()
            }

            Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks => self
                .pixels(level, four_channels)?
                .pixels
                .into_iter()
                .map(|[.., alpha]| alpha)
                .collect(),

            Coding::SharedExponent | Coding::LightBlocks | Coding::TwoChannelBlocks => return None,
        };
        let (width, height) = size_of(level);

        Some(Cover {
            width,
            height,
            alphas,
        })
    }

    pub fn unfolded(&self) -> Option<Coloured> {
        let picture = match self.coding {
            Coding::FourBytes | Coding::FourCurvedBytes => self.pixels_of(0)?,

            Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks => {
                self.pixels(0, four_channels)?
            }

            Coding::TwoChannelBlocks | Coding::SharedExponent | Coding::LightBlocks => return None,
        };

        Some(Coloured {
            picture,
            colours: self.colours,
        })
    }

    pub(super) fn unfolded_for(&self, role: Role) -> Option<Coloured> {
        let holds_two = matches!(self.coding, Coding::TwoChannelBlocks);

        let mut unfolded = if holds_two {
            Coloured {
                picture: self.pixels(0, two_channels)?,
                colours: self.colours,
            }
        } else {
            self.unfolded()?
        };

        let pixels = &mut unfolded.picture.pixels;

        match role {
            Role::Normal => {
                for pixel in pixels {
                    *pixel = standing_out(*pixel);
                }
            }

            Role::RoughnessAndMetalness if holds_two => {
                for pixel in pixels {
                    let [roughness, metalness, ..] = *pixel;

                    *pixel = [0, roughness, metalness, 255];
                }
            }

            Role::Colour
            | Role::CutColour { .. }
            | Role::RoughnessAndMetalness
            | Role::Occlusion
            | Role::Data => {}
        }

        Some(unfolded)
    }
}
