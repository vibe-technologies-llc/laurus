use std::collections::BTreeMap;

use super::Rig;
use crate::{
    error::Result,
    model::{Cut, Material, Model, Surface},
    packed::{Reader, Writer},
};

const OF_A_MATERIAL: u8 = 0;
const OF_A_LAMP: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OfAMaterial {
    Colour(u8),
    Metalness,
    Roughness,
    Glow(u8),
    GlowsTimes,
    StandsOut,
    CutBelow,
    Transmission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OfALamp {
    Colour(u8),
    Strength,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Turns {
    Material { material: u32, what: OfAMaterial },
    Lamp { lamp: u32, what: OfALamp },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    pub turns: Turns,
    pub at_rest: f32,
    pub joint: Option<u32>,
}

impl OfAMaterial {
    pub const EACH: [Self; 13] = [
        Self::Colour(0),
        Self::Colour(1),
        Self::Colour(2),
        Self::Colour(3),
        Self::Metalness,
        Self::Roughness,
        Self::Glow(0),
        Self::Glow(1),
        Self::Glow(2),
        Self::GlowsTimes,
        Self::StandsOut,
        Self::CutBelow,
        Self::Transmission,
    ];
}

impl OfALamp {
    pub const EACH: [Self; 4] = [
        Self::Colour(0),
        Self::Colour(1),
        Self::Colour(2),
        Self::Strength,
    ];
}

fn number_among<T: PartialEq>(each: &[T], one: &T) -> u8 {
    each.iter()
        .position(|other| other == one)
        .map_or(u8::MAX, |at| at as u8)
}

pub fn write_dial(writer: &mut Writer, dial: &Dial) {
    let (kind, number, what) = match &dial.turns {
        Turns::Material { material, what } => (
            OF_A_MATERIAL,
            *material,
            number_among(&OfAMaterial::EACH, what),
        ),

        Turns::Lamp { lamp, what } => (OF_A_LAMP, *lamp, number_among(&OfALamp::EACH, what)),
    };

    writer.byte(kind);
    writer.number(number);
    writer.byte(what);
    writer.floats(&[dial.at_rest]);
    writer.maybe(dial.joint.as_ref(), |writer, joint| writer.number(*joint));
}

pub fn read_dial(reader: &mut Reader<'_>) -> Result<Dial> {
    let kind = reader.byte()?;
    let number = reader.number()?;
    let what = usize::from(reader.byte()?);

    let turns = match kind {
        OF_A_MATERIAL => OfAMaterial::EACH.get(what).map(|what| Turns::Material {
            material: number,
            what: *what,
        }),

        OF_A_LAMP => OfALamp::EACH.get(what).map(|what| Turns::Lamp {
            lamp: number,
            what: *what,
        }),

        _ => None,
    };

    Ok(Dial {
        turns: turns.ok_or_else(|| reader.unreadable())?,
        at_rest: reader.float()?,
        joint: reader.maybe(Reader::number)?,
    })
}

impl Material {
    fn turned(&mut self, what: OfAMaterial, to: f32) {
        let share = to.clamp(0.0, 1.0);

        match what {
            OfAMaterial::Colour(part) => self.colour.factor[usize::from(part)] = share,
            OfAMaterial::Glow(part) => self.glow.factor[usize::from(part)] = to.max(0.0),

            OfAMaterial::GlowsTimes => {
                self.glow.factor = self.glow.factor.map(|part| {
                    let glows = part * to.max(0.0);

                    if glows.is_finite() { glows } else { part }
                });
            }

            OfAMaterial::StandsOut => self.relief.factor = to,
            OfAMaterial::Transmission => self.transmission = share,

            OfAMaterial::CutBelow => {
                if let Cut::Below(alpha) = &mut self.cut {
                    *alpha = share;
                }
            }

            OfAMaterial::Metalness => {
                if let Surface::MetalAndRoughness { metalness, .. } = &mut self.surface {
                    *metalness = share;
                }
            }

            OfAMaterial::Roughness => {
                if let Surface::MetalAndRoughness { roughness, .. } = &mut self.surface {
                    *roughness = share;
                }
            }
        }
    }
}

impl Model {
    pub fn turned_materials(&self, said: &[f32]) -> Vec<(usize, Material)> {
        let mut turned: BTreeMap<usize, Material> = BTreeMap::new();

        for (dial, to) in self.rig.dials.iter().zip(said) {
            let Turns::Material { material, what } = dial.turns else {
                continue;
            };
            let number = material as usize;

            if let Some(material) = self.materials.get(number) {
                turned.entry(number).or_insert(*material).turned(what, *to);
            }
        }

        turned.into_iter().collect()
    }

    pub fn materials_at_their_farthest(&self) -> Vec<Material> {
        let farthest: Vec<f32> = (0..self.rig.dials.len())
            .map(|dial| self.rig.farthest_a_dial_goes(dial))
            .collect();
        let mut materials = self.materials.clone();

        for (number, material) in self.turned_materials(&farthest) {
            materials[number] = material;
        }

        materials
    }
}

impl Rig {
    pub(crate) fn dials_are_whole(&self, materials: usize, lamps: usize) -> bool {
        self.dials.iter().all(|dial| {
            let is_there = match dial.turns {
                Turns::Material { material, .. } => (material as usize) < materials,
                Turns::Lamp { lamp, .. } => (lamp as usize) < lamps,
            };

            is_there
                && dial
                    .joint
                    .is_none_or(|joint| (joint as usize) < self.joints.len())
        })
    }

    pub fn farthest_a_dial_goes(&self, dial: usize) -> f32 {
        let keys = self
            .clips
            .iter()
            .flat_map(|clip| &clip.turnings)
            .filter(|turning| turning.morph as usize == dial)
            .flat_map(|turning| turning.keys.iter().map(|key| key.abs()));

        keys.fold(self.dials[dial].at_rest, f32::max)
    }
}
