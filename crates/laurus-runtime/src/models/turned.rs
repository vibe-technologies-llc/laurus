use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::Vec3;
use laurus_asset::{Model, OfALamp, Rig, Turns};
use laurus_color::Primaries;
use laurus_render::{Fitted, Material, MeshId, OutfitId, World};
use laurus_scene as scene;

use super::{Dressing, Guise, Held, Models, material_of, out_of_bt709, warmed};
use crate::{
    meanings::{Meant, as_meant_with},
    motion::Posture,
    regions::Afar,
};

pub struct Worn {
    id: OutfitId,
    instead: BTreeMap<MeshId, MeshId>,
    said: Vec<f32>,
}

#[derive(Clone, Copy)]
pub struct Dimmer {
    colour: [usize; 3],
    strength: usize,
}

type Posed<'a> = (
    Entity,
    (&'a scene::Model, Option<&'a Meant<scene::Model>>),
    &'a Posture,
    Dressing<'a>,
);

fn turns_a_material(rig: &Rig) -> bool {
    rig.dials
        .iter()
        .any(|dial| matches!(dial.turns, Turns::Material { .. }))
}

impl Dimmer {
    pub fn of(rig: &Rig, lamp: usize) -> Option<Self> {
        let dial = |asked| {
            rig.dials.iter().position(|dial| match dial.turns {
                Turns::Lamp { lamp: other, what } => other as usize == lamp && what == asked,
                Turns::Material { .. } => false,
            })
        };

        Some(Self {
            colour: [
                dial(OfALamp::Colour(0))?,
                dial(OfALamp::Colour(1))?,
                dial(OfALamp::Colour(2))?,
            ],
            strength: dial(OfALamp::Strength)?,
        })
    }

    pub fn candela(self, said: &[f32], kelvin: Option<f32>) -> Option<Vec3> {
        let dial = |at: usize| said.get(at).map(|said| said.max(0.0));
        let [red, green, blue] = self.colour;

        let colour = [dial(red)?, dial(green)?, dial(blue)?];
        let candela = colour.map(|part| part * dial(self.strength).unwrap_or(0.0));

        candela
            .iter()
            .all(|part| part.is_finite())
            .then(|| warmed(out_of_bt709(candela), kelvin, Primaries::WORKING))
    }
}

impl Held {
    pub(super) fn mesh_worn_by(&self, (whose, wears): (u32, &str), mesh: MeshId) -> MeshId {
        self.mesh_lent_to(wears, mesh)
            .or_else(|| self.outfits.get(&whose)?.instead.get(&mesh).copied())
            .unwrap_or(mesh)
    }

    fn turned_to(&self, said: &[f32]) -> Vec<(usize, Material)> {
        let asked = self.shade.asked_of("", &self.variant);

        self.model
            .turned_materials(said)
            .into_iter()
            .map(|(number, material)| (number, material_of(&material, &self.textures, &asked)))
            .collect()
    }

    fn wears_what_is_said(
        &mut self,
        whose: u32,
        said: &[f32],
        world: &mut World,
    ) -> laurus_render::Result<bool> {
        let worn = self.outfits.get(&whose);

        if worn.is_some_and(|worn| worn.said == said)
            || worn.is_none() && said == self.model.rig.dials_at_rest()
        {
            return Ok(false);
        }

        let turned = self.turned_to(said);

        if let Some(worn) = self.outfits.get_mut(&whose) {
            world.alters(worn.id, &turned)?;
            worn.said = said.to_vec();

            return Ok(false);
        }

        let Fitted { id, instead } = world.puts_on(self.parcel, &turned)?;

        self.outfits.insert(
            whose,
            Worn {
                id,
                instead,
                said: said.to_vec(),
            },
        );

        Ok(true)
    }

    pub(super) fn forgets_what_was_said(&mut self) {
        for worn in self.outfits.values_mut() {
            worn.said.clear();
        }
    }
}

pub fn at_its_farthest(model: &mut Model) -> Vec<laurus_asset::Material> {
    let farthest = model.materials_at_their_farthest();

    std::mem::replace(&mut model.materials, farthest)
}

impl Models {
    pub fn follow_the_dials(&mut self, entities: &mut Entities, world: &mut World) {
        let mut wear = BTreeSet::new();
        let mut is_changed = false;
        let mut posed = entities.query_filtered::<Posed<'_>, Without<Afar>>();

        for (entity, (asked, meant), posture, dressing) in posed.iter(entities) {
            if !turns_a_material(posture.rig()) {
                continue;
            }

            let asked = as_meant_with(asked, meant);

            let Some(held) = self.worn_by_mut(&asked, Guise::of(dressing)) else {
                continue;
            };

            if !posture.is_of(&asked.file, &held.model.rig) {
                continue;
            }

            let whose = entity.index_u32();

            match held.wears_what_is_said(whose, posture.dials(), world) {
                Ok(is_new) => is_changed |= is_new,

                Err(error) => tracing::error!(
                    error = &error as &dyn std::error::Error,
                    model = asked.file,
                    "what a clip makes of a material could not be shown"
                ),
            }

            wear.insert((held.parcel, whose));
        }

        for held in self.held.values_mut().flatten() {
            let parcel = held.parcel;
            let taken_off = held
                .outfits
                .extract_if(.., |whose, _| !wear.contains(&(parcel, *whose)));

            for (_, worn) in taken_off {
                world.takes_off(worn.id);
                is_changed = true;
            }
        }

        self.changes += u64::from(is_changed);
    }
}
