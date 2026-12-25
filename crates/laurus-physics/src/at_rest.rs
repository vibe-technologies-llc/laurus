use bevy_ecs::{
    entity::Entity,
    hierarchy::Children,
    query::With,
    system::{Query, SystemParam},
    world::World,
};
use laurus_scene::{Between, EvenAtRest, OutOfPlay};

use crate::{
    joints::Jointed,
    limbs::Limbs,
    physics::{Embodied, InSolids, Physics},
    shoves::Shoved,
    sleeping_on::{LiesTillAllHaveCome, SleepsOn},
    soft::{LiesSoft, Softened},
    vehicles::IsABody,
};

type HeldByTheSolver = (
    Embodied,
    InSolids,
    Between,
    Jointed,
    Shoved,
    LiesTillAllHaveCome,
    Softened,
);

#[derive(SystemParam)]
pub struct Rested<'w, 's> {
    bodies: Query<'w, 's, (), (With<OutOfPlay>, IsABody)>,
    below: Query<'w, 's, &'static Children, EvenAtRest>,
}

impl Rested<'_, '_> {
    pub fn hangs_from(&self, joint: Entity) -> bool {
        !self.bodies.is_empty()
            && self
                .below
                .iter_descendants(joint)
                .any(|below| self.bodies.contains(below))
    }
}

pub fn leaves_the_solver(world: &mut World, entity: Entity) {
    let sleeps = world
        .get::<Embodied>(entity)
        .zip(world.get_resource::<Physics>())
        .is_some_and(|(embodied, physics)| physics.is_asleep(embodied));
    let mut left = world.entity_mut(entity);

    if sleeps {
        left.insert(SleepsOn);
    }

    if let Some(lay) = left.get::<Softened>().and_then(Softened::lies) {
        left.insert(LiesSoft(lay));
    }

    left.remove::<HeldByTheSolver>();

    let limbs = left
        .get_mut::<Limbs>()
        .map(|mut limbs| limbs.lie_as_they_are())
        .unwrap_or_default();

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        physics.let_go_limbs.extend(limbs);
    }
}

pub fn is_pushed_by_nothing_since(world: &mut World, entity: Entity) {
    world.entity_mut(entity).remove::<Shoved>();
}
