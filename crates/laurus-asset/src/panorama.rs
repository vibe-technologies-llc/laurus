mod openexr;
mod radiance;
mod shared_exponent;
mod shown;
mod sun;
#[cfg(test)]
pub(crate) mod tests;

use std::f64::consts::{PI, TAU};

use laurus_color::{ColoursIn, Matrix, Primaries};
use laurus_core::Coding;
use rayon::prelude::*;

pub use self::{shown::sky_shown_in_srgb, sun::SunWithin};
use crate::{
    error::{Coded, Error, Result, Unsupported},
    packed::{Reader, Writer},
    stored::Kind,
    texture::{Texture, halved},
};

pub const MOST_ACROSS_A_PANORAMA: u32 = 8192;

const BRIGHTEST: f32 = 1e7;

#[derive(Clone, Debug, PartialEq)]
pub struct Panorama {
    pub sun: Option<SunWithin>,
    pub texture: Texture,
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

    fn in_levels(&self) -> Texture {
        let Self {
            width,
            height,
            ref texels,
            ..
        } = *self;
        let open_to: Vec<f32> = (0..height)
            .map(|row| down_to(f64::from(row) + 0.5, height).sin() as f32)
            .collect();

        let mut levels = vec![
            texels
                .par_iter()
                .map(|texel| shared_exponent::packed(*texel))
                .collect::<Vec<_>>()
                .into_flattened(),
        ];
        let mut level = halved(width, height, true, |x, y| {
            let [red, green, blue] = texels[y as usize * width as usize + x as usize];

            [red, green, blue, open_to[y as usize]]
        });

        for _ in 1..Coding::most_levels(width, height) {
            levels.push(
                level
                    .texels
                    .par_iter()
                    .map(|[red, green, blue, _]| shared_exponent::packed([*red, *green, *blue]))
                    .collect::<Vec<_>>()
                    .into_flattened(),
            );
            level = halved(level.width, level.height, true, |x, y| {
                level.texels[y as usize * level.width as usize + x as usize]
            });
        }

        Texture {
            coding: Coding::SharedExponent,
            width,
            height,
            levels,
            laid: None,
            colours: ColoursIn::Working,
        }
    }
}

impl Panorama {
    pub fn from_source(bytes: &[u8]) -> Result<Self> {
        let mut shot = Shot::read(bytes)?.into_the_working_space()?;

        let sun = sun::taken_out_of(&mut shot);

        Ok(Self {
            sun,
            texture: shot.in_levels(),
        })
    }

    pub fn packed(&self) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.maybe(self.sun.as_ref(), |writer, sun| sun.pack(writer));
        writer.bytes(&self.texture.packed());
        writer.done()
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader::new(Kind::Panorama, bytes);

        let sun = reader.maybe(SunWithin::unpack)?;
        let texture = Texture::unpacked(reader.bytes()?).map_err(|_| reader.unreadable())?;

        reader.end()?;
        whole_sky(texture.width, texture.height).map_err(|_| reader.unreadable())?;

        if texture.coding != Coding::SharedExponent || texture.laid.is_some() {
            return Err(reader.unreadable());
        }

        Ok(Self { sun, texture })
    }
}
