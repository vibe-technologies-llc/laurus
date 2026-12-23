use std::{collections::BTreeMap, hash::DefaultHasher, sync::Arc};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::DVec3;
use laurus_core::{
    river::rapids::{Reach, Whitened},
    span,
};
use laurus_scene::Clock;

use crate::{
    groundwork::Groundwork,
    hanging::Whereabouts,
    physics::Physics,
    rivers::Rivers,
    sounding::{AllSounded, FirstSounded, Lies},
    still::Stood,
    vehicles::IsABody,
};

#[derive(Default, Resource)]
pub struct Rapids {
    of: AllSounded<(Entity, usize), Arc<Reach>>,
}

impl Lies for Arc<Reach> {
    type Sounded = Whitened;

    fn bounds(&self) -> [DVec3; 2] {
        Reach::bounds(self)
    }

    fn signs(&self, hasher: &mut DefaultHasher) {
        Reach::signs(self, hasher);
    }

    fn sounds(&self, stands: &[Stood]) -> Option<Whitened> {
        let _sounds = span("look for where a river is white");
        let mut sounding = self.sounded()?;

        for stands in stands {
            let is_ground = stands.is_ground();

            stands.each_triangle(&mut |corners| sounding.meets(corners, is_ground));
        }

        sounding.whitened()
    }
}

impl Rapids {
    pub fn of(&self, river: Entity, reach: usize) -> Option<&Arc<Whitened>> {
        self.of.get(&(river, reach))
    }
}

fn reaches(rivers: &Rivers) -> BTreeMap<(Entity, usize), Arc<Reach>> {
    rivers
        .reaches()
        .map(|(river, number, reach)| ((river, number), Arc::clone(reach)))
        .collect()
}

pub fn rapids_are_sounded(
    mut rapids: ResMut<'_, Rapids>,
    rivers: Res<'_, Rivers>,
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
) {
    let first = if rapids.of.knows_nothing_yet() {
        FirstSounded::AtOnce
    } else {
        FirstSounded::Beside
    };

    rapids
        .of
        .follow(&reaches(&rivers), &physics, clock.steps, |_| first);
}

pub fn rapids_are_sounded_at_rest(
    mut rapids: ResMut<'_, Rapids>,
    rivers: Res<'_, Rivers>,
    groundwork: Res<'_, Groundwork>,
    whereabouts: Whereabouts<'_, '_>,
    bodies: Query<'_, '_, (), IsABody>,
) {
    rapids
        .of
        .follow_at_rest(&reaches(&rivers), &groundwork, |entity| {
            whereabouts.is_carried_by_none_of(entity, &bodies)
        });
}
