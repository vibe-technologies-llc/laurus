use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_scene::Standing;

use crate::{
    fluids::Fluid,
    physics::{InSolids, Physics},
    plane::within_the_plane,
    swells::Sheet,
};

pub fn face_of_a_pond_over(world: &World, pond: Entity, at: DVec3) -> Option<f64> {
    let physics = world.resource::<Physics>();
    let fluid = world.get::<Fluid>(pond)?;
    let held = world.get::<InSolids>(pond)?;
    let standing = world.get::<Standing>(pond)?;
    let at = within_the_plane(at);

    physics
        .flows_of(pond, fluid, held, standing, 0.0, Sheet::default())
        .filter_map(|flow| flow.over(at))
        .map(|face| face.top)
        .max_by(f64::total_cmp)
}
