pub mod kept;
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

use laurus_color::{ColoursIn, Matrix, Primaries};
use laurus_core::{Coding, span};
use rayon::prelude::*;

pub use self::{shown::sky_shown_in_srgb, sun::SunWithin};
use crate::{
    block,
    error::{Coded, Error, Result, Unsupported},
    texture::{Texture, halved},
};

pub const MOST_ACROSS_A_PANORAMA: u32 = 8192;
pub const MOST_ACROSS_FROM_AFAR: u32 = 256;

const BRIGHTEST: f32 = 1e7;
const ACROSS_A_BLOCK: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub struct Panorama {
    pub sun: Option<SunWithin>,
    pub texture: Texture,
    pub from_afar: Texture,
}

struct Told {
    width: u32,
    height: u32,
    primaries: Primaries,
    coded: Coded,
}

trait Canvas {
    fn is_as_large_as(&mut self, width: u32, height: u32);

    fn takes(&mut self, at: [usize; 2], row: &[[f32; 3]]) -> Option<()>;
}

#[derive(Default)]
struct Whole {
    width: usize,
    texels: Vec<[f32; 3]>,
}

struct Shot {
    width: u32,
    height: u32,
    texels: Vec<[f32; 3]>,
    primaries: Primaries,
    coded: Coded,
}

impl Canvas for Whole {
    fn is_as_large_as(&mut self, width: u32, height: u32) {
        self.width = width as usize;
        self.texels = vec![[0.0; 3]; self.width * height as usize];
    }

    fn takes(&mut self, [x, y]: [usize; 2], row: &[[f32; 3]]) -> Option<()> {
        let whole = self.texels.chunks_exact_mut(self.width).nth(y)?;

        whole
            .get_mut(x..x.checked_add(row.len())?)?
            .copy_from_slice(row);

        Some(())
    }
}

fn read_onto(canvas: &mut impl Canvas, bytes: &[u8]) -> Result<Told> {
    if radiance::is_radiance(bytes) {
        radiance::read_onto(canvas, bytes)
    } else if openexr::is_openexr(bytes) {
        openexr::read_onto(canvas, bytes)
    } else {
        Err(Error::Unsupported(Unsupported::SkyCoding))
    }
}

fn whole_sky(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 || width > MOST_ACROSS_A_PANORAMA {
        return Err(Error::PictureSize { width, height });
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

fn in_light_blocks(width: usize, rows: &[[f32; 3]]) -> Vec<u8> {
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

                    rows[y * width + x]
                }))
            },
        )
        .collect::<Vec<_>>()
        .into_flattened()
}

fn in_shared_exponents(light: &[[f32; 3]]) -> Vec<u8> {
    light
        .iter()
        .flat_map(|light| shared_exponent::packed(*light))
        .collect()
}

const fn light_in(coding: Coding, (width, height): (u32, u32), levels: Vec<Vec<u8>>) -> Texture {
    Texture {
        coding,
        width,
        height,
        levels,
        laid: None,
        colours: ColoursIn::Working,
    }
}

impl Shot {
    fn read(bytes: &[u8]) -> Result<Self> {
        let mut whole = Whole::default();

        let Told {
            width,
            height,
            primaries,
            coded,
        } = read_onto(&mut whole, bytes)?;

        Ok(Self {
            width,
            height,
            texels: whole.texels,
            primaries,
            coded,
        })
    }

    fn into_the_working_space(mut self) -> Result<Self> {
        let into = way_into_the_working_space(self.primaries, self.coded)?;

        self.texels
            .par_iter_mut()
            .for_each(|texel| *texel = in_the_working_space(into, *texel));
        self.primaries = Primaries::WORKING;

        Ok(self)
    }

    fn in_levels(&self) -> [Texture; 2] {
        let Self {
            width,
            height,
            ref texels,
            ..
        } = *self;
        let open_to: Vec<f32> = (0..height)
            .map(|row| down_to(f64::from(row) + 0.5, height).sin() as f32)
            .collect();

        let mut fine = vec![in_light_blocks(width as usize, texels)];
        let mut from_afar = Vec::new();

        if width <= MOST_ACROSS_FROM_AFAR {
            from_afar.push(in_shared_exponents(texels));
        }

        let mut level = halved(width, height, true, |x, y| {
            let [red, green, blue] = texels[y as usize * width as usize + x as usize];

            [red, green, blue, open_to[y as usize]]
        });

        for _ in 1..Coding::most_levels(width, height) {
            let light: Vec<[f32; 3]> = level
                .texels
                .iter()
                .map(|[red, green, blue, _]| [*red, *green, *blue])
                .collect();

            fine.push(in_light_blocks(level.width as usize, &light));

            if level.width <= MOST_ACROSS_FROM_AFAR {
                from_afar.push(in_shared_exponents(&light));
            }

            level = halved(level.width, level.height, true, |x, y| {
                level.texels[y as usize * level.width as usize + x as usize]
            });
        }

        let left_out = fine.len() - from_afar.len();
        let across_from_afar = Coding::level_of(width, height, left_out as u32);

        [
            light_in(Coding::LightBlocks, (width, height), fine),
            light_in(Coding::SharedExponent, across_from_afar, from_afar),
        ]
    }
}

impl Panorama {
    pub fn from_source(bytes: &[u8]) -> Result<Self> {
        let mut shot = Shot::read(bytes)?.into_the_working_space()?;

        let sun = sun::taken_out_of(&mut shot);
        let [texture, from_afar] = shot.in_levels();

        Ok(Self {
            sun,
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
