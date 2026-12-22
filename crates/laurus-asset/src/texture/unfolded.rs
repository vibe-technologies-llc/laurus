#[cfg(test)]
mod tests;

use laurus_core::Coding;
use rayon::prelude::*;

use super::{LEVELS_AT_ONCE, Role, Texture};
use crate::{
    block,
    picture::{Coloured, Picture},
};

const ACROSS: usize = 4;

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

impl Texture {
    fn pixels(&self, block_of: fn(&[u8; block::BYTES]) -> Unfolded) -> Option<Picture> {
        let (blocks, _) = self.levels.first()?.as_chunks::<{ block::BYTES }>();
        let (width, height) = (self.width as usize, self.height as usize);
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
            width: self.width,
            height: self.height,
            pixels,
        })
    }

    pub fn unfolded(&self) -> Option<Coloured> {
        if !matches!(
            self.coding,
            Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks
        ) {
            return None;
        }

        Some(Coloured {
            picture: self.pixels(four_channels)?,
            colours: self.colours,
        })
    }

    pub(super) fn unfolded_for(&self, role: Role) -> Option<Coloured> {
        let holds_two = matches!(self.coding, Coding::TwoChannelBlocks);

        let mut unfolded = if holds_two {
            Coloured {
                picture: self.pixels(two_channels)?,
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

            Role::Colour | Role::CutColour { .. } | Role::RoughnessAndMetalness => {}
        }

        Some(unfolded)
    }
}
