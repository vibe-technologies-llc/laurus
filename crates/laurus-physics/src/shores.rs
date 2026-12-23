use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DVec2, DVec3, Vec3};
use laurus_core::{
    sea::shore::{Shore, Soundings},
    span,
};
use laurus_scene::{Clock, Standing, Water};

use crate::{
    groundwork::Groundwork,
    hanging::{Hanging, Whereabouts},
    physics::Physics,
    sounding::{AllSounded, FirstSounded, Lies},
    still::Stood,
    swells::Winds,
    vehicles::IsABody,
};

const HIGHEST_GROUND: f64 = 1.0e4;
const LEAST_UPRIGHT: f32 = 0.9999;

#[derive(Clone, Copy, PartialEq)]
struct Lying {
    middle: DVec3,
    half: DVec2,
}

#[derive(Default, Resource)]
pub struct Shores {
    of: AllSounded<Entity, Lying>,
}

impl Lying {
    fn of(water: &Water, standing: &Standing) -> Option<Self> {
        let [right, down] = [Vec3::X * water.wide * 0.5, Vec3::Z * water.long * 0.5]
            .map(|half| (standing.turned * half).as_dvec3().abs());

        (standing.toward(Vec3::Y).y > LEAST_UPRIGHT).then(|| Self {
            middle: standing.at,
            half: DVec2::new(right.x + down.x, right.z + down.z),
        })
    }
}

impl Lies for Lying {
    type Sounded = Shore;

    fn bounds(&self) -> [DVec3; 2] {
        let half = DVec3::new(self.half.x, 0.0, self.half.y);

        [
            self.middle - half - DVec3::Y * Soundings::deepest(),
            self.middle + half + DVec3::Y * HIGHEST_GROUND,
        ]
    }

    fn signs(&self, hasher: &mut DefaultHasher) {
        for part in self
            .middle
            .to_array()
            .into_iter()
            .chain(self.half.to_array())
        {
            part.to_bits().hash(hasher);
        }
    }

    fn sounds(&self, stands: &[Stood]) -> Option<Shore> {
        let _sounds = span("sound a shore");
        let mut soundings = Soundings::over(self.half)?;

        for stands in stands {
            let is_ground = stands.is_ground();

            stands.each_triangle(&mut |corners| {
                soundings.meets(corners.map(|corner| corner - self.middle), is_ground);
            });
        }

        soundings.shore()
    }
}

impl Shores {
    pub fn of(&self, water: Entity) -> Option<&Arc<Shore>> {
        self.of.get(&water)
    }
}

fn waved(
    whereabouts: &Whereabouts<'_, '_>,
    winds: &Winds<'_, '_>,
    waters: &Query<'_, '_, (Entity, &Water)>,
) -> BTreeMap<Entity, Lying> {
    waters
        .iter()
        .filter(|(_, water)| water.ripples > 0.0 && winds.blow())
        .filter_map(|(entity, water)| {
            Some((entity, Lying::of(water, &whereabouts.standing(entity))?))
        })
        .collect()
}

pub fn shores_are_sounded(
    mut shores: ResMut<'_, Shores>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    whereabouts: Whereabouts<'_, '_>,
    winds: Winds<'_, '_>,
    waters: Query<'_, '_, (Entity, &Water)>,
) {
    shores.of.follow(
        &waved(&whereabouts, &winds, &waters),
        &physics,
        clock.steps,
        |_| FirstSounded::AtOnce,
    );
}

pub fn shores_are_sounded_at_rest(
    mut shores: ResMut<'_, Shores>,
    groundwork: Res<'_, Groundwork>,
    whereabouts: Whereabouts<'_, '_>,
    winds: Winds<'_, '_>,
    waters: Query<'_, '_, (Entity, &Water)>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    shores.of.follow_at_rest(
        &waved(&whereabouts, &winds, &waters),
        &groundwork,
        |entity| whereabouts.is_carried_by_none_of(entity, &bodies),
    );
}
