use std::iter::successors;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DVec3, Vec3};
use rapier3d_f64::{
    parry::query::RayIntersection,
    prelude::{Collider, ColliderHandle, InteractionGroups, QueryFilter, Ray},
};

use crate::{
    form::vector,
    parts::Walker,
    physics::{Embodied, Met, Physics, near, owner},
    plane::Plane,
    sounds::Sounds,
};

const LEAST_UPRIGHT_GROUND: f32 = 0.4;

pub fn who_walks(world: &World, entity: Entity) -> Option<Entity> {
    it_and_all_above(world, entity).find(|entity| world.get::<Walker>(*entity).is_some())
}

fn it_and_all_above(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    successors(Some(entity), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
}

pub(crate) fn is_ground_for(world: &World, solid: Entity, top: Entity) -> bool {
    world.get::<Walker>(solid).is_none() && it_and_all_above(world, solid).all(|above| above != top)
}

pub(crate) fn faces_up_enough(
    entity: Entity,
    from: DVec3,
    hit: &RayIntersection,
    made_of: Option<Sounds>,
) -> Option<Met> {
    let facing = near(hit.normal);

    (hit.time_of_impact > 0.0 && facing.y >= LEAST_UPRIGHT_GROUND).then_some(Met {
        entity,
        at: from + DVec3::NEG_Y * hit.time_of_impact,
        facing: facing.normalize_or(Vec3::Y),
        distance: hit.time_of_impact,
        made_of,
    })
}

pub fn ground_under(world: &World, whose: Entity, from: DVec3, farthest: f64) -> Option<Met> {
    let physics = world.get_resource::<Physics>()?;

    if physics.plane.is_some_and(Plane::is_seen_from_above) {
        return None;
    }

    let walker = who_walks(world, whose);
    let top = walker.unwrap_or(whose);

    let meets = walker
        .and_then(|walker| world.get::<Embodied>(walker))
        .map_or_else(InteractionGroups::all, |legs| physics.meets(legs.body));
    let is_ground = |_: ColliderHandle, solid: &Collider| {
        owner(solid.user_data).is_some_and(|owner| is_ground_for(world, owner, top))
    };

    let filter = QueryFilter::new()
        .exclude_sensors()
        .groups(meets)
        .predicate(&is_ground);

    let down = Ray::new(vector(physics.felt_at(from)), vector(DVec3::NEG_Y));
    let (handle, hit) = physics
        .world
        .cast_ray_and_get_normal(&down, farthest, true, filter)?;

    let of = physics.world.colliders.get(handle)?.user_data;

    let at = from + DVec3::NEG_Y * hit.time_of_impact;

    faces_up_enough(owner(of)?, from, &hit, physics.stuff_at(of, at))
}
