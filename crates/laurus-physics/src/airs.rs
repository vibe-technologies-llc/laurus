use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, Vec3};

use crate::{
    fluids::{Fluid, LIGHTEST_THAT_IS_WATER},
    form::vector,
    hanging::Hanging as _,
    physics::{InSolids, Physics},
};

pub fn winds_laid_out(world: &mut World) -> Vec<Entity> {
    let mut fluids = world.query::<(Entity, &Fluid)>();

    let mut winds: Vec<Entity> = fluids
        .iter(world)
        .filter(|(_, fluid)| {
            f64::from(fluid.density) < LIGHTEST_THAT_IS_WATER && fluid.speed != 0.0
        })
        .map(|(entity, _)| entity)
        .collect();

    winds.sort_unstable();
    winds
}

pub fn blown_through_at(world: &World, winds: &[Entity], at: DVec3) -> DVec3 {
    let physics = world.resource::<Physics>();
    let holds = |solids: &InSolids| {
        solids.solids.iter().any(|(_, handle)| {
            physics
                .world
                .colliders
                .get(*handle)
                .is_some_and(|solid| solid.shape().contains_point(solid.position(), vector(at)))
        })
    };

    winds
        .iter()
        .filter(|wind| world.get::<InSolids>(**wind).is_some_and(holds))
        .filter_map(|wind| {
            let speed = world.get::<Fluid>(*wind)?.speed;

            Some(world.standing(*wind).toward(Vec3::NEG_Z).as_dvec3() * f64::from(speed))
        })
        .sum()
}
