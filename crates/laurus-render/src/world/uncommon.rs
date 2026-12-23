use std::{collections::BTreeMap, iter};

use glam::Vec3;
use laurus_core::MOST_SETS_BESIDE;
use laurus_vk::Texture;

use super::{
    Material, MaterialNumber, Textured, ValueRow,
    coded::{WORDS_OF_A_ROW, row_of, words_of},
    slot_among, written,
};
use crate::{error::Result, shaders};

const UNCOMMON: u32 = 1 << 28;
const SHEEN_AT: usize = 0;
const ITS_ROUGHNESS_AT: usize = 3;
const PICTURES_AT: [usize; 2] = [4, 5];
const SETS_AT: usize = 6;
const BITS_OF_A_SET: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheen {
    pub colour: Textured<Vec3>,
    pub colour_set: u8,
    pub roughness: Textured<f32>,
    pub roughness_set: u8,
}

pub(super) struct Rows {
    pub own: shaders::Material,
    pub uncommon: Option<shaders::Material>,
}

pub(super) struct Entered {
    pub own: shaders::Material,
    pub beside: Option<(u32, shaders::Material)>,
}

#[derive(Default)]
pub(super) struct UncommonRows(BTreeMap<u32, ValueRow>);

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

impl Sheen {
    fn in_a_row(&self, textures: &[Texture]) -> Result<shaders::Material> {
        let [colour_set, roughness_set] =
            [self.colour_set, self.roughness_set].map(|set| u32::from(set.min(MOST_SETS_BESIDE)));
        let colour = self
            .colour
            .factor
            .max(Vec3::ZERO)
            .min(Vec3::ONE)
            .to_array()
            .map(f32::to_bits);
        let mut words = [0; WORDS_OF_A_ROW];

        words[SHEEN_AT..][..colour.len()].copy_from_slice(&colour);
        words[ITS_ROUGHNESS_AT] = self.roughness.factor.clamp(0.0, 1.0).to_bits();

        for (at, texture) in PICTURES_AT
            .into_iter()
            .zip([self.colour.texture, self.roughness.texture])
        {
            words[at] = slot_among(textures, texture)?;
        }

        words[SETS_AT] = colour_set | roughness_set << BITS_OF_A_SET;

        Ok(row_of(&words))
    }
}

impl Material {
    fn sheen_that_shows(&self) -> Option<&Sheen> {
        let has_a_solid_face = self.transmission <= 0.0 && self.waves <= 0.0 && self.runs.is_none();

        self.sheen
            .as_ref()
            .filter(|sheen| has_a_solid_face && sheen.colour.factor.max_element() > 0.0)
    }
}

pub(super) const fn is_uncommon(material: &shaders::Material) -> bool {
    material.flags & UNCOMMON != 0
}

pub(super) const fn as_common(flags: u32) -> u32 {
    flags & !UNCOMMON
}

impl Rows {
    pub fn of(material: &Material, textures: &[Texture]) -> Result<Self> {
        Ok(Self {
            own: written(material, textures)?,
            uncommon: material
                .sheen_that_shows()
                .map(|sheen| sheen.in_a_row(textures))
                .transpose()?,
        })
    }

    pub fn with_the_uncommon_textures_of(mut self, had: Option<&shaders::Material>) -> Self {
        if let (Some(row), Some(had)) = (&mut self.uncommon, had) {
            let had = words_of(had);
            let mut words = words_of(row);

            for at in PICTURES_AT {
                words[at] = had[at];
            }

            *row = row_of(&words);
        }

        self
    }
}

impl Entered {
    pub fn at(self, own: u32) -> impl Iterator<Item = (u32, shaders::Material)> {
        iter::once((own, self.own)).chain(self.beside)
    }
}

impl UncommonRows {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn rows(&self) -> impl Iterator<Item = &ValueRow> {
        self.0.values()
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
        let numbered = self.0.entry(own).or_insert_with(|| ValueRow {
            numbered: number(),
            pictures: PICTURES_AT.iter().map(|at| 1_u64 << at).sum(),
        });
        let number = numbered.numbered.number;

        Entered {
            own: shaders::Material {
                flags: rows.own.flags | UNCOMMON,
                ground: number,
                ..rows.own
            },
            beside: Some((number, uncommon)),
        }
    }
}
