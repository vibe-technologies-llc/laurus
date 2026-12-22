use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{entity::Entity, query::Without, world::World as Entities};
use glam::{DVec3, Vec3};
use laurus_asset::{Ground, Underfoot};
use laurus_physics::{Felt, Past, Physics, Stood};
use laurus_scene::{Standing, Strewn};

use crate::{
    navigation::{Promised, what_stands_still_is_placed},
    regions::Afar,
};

const LOOKED_OVER_EVERY: u32 = 15;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Laid {
    bottom: Standing,
    size: Vec3,
    signed: u64,
}

struct Coming {
    laid: Laid,
    ground: Arc<Promised<Option<Ground>>>,
}

#[derive(Default)]
struct Held {
    stands: Option<(Laid, Option<Arc<Ground>>)>,
    coming: Option<Coming>,
}

#[derive(Default)]
pub struct Boxes {
    held: BTreeMap<Entity, Held>,
    looked_over: u32,
}

fn bounds_of(bottom: &Standing, size: Vec3) -> [DVec3; 2] {
    let half = size.with_y(0.0) * 0.5;

    let corners = (0..8).map(|corner: u32| {
        let pick = |axis: u32, least: f32, most: f32| {
            if corner >> axis & 1 == 0 { least } else { most }
        };

        bottom.point(Vec3::new(
            pick(0, -half.x, half.x),
            pick(1, 0.0, size.y),
            pick(2, -half.z, half.z),
        ))
    });

    corners.fold(
        [DVec3::INFINITY, DVec3::NEG_INFINITY],
        |[least, most], corner| [least.min(corner), most.max(corner)],
    )
}

fn underfoot(felt: Felt, bottom: &Standing) -> Underfoot {
    let scale = f64::from(bottom.scale()).max(f64::MIN_POSITIVE);
    let back = bottom.turned.transpose().as_dmat3() * (1.0 / (scale * scale));

    Underfoot {
        triangles: felt
            .triangles
            .iter()
            .map(|corners| corners.map(|corner| (back * (corner - bottom.at)).as_vec3()))
            .collect(),
        is_filled: felt.is_filled,
    }
}

impl Held {
    fn follows(&mut self, physics: &Physics, bottom: Standing, size: Vec3) {
        let [least, most] = bounds_of(&bottom, size);

        let laid = Laid {
            bottom,
            size,
            signed: physics.solids_as_they_were(least, most, Past::default()),
        };
        let latest = self
            .coming
            .as_ref()
            .map(|coming| &coming.laid)
            .or(self.stands.as_ref().map(|(laid, _)| laid));

        if latest == Some(&laid) {
            return;
        }

        let still = physics.still_between(least, most, Past::default());

        let ground = Promised::to("sound what is strewn over", move || {
            let felt: Vec<Underfoot> = still
                .iter()
                .filter_map(Stood::felt)
                .map(|felt| underfoot(felt, &bottom))
                .collect();

            Ground::sounded(size, &felt)
        });

        self.coming = Some(Coming { laid, ground });
    }

    fn takes_what_has_come(&mut self, waits: bool) {
        let come = self
            .coming
            .take_if(|coming| waits || coming.ground.is_made());

        if let Some(Coming { laid, ground }) = come {
            let before = self.stands.take().and_then(|(_, before)| before);
            let ground = ground.kept().map(|ground| {
                before
                    .filter(|before| before.is_sounded_as(&ground))
                    .unwrap_or_else(|| Arc::new(ground))
            });

            self.stands = Some((laid, ground));
        }
    }
}

impl Boxes {
    pub fn ground_of(&self, entity: Entity) -> Option<&Arc<Ground>> {
        let (_, ground) = self.held.get(&entity)?.stands.as_ref()?;

        ground.as_ref()
    }

    pub fn follow(&mut self, entities: &mut Entities, stands_still: bool, waits: bool) {
        let boxes: Vec<(Entity, Standing, Vec3)> = entities
            .query_filtered::<(Entity, &Strewn, &Standing), Without<Afar>>()
            .iter(entities)
            .filter_map(|(entity, strewn, standing)| {
                let (bottom, size) = strewn.box_about(standing)?;

                Some((entity, bottom, size))
            })
            .collect();

        self.held
            .retain(|entity, _| boxes.iter().any(|(boxed, ..)| boxed == entity));

        if boxes.is_empty() {
            return;
        }

        self.looked_over = (self.looked_over + 1) % LOOKED_OVER_EVERY;

        let is_new = boxes
            .iter()
            .any(|(entity, ..)| !self.held.contains_key(entity));

        if waits || is_new || self.looked_over == 0 {
            let is_yet_to_step =
                !stands_still && entities.resource::<Physics>().has_placed_nothing();

            if stands_still {
                what_stands_still_is_placed(entities);
            }

            let apart = is_yet_to_step
                .then(|| Physics::of_what_stands_still_in(entities))
                .flatten();
            let physics = apart
                .as_ref()
                .unwrap_or_else(|| entities.resource::<Physics>());

            for (entity, bottom, size) in boxes {
                self.held
                    .entry(entity)
                    .or_default()
                    .follows(physics, bottom, size);
            }
        }

        for held in self.held.values_mut() {
            held.takes_what_has_come(waits);
        }
    }
}

#[cfg(test)]
mod tests;
