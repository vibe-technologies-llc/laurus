use bevy_ecs::{
    component::Component,
    entity::Entity,
    resource::Resource,
    system::{Query, Res, ResMut},
    world::World,
};
use glam::{DQuat, DVec3};
use laurus_scene::Clock;
use rapier3d_f64::prelude::{Collider, RigidBody};

use crate::{
    cloth::{Blowing, Gusts},
    form::vector,
    hanging::{Hanging as _, would_be_a_body},
    parts::Body,
    physics::{Embodied, Physics, cubic_metres_of, thinness_of, turn_of, wide},
    plane::WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE,
};

const AIR: f64 = 1.2;
const HOLDS_BACK_A_BLUNT_THING: f64 = 1.0;
const SHARE_OF_ITS_WEIGHT_THAT_WAKES_IT: f64 = 0.05;
const SIDES: [f64; 2] = [-0.5, 0.5];
const PARTS: f64 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Resource)]
pub struct Air(pub Blowing);

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Blown {
    pub share: f64,
    pushed_by: DVec3,
}

struct Faces {
    middle: DVec3,
    half: DVec3,
    square_metres: DVec3,
    turned: DQuat,
}

struct Wind<'a> {
    gusts: &'a Gusts,
    about: DVec3,
    share: f64,
}

impl Faces {
    fn of(solid: &Collider, (catches, in_a_plane): (f64, bool)) -> Self {
        let around = solid.shape().compute_local_aabb();
        let half = wide(around.half_extents());
        let filled = (cubic_metres_of(solid) / (8.0 * half.element_product()))
            .clamp(0.0, 1.0)
            .cbrt();
        let as_deep_as_written = if in_a_plane {
            1.0 - thinness_of(solid.user_data)
        } else {
            1.0
        };

        let deep = half * DVec3::new(1.0, 1.0, as_deep_as_written);
        let turned = turn_of(*solid.position());

        Self {
            middle: wide(solid.position().translation) + turned * wide(around.center()),
            half,
            square_metres: DVec3::new(deep.y * deep.z, deep.x * deep.z, deep.x * deep.y)
                * (4.0 * filled * catches),
            turned,
        }
    }

    fn resists(&self, slips: DVec3) -> DVec3 {
        self.square_metres * (AIR * HOLDS_BACK_A_BLUNT_THING / 2.0 * slips.length())
    }

    fn held_still_by(&self, air: DVec3) -> DVec3 {
        let against = self.turned.inverse() * air;

        self.turned * (against * self.resists(against))
    }

    fn pushed_at(&self, side: DVec3) -> DVec3 {
        self.middle + self.turned * (self.half * side)
    }

    fn pushed(&self, slips: DVec3, (kilograms, seconds): (f64, f64)) -> DVec3 {
        let against = self.turned.inverse() * slips;
        let resists = self.resists(against) / PARTS;
        let never_past_the_air = DVec3::ONE + resists * (seconds * PARTS / kilograms);

        self.turned * (against * resists / never_past_the_air) * seconds
    }
}

impl Wind<'_> {
    fn at(&self, at: DVec3) -> DVec3 {
        self.gusts.at((at - self.about).as_vec3()).as_dvec3() * self.share
    }
}

fn faces_of<'a>(
    physics: &'a Physics,
    body: &'a RigidBody,
    parts: &Body,
) -> impl Iterator<Item = Faces> + 'a {
    let caught = (f64::from(parts.blown), physics.plane.is_some());

    body.colliders()
        .iter()
        .filter_map(|solid| physics.world.colliders.get(*solid))
        .filter(|solid| !solid.is_sensor())
        .map(move |solid| Faces::of(solid, caught))
}

fn sides() -> impl Iterator<Item = DVec3> {
    SIDES
        .into_iter()
        .flat_map(|x| SIDES.map(|y| [x, y]))
        .flat_map(|[x, y]| SIDES.map(|z| DVec3::new(x, y, z)))
}

impl Blown {
    fn is_woken(&self, pushed: DVec3, kilograms: f64) -> bool {
        let weighs = kilograms * WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE;

        pushed.distance(self.pushed_by) > weighs * SHARE_OF_ITS_WEIGHT_THAT_WAKES_IT
    }
}

pub fn is_blown(body: &Body) -> bool {
    body.blown > 0.0 && !body.is_led()
}

pub fn middle_of_a_body(world: &World, entity: Entity) -> Option<DVec3> {
    let physics = world.get_resource::<Physics>()?;
    let body = physics
        .world
        .bodies
        .get(world.get::<Embodied>(entity)?.body)?;

    Some(wide(body.center_of_mass()))
}

pub fn lowest_and_highest_of_what_carries(world: &World, entity: Entity) -> Option<[f64; 2]> {
    let carries = world.itself_or_above(entity, |entity| would_be_a_body(world, entity))?;
    let physics = world.get_resource::<Physics>()?;

    let body = physics
        .world
        .bodies
        .get(world.get::<Embodied>(carries)?.body)?;

    let around = physics.solids_around(body)?;

    Some([around.mins.y, around.maxs.y])
}

pub fn winds_push(
    mut physics: ResMut<'_, Physics>,
    (air, clock): (Res<'_, Air>, Res<'_, Clock>),
    mut blown: Query<'_, '_, (&Body, &Embodied, &mut Blown)>,
) {
    let seconds = clock.passed.as_secs_f64();
    let Air(blowing) = *air;
    let mut pushes = Vec::new();

    for (parts, embodied, mut blown) in &mut blown {
        let Some(body) = physics
            .world
            .bodies
            .get(embodied.body)
            .filter(|body| body.is_dynamic())
        else {
            continue;
        };

        let about = wide(body.center_of_mass());
        let wind = Wind {
            gusts: &Gusts::about(about, &blowing),
            about,
            share: blown.share,
        };
        let kilograms = body.mass();
        let of_the_picture = |push: DVec3| {
            if physics.plane.is_some() {
                push.with_z(0.0)
            } else {
                push
            }
        };

        let air_there = wind.at(about);
        let pushed: DVec3 = faces_of(&physics, body, parts)
            .map(|faces| of_the_picture(faces.held_still_by(air_there)))
            .sum();
        let wakes = body.is_sleeping() && blown.is_woken(pushed, kilograms);

        if body.is_sleeping() && !wakes {
            continue;
        }

        blown.pushed_by = pushed;

        if blowing.is_still() || kilograms <= 0.0 {
            continue;
        }

        pushes.clear();
        pushes.extend(faces_of(&physics, body, parts).flat_map(|faces| {
            sides()
                .map(|side| {
                    let at = faces.pushed_at(side);
                    let slips = wind.at(at) - wide(body.velocity_at_point(vector(at)));

                    (
                        at,
                        of_the_picture(faces.pushed(slips, (kilograms, seconds))),
                    )
                })
                .collect::<Vec<_>>()
        }));

        let Some(body) = physics.world.bodies.get_mut(embodied.body) else {
            continue;
        };

        for (at, impulse) in pushes.drain(..) {
            body.apply_impulse_at_point(vector(impulse), vector(at), wakes);
        }
    }
}

#[cfg(test)]
mod tests;
