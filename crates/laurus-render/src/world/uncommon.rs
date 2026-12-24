use std::{collections::BTreeMap, iter};

use glam::{Vec2, Vec3};
use laurus_core::MOST_SETS_BESIDE;
use laurus_vk::Texture;

use super::{
    Material, MaterialNumber, NO_TEXTURE, Textured, ValueRow,
    coded::{RowWords, WORDS_OF_A_ROW, row_of, words_of},
    slot_among, written,
};
use crate::{error::Result, shaders};

const UNCOMMON: u32 = 1 << 28;
pub(super) const SEEPS: u32 = 1 << 29;
const SHEEN_AT: usize = 0;
const ITS_ROUGHNESS_AT: usize = 3;
const PICTURES_OF_THE_SHEEN_AT: [usize; 2] = [4, 5];
const SETS_AT: usize = 6;
const METRES_SEEPED_AT: usize = 7;
const SHARE_THAT_SEEPS_AT: usize = 10;
const SEEPS_FORWARD_AT: usize = 11;
const PICTURES_OF_WHAT_SEEPS_AT: [usize; 3] = [12, 13, 14];
const COAT_AT: usize = 15;
const ROUGHNESS_OF_A_COAT_AT: usize = 16;
const PICTURES_OF_THE_COAT_AT: [usize; 3] = [17, 18, 19];
const RELIEF_OF_A_COAT_AT: usize = 20;
const GRAIN_AT: usize = 21;
const TURN_OF_A_GRAIN_AT: usize = 22;
const PICTURE_OF_THE_GRAIN_AT: usize = 24;
const BITS_OF_A_SET: u32 = 3;
const SETS_OF_THE_SHEEN: usize = 2;
const SETS_BEFORE_THE_COAT: usize = 5;
const SETS_BEFORE_THE_GRAIN: usize = 8;
const FARTHEST_SEEPED: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheen {
    pub colour: Textured<Vec3>,
    pub colour_set: u8,
    pub roughness: Textured<f32>,
    pub roughness_set: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seeping {
    pub metres: Textured<Vec3>,
    pub metres_set: u8,
    pub share: Textured<f32>,
    pub share_set: u8,
    pub forward: Textured<f32>,
    pub forward_set: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coat {
    pub strength: Textured<f32>,
    pub strength_set: u8,
    pub roughness: Textured<f32>,
    pub roughness_set: u8,
    pub relief: Textured<f32>,
    pub relief_set: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grain {
    pub strength: Textured<f32>,
    pub set: u8,
    pub turned: f32,
}

pub(super) struct Rows {
    pub own: shaders::Material,
    pub uncommon: Option<shaders::Material>,
}

pub(super) struct Entered {
    pub own: shaders::Material,
    pub beside: Option<(u32, shaders::Material)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Uncommon {
    pub sheens: bool,
    pub seeps: bool,
    pub polished: bool,
}

#[derive(Default)]
pub(super) struct UncommonRows(BTreeMap<u32, (ValueRow, Uncommon)>);

impl Default for Sheen {
    fn default() -> Self {
        Self {
            colour: Textured {
                factor: Vec3::ZERO,
                texture: None,
            },
            colour_set: 0,
            roughness: Textured {
                factor: 0.0,
                texture: None,
            },
            roughness_set: 0,
        }
    }
}

impl Default for Seeping {
    fn default() -> Self {
        let nothing = Textured {
            factor: 0.0,
            texture: None,
        };

        Self {
            metres: Textured {
                factor: Vec3::ZERO,
                texture: None,
            },
            metres_set: 0,
            share: nothing,
            share_set: 0,
            forward: nothing,
            forward_set: 0,
        }
    }
}

impl Default for Coat {
    fn default() -> Self {
        let of = |factor| Textured {
            factor,
            texture: None,
        };

        Self {
            strength: of(0.0),
            strength_set: 0,
            roughness: of(0.0),
            roughness_set: 0,
            relief: of(1.0),
            relief_set: 0,
        }
    }
}

impl Default for Grain {
    fn default() -> Self {
        Self {
            strength: Textured {
                factor: 0.0,
                texture: None,
            },
            set: 0,
            turned: 0.0,
        }
    }
}

fn nothing_uncommon() -> RowWords {
    let mut words = [0; WORDS_OF_A_ROW];

    for at in pictures_at() {
        words[at] = NO_TEXTURE;
    }

    words
}

fn pictures_at() -> impl Iterator<Item = usize> {
    PICTURES_OF_THE_SHEEN_AT
        .into_iter()
        .chain(PICTURES_OF_WHAT_SEEPS_AT)
        .chain(PICTURES_OF_THE_COAT_AT)
        .chain([PICTURE_OF_THE_GRAIN_AT])
}

fn sets_from<const COUNT: usize>(first: usize, sets: [u8; COUNT]) -> u32 {
    sets.into_iter()
        .zip(first..)
        .map(|(set, at)| u32::from(set.min(MOST_SETS_BESIDE)) << (at as u32 * BITS_OF_A_SET))
        .sum()
}

impl Sheen {
    fn enters(&self, words: &mut RowWords, textures: &[Texture]) -> Result<()> {
        let colour = self
            .colour
            .factor
            .max(Vec3::ZERO)
            .min(Vec3::ONE)
            .to_array()
            .map(f32::to_bits);

        words[SHEEN_AT..][..colour.len()].copy_from_slice(&colour);
        words[ITS_ROUGHNESS_AT] = self.roughness.factor.clamp(0.0, 1.0).to_bits();

        for (at, texture) in PICTURES_OF_THE_SHEEN_AT
            .into_iter()
            .zip([self.colour.texture, self.roughness.texture])
        {
            words[at] = slot_among(textures, texture)?;
        }

        words[SETS_AT] |= sets_from(0, [self.colour_set, self.roughness_set]);

        Ok(())
    }
}

impl Seeping {
    fn enters(&self, words: &mut RowWords, textures: &[Texture]) -> Result<()> {
        let metres = self
            .metres
            .factor
            .max(Vec3::ZERO)
            .min(Vec3::splat(FARTHEST_SEEPED))
            .to_array()
            .map(f32::to_bits);

        words[METRES_SEEPED_AT..][..metres.len()].copy_from_slice(&metres);
        words[SHARE_THAT_SEEPS_AT] = self.share.factor.clamp(0.0, 1.0).to_bits();
        words[SEEPS_FORWARD_AT] = self.forward.factor.clamp(-1.0, 1.0).to_bits();

        for (at, texture) in PICTURES_OF_WHAT_SEEPS_AT.into_iter().zip([
            self.metres.texture,
            self.share.texture,
            self.forward.texture,
        ]) {
            words[at] = slot_among(textures, texture)?;
        }

        words[SETS_AT] |= sets_from(
            SETS_OF_THE_SHEEN,
            [self.metres_set, self.share_set, self.forward_set],
        );

        Ok(())
    }
}

impl Coat {
    fn enters(&self, words: &mut RowWords, textures: &[Texture]) -> Result<()> {
        words[COAT_AT] = self.strength.factor.clamp(0.0, 1.0).to_bits();
        words[ROUGHNESS_OF_A_COAT_AT] = self.roughness.factor.clamp(0.0, 1.0).to_bits();
        words[RELIEF_OF_A_COAT_AT] = self.relief.factor.to_bits();

        for (at, texture) in PICTURES_OF_THE_COAT_AT.into_iter().zip([
            self.strength.texture,
            self.roughness.texture,
            self.relief.texture,
        ]) {
            words[at] = slot_among(textures, texture)?;
        }

        words[SETS_AT] |= sets_from(
            SETS_BEFORE_THE_COAT,
            [self.strength_set, self.roughness_set, self.relief_set],
        );

        Ok(())
    }
}

impl Grain {
    fn enters(&self, words: &mut RowWords, textures: &[Texture]) -> Result<()> {
        let turned = Vec2::from_angle(self.turned).to_array().map(f32::to_bits);

        words[GRAIN_AT] = self.strength.factor.clamp(0.0, 1.0).to_bits();
        words[TURN_OF_A_GRAIN_AT..][..turned.len()].copy_from_slice(&turned);
        words[PICTURE_OF_THE_GRAIN_AT] = slot_among(textures, self.strength.texture)?;
        words[SETS_AT] |= sets_from(SETS_BEFORE_THE_GRAIN, [self.set]);

        Ok(())
    }
}

impl Material {
    fn has_a_solid_face(&self) -> bool {
        self.transmission <= 0.0 && self.waves <= 0.0 && self.runs.is_none()
    }

    fn sheen_that_shows(&self) -> Option<&Sheen> {
        self.sheen
            .as_ref()
            .filter(|sheen| self.has_a_solid_face() && sheen.colour.factor.max_element() > 0.0)
    }

    fn seeping_that_shows(&self) -> Option<&Seeping> {
        self.seeps.as_ref().filter(|seeping| {
            self.has_a_solid_face()
                && seeping.share.factor > 0.0
                && seeping.metres.factor.max_element() > 0.0
        })
    }

    fn coat_that_shows(&self) -> Option<&Coat> {
        self.coat
            .as_ref()
            .filter(|coat| self.has_a_solid_face() && coat.strength.factor > 0.0)
    }

    fn grain_that_shows(&self) -> Option<&Grain> {
        self.grain
            .as_ref()
            .filter(|grain| self.has_a_solid_face() && grain.strength.factor > 0.0)
    }

    fn uncommon_row(&self, textures: &[Texture]) -> Result<Option<shaders::Material>> {
        let sheen = self.sheen_that_shows();
        let seeping = self.seeping_that_shows();
        let coat = self.coat_that_shows();
        let grain = self.grain_that_shows();

        if sheen.is_none() && seeping.is_none() && coat.is_none() && grain.is_none() {
            return Ok(None);
        }

        let mut words = nothing_uncommon();

        if let Some(sheen) = sheen {
            sheen.enters(&mut words, textures)?;
        }

        if let Some(seeping) = seeping {
            seeping.enters(&mut words, textures)?;
        }

        if let Some(coat) = coat {
            coat.enters(&mut words, textures)?;
        }

        if let Some(grain) = grain {
            grain.enters(&mut words, textures)?;
        }

        Ok(Some(row_of(&words)))
    }
}

fn says(row: &shaders::Material, at: usize, count: usize) -> bool {
    words_of(row)[at..][..count]
        .iter()
        .any(|word| f32::from_bits(*word) > 0.0)
}

pub(super) const fn is_uncommon(material: &shaders::Material) -> bool {
    material.flags & UNCOMMON != 0
}

pub(super) const fn seeps(material: &shaders::Material) -> bool {
    material.flags & SEEPS != 0
}

pub(super) fn lets_light_seep(uncommon: &shaders::Material) -> bool {
    Uncommon::of(uncommon).seeps
}

pub(super) const fn as_common(flags: u32) -> u32 {
    flags & !(UNCOMMON | SEEPS)
}

impl Rows {
    pub fn of(material: &Material, textures: &[Texture]) -> Result<Self> {
        Ok(Self {
            own: written(material, textures)?,
            uncommon: material.uncommon_row(textures)?,
        })
    }

    pub fn with_the_uncommon_textures_of(mut self, had: Option<&shaders::Material>) -> Self {
        if let (Some(row), Some(had)) = (&mut self.uncommon, had) {
            let had = words_of(had);
            let mut words = words_of(row);

            for at in pictures_at() {
                words[at] = had[at];
            }

            *row = row_of(&words);
        }

        self
    }
}

impl Uncommon {
    fn of(row: &shaders::Material) -> Self {
        Self {
            sheens: says(row, SHEEN_AT, 3),
            seeps: says(row, SHARE_THAT_SEEPS_AT, 1),
            polished: says(row, COAT_AT, 1) || says(row, GRAIN_AT, 1),
        }
    }

    pub const fn and(self, other: Self) -> Self {
        Self {
            sheens: self.sheens || other.sheens,
            seeps: self.seeps || other.seeps,
            polished: self.polished || other.polished,
        }
    }

    pub const fn is_anything(self) -> bool {
        self.sheens || self.seeps || self.polished
    }
}

impl Entered {
    pub fn at(self, own: u32) -> impl Iterator<Item = (u32, shaders::Material)> {
        iter::once((own, self.own)).chain(self.beside)
    }
}

impl UncommonRows {
    pub fn shows(&self) -> Uncommon {
        self.0
            .values()
            .map(|(_, shows)| *shows)
            .fold(Uncommon::default(), Uncommon::and)
    }

    pub fn rows(&self) -> impl Iterator<Item = &ValueRow> {
        self.0.values().map(|(row, _)| row)
    }

    pub fn enters(
        &mut self,
        own: u32,
        rows: Rows,
        number: impl FnOnce() -> MaterialNumber,
    ) -> Entered {
        let Some(uncommon) = rows.uncommon else {
            self.0.remove(&own);

            return Entered {
                own: rows.own,
                beside: None,
            };
        };
        let shows = Uncommon::of(&uncommon);
        let (row, shown) = self.0.entry(own).or_insert_with(|| {
            let row = ValueRow {
                numbered: number(),
                pictures: pictures_at().map(|at| 1_u64 << at).sum(),
            };

            (row, shows)
        });
        let number = row.numbered.number;
        let of_what_seeps = if shows.seeps { SEEPS } else { 0 };

        *shown = shows;

        Entered {
            own: shaders::Material {
                flags: rows.own.flags | UNCOMMON | of_what_seeps,
                ground: number,
                ..rows.own
            },
            beside: Some((number, uncommon)),
        }
    }
}
