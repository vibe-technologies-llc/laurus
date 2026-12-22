use std::array;

use laurus_color::{ColoursIn, Space, Taken, Tone};
use rayon::prelude::*;

use super::{
    Is, Picture, decoded, deep_png,
    told::{Misread, told_by},
};
use crate::{
    dds,
    error::{Error, Result, Unsupported},
    ktx2::{self, Held},
};

const STEPS_OF_A_BYTE: usize = 256;
const STEPS_OF_TWO_BYTES: usize = 65_536;
const PIXELS_AT_ONCE: usize = 1 << 12;

pub struct Coloured {
    pub picture: Picture,
    pub colours: ColoursIn,
}

struct Lit([Vec<f64>; 3]);

impl Lit {
    fn by(space: &Space, steps: usize) -> Self {
        let last = (steps - 1) as f64;

        Self(array::from_fn(|part| {
            (0..steps)
                .map(|step| space.channel(part, step as f64 / last))
                .collect()
        }))
    }

    fn of<Part: Copy + Into<usize>>(&self, pixel: [Part; 4]) -> [f64; 3] {
        array::from_fn(|part| self.0[part][pixel[part].into()])
    }
}

fn stepped(taken: &Taken<'_>, light: [f64; 3], alpha: u8) -> [u8; 4] {
    let [red, green, blue] = taken
        .signal(light)
        .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);

    [red, green, blue, alpha]
}

fn space_told_by(bytes: &[u8]) -> Option<Space> {
    told_by(bytes).ok().flatten()
}

pub fn misread_of(bytes: &[u8]) -> Option<Misread> {
    told_by(bytes).err()
}

pub fn is_told_otherwise_than_srgb(bytes: &[u8]) -> bool {
    if ktx2::is_ktx2(bytes) {
        return ktx2::colours_in(bytes) != ColoursIn::Bt709;
    }

    space_told_by(bytes).is_some_and(|space| space.is_already_in() != Some(ColoursIn::Bt709))
}

pub fn colours_kept_in(bytes: &[u8]) -> ColoursIn {
    if ktx2::is_ktx2(bytes) {
        return ktx2::colours_in(bytes);
    }

    space_told_by(bytes).map_or(ColoursIn::Bt709, |space| {
        space.is_already_in().unwrap_or_else(|| space.narrowest())
    })
}

fn taken_into(mut picture: Picture, space: &Space, colours: ColoursIn) -> Coloured {
    if let Some(taken) = space.taken_into(colours) {
        let lit = Lit::by(space, STEPS_OF_A_BYTE);

        picture
            .pixels
            .par_iter_mut()
            .with_min_len(PIXELS_AT_ONCE)
            .for_each(|pixel| *pixel = stepped(&taken, lit.of(*pixel), pixel[3]));
    }

    Coloured { picture, colours }
}

impl Coloured {
    #[must_use]
    pub fn kept_in(self, colours: ColoursIn) -> Self {
        let own = Space::of(
            self.colours.primaries(),
            [Tone::SRGB, Tone::SRGB, Tone::SRGB],
        );

        match own.filter(|_| colours != self.colours) {
            Some(space) => taken_into(self.picture, &space, colours),
            None => self,
        }
    }

    pub fn of(bytes: &[u8], wanted: Option<ColoursIn>) -> Result<Self> {
        let Some(space) = space_told_by(bytes) else {
            let as_srgb = Self {
                picture: decoded(bytes)?,
                colours: ColoursIn::Bt709,
            };

            return Ok(as_srgb.kept_in(wanted.unwrap_or(ColoursIn::Bt709)));
        };

        let already = space.is_already_in();
        let colours = wanted.or(already).unwrap_or_else(|| space.narrowest());

        if already == Some(colours) {
            return Ok(Self {
                picture: decoded(bytes)?,
                colours,
            });
        }

        let deep = if Is::of(bytes) == Some(Is::Png) {
            deep_png(bytes)?
        } else {
            None
        };
        let Some((deep, taken)) = deep.zip(space.taken_into(colours)) else {
            return Ok(taken_into(decoded(bytes)?, &space, colours));
        };

        let lit = Lit::by(&space, STEPS_OF_TWO_BYTES);
        let pixels = deep
            .pixels
            .par_iter()
            .with_min_len(PIXELS_AT_ONCE)
            .map(|pixel| stepped(&taken, lit.of(*pixel), (pixel[3] >> 8) as u8))
            .collect();

        Ok(Self {
            picture: Picture {
                width: deep.width,
                height: deep.height,
                pixels,
            },
            colours,
        })
    }

    pub fn seen_in(bytes: &[u8]) -> Result<Self> {
        Self::held_in(bytes, None)
    }

    fn held_in(bytes: &[u8], wanted: Option<ColoursIn>) -> Result<Self> {
        let held = if ktx2::is_ktx2(bytes) {
            ktx2::read(bytes)?
        } else if dds::is_dds(bytes) {
            Held::Blocks(dds::read(bytes)?)
        } else {
            return Self::of(bytes, wanted);
        };

        let held = match held {
            Held::Picture(picture) => picture,

            Held::Blocks(texture) => texture
                .unfolded()
                .ok_or(Error::Unsupported(Unsupported::TwoChannelsAsAPicture))?,
        };

        Ok(match wanted {
            Some(colours) => held.kept_in(colours),
            None => held,
        })
    }
}

pub fn shown_in_srgb(bytes: &[u8]) -> Result<Picture> {
    Coloured::held_in(bytes, Some(ColoursIn::Bt709)).map(|held| held.picture)
}

#[cfg(test)]
pub mod tests;
