pub mod kept;
mod levels;
mod opened;
mod openexr;
mod radiance;
mod shared_exponent;
mod shown;
mod sun;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    array::from_fn,
    f64::consts::{PI, TAU},
};

use laurus_color::{Matrix, Primaries};
use laurus_core::span;
use rayon::prelude::*;

pub(crate) use self::shared_exponent::packed as packed_light;
#[cfg(test)]
pub(crate) use self::shared_exponent::unpacked as unpacked_light;
pub use self::{kept::SkyLevels, shown::sky_shown_in_srgb, sun::SunWithin};
use self::{levels::Rungs, opened::Opened};
use crate::{
    block,
    error::{Coded, Error, Result, Unsupported},
    texture::Texture,
};

pub const MOST_ACROSS_A_PANORAMA: u32 = 24_576;
pub const MOST_ACROSS_FROM_AFAR: u32 = 256;

const BRIGHTEST: f32 = 1e7;
const ACROSS_A_BLOCK: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Panorama {
    pub sun: Option<SunWithin>,
    pub texture: Texture,
    pub from_afar: Texture,
}

fn opened(bytes: &[u8]) -> Result<Opened<'_>> {
    if radiance::is_radiance(bytes) {
        radiance::opened(bytes)
    } else if openexr::is_openexr(bytes) {
        openexr::opened(bytes)
    } else {
        Err(Error::Unsupported(Unsupported::SkyCoding))
    }
}

pub(crate) fn whole_sky(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 {
        return Err(Error::PictureSize { width, height });
    }

    if width > MOST_ACROSS_A_PANORAMA {
        return Err(Error::SkyTooWide {
            width,
            most: MOST_ACROSS_A_PANORAMA,
        });
    }

    if u64::from(width) != u64::from(height) * 2 {
        return Err(Error::NotAWholeSky { width, height });
    }

    Ok(())
}

fn sound(light: f64) -> f32 {
    if light.is_nan() {
        0.0
    } else {
        light.clamp(0.0, f64::from(BRIGHTEST)) as f32
    }
}

fn way_into_the_working_space(from: Primaries, coded: Coded) -> Result<Matrix> {
    from.adapted_to(Primaries::WORKING)
        .filter(|into| into.rows.iter().flatten().all(|part| part.is_finite()))
        .ok_or(Error::DamagedPicture { coded })
}

fn finite(part: f32) -> f64 {
    if part.is_nan() {
        0.0
    } else {
        f64::from(part.clamp(-BRIGHTEST, BRIGHTEST))
    }
}

fn in_the_working_space(into: Matrix, texel: [f32; 3]) -> [f32; 3] {
    (into * texel.map(finite)).map(sound)
}

pub(super) fn down_to(row: f64, height: u32) -> f64 {
    row / f64::from(height) * PI
}

pub(super) fn solid_angle_in(row: u32, width: u32, height: u32) -> f64 {
    let top = down_to(f64::from(row), height).cos();
    let bottom = down_to(f64::from(row) + 1.0, height).cos();

    (top - bottom) * TAU / f64::from(width)
}

fn in_light_blocks(width: usize, rows: &[[f32; 4]]) -> Vec<u8> {
    let height = rows.len() / width;
    let across = width.div_ceil(ACROSS_A_BLOCK);

    (0..across * height.div_ceil(ACROSS_A_BLOCK))
        .into_par_iter()
        .with_min_len(across)
        .map_init(
            || span("code blocks of light"),
            |_, at| {
                let (left, top) = (at % across * ACROSS_A_BLOCK, at / across * ACROSS_A_BLOCK);

                block::of_light(&from_fn(|pixel| {
                    let x = (left + pixel % ACROSS_A_BLOCK).min(width - 1);
                    let y = (top + pixel / ACROSS_A_BLOCK).min(height - 1);

                    let [red, green, blue, _] = rows[y * width + x];

                    [red, green, blue]
                }))
            },
        )
        .collect::<Vec<_>>()
        .into_flattened()
}

impl Panorama {
    pub fn from_source(bytes: &[u8]) -> Result<Self> {
        let opened = opened(bytes)?;

        let found = sun::sought_in(&opened)?;
        let mut rungs = Rungs::of(opened.width, opened.height);

        opened.lit_rows(0..opened.height as usize, |first, rows| {
            if let Some(found) = &found {
                found.taken_out_of(first, rows, opened.width as usize);
            }

            rungs.takes(first, rows);

            Ok(())
        })?;

        let [texture, from_afar] = rungs.done();

        Ok(Self {
            sun: found.map(|found| found.sun),
            texture,
            from_afar,
        })
    }

    pub fn packed(&self) -> Vec<u8> {
        kept::packed(self)
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        kept::unpacked(bytes)
    }
}
