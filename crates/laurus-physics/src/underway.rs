use std::f64::consts::TAU;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::{DVec3, Mat3, Vec3};
use laurus_core::sea::SeaNow;
use laurus_scene::{Clock, Place, Standing};
use rapier3d_f64::{
    parry::bounding_volume::BoundingVolume,
    prelude::{
        Aabb, Collider, ColliderHandle, QueryFilter, QueryFilterFlags, RigidBody, RigidBodyHandle,
    },
};

use crate::{
    apart::KeptApart,
    boats::{Boat, Rudder, Screw, fittings_of, is_pushed_along, sails_on},
    fluids::{Flow, Fluid},
    form::vector,
    hanging::{Hanging, would_be_a_body},
    parts::Body,
    physics::{Embodied, Moving, Physics, near, owner, pose_of, turn_of, wide},
    rivers::Rivers,
    swells::{seas_of_the_last, swells_in},
    vehicles::{Car, Driving, Hands, Hub, Rolling, Vehicle, Wheel, hubs_of, rolls_on},
};

const METRES_BEYOND_WHERE_IT_MAY_GET: f64 = 4.0;
const METRES_A_SECOND_IT_MAY_GAIN_IN_ONE: f64 = 15.0;
const FARTHEST_A_WHEEL_ROLLS_IN_A_FRAME: f64 = 5.0;
const FARTHEST_A_WAVE_REACHES_OVER_ITS_WATER: f64 = 8.0;
const SECONDS_LOOKED_AHEAD_FOR_WHAT_IS_MET: f64 = 0.15;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spinning {
    pub spins: f64,
    pub sunk: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Underway {
    pub place: Place,
    pub moving: Moving,
    pub driving: Driving,
    pub wheels: Vec<Spinning>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Beside {
    pub entity: Entity,
    pub place: Place,
    pub moving: Moving,
}

pub(crate) fn place_of_body(parent: &Standing, scale: f32, body: &RigidBody) -> Place {
    let pose = body.position();

    Place {
        scale,
        ..parent.place_of(&Standing {
            at: wide(pose.translation),
            turned: Mat3::from_quat(turn_of(*pose).as_quat()) * (parent.scale() * scale),
        })
    }
}

fn standing_above(world: &World, entity: Entity) -> Standing {
    world
        .get::<ChildOf>(entity)
        .map_or_else(Standing::default, |above| {
            Hanging::standing(world, above.parent())
        })
}

fn hubs_in(world: &World, vehicle: Entity) -> Vec<Hub> {
    hubs_of(
        vehicle,
        world,
        |below| would_be_a_body(world, below),
        |below| {
            Some((
                world.get::<Wheel>(below)?,
                world.get::<Rolling>(below).copied().unwrap_or_default(),
            ))
        },
    )
}

pub fn is_driven(world: &World, entity: Entity) -> bool {
    world.get::<Vehicle>(entity).is_some() || world.get::<Boat>(entity).is_some()
}

pub fn underway(world: &World, entity: Entity) -> Option<Underway> {
    let place = world.get::<Place>(entity)?.clone();
    let wheels = if world.get::<Vehicle>(entity).is_some() {
        hubs_in(world, entity)
            .iter()
            .map(|hub| Spinning {
                spins: hub.rolling.spins,
                sunk: hub.rolling.sunk,
            })
            .collect()
    } else {
        Vec::new()
    };

    Some(Underway {
        place,
        moving: world.get::<Moving>(entity).copied().unwrap_or_default(),
        driving: world.get::<Driving>(entity).copied().unwrap_or_default(),
        wheels,
    })
}

pub fn goes_on_as(world: &mut World, entity: Entity, underway: &Underway) {
    let hubs = if underway.wheels.is_empty() {
        Vec::new()
    } else {
        hubs_in(world, entity)
    };

    if let Some(mut place) = world.get_mut::<Place>(entity) {
        *place = underway.place.clone();
    }

    if let Some(mut moving) = world.get_mut::<Moving>(entity) {
        *moving = underway.moving;
    }

    if is_driven(world, entity) {
        world.entity_mut(entity).insert(underway.driving);
    }

    for (hub, spinning) in hubs.iter().zip(&underway.wheels) {
        world.entity_mut(hub.entity).insert(Rolling {
            spins: spinning.spins,
            sunk: spinning.sunk,
            ..hub.rolling
        });
    }
}

struct Filled<'a> {
    entity: Entity,
    fluid: &'a Fluid,
    within: (ColliderHandle, &'a Collider),
    toward: DVec3,
    gravity: DVec3,
}

impl<'a> Filled<'a> {
    fn flows(&self, world: &'a World, sea: &'a SeaNow, seconds: f64) -> Flow<'a> {
        Flow::of(
            self.fluid,
            self.within,
            self.toward,
            self.gravity,
            seconds,
            swells_in(world, sea, self.entity),
        )
    }
}

struct Aside<'a> {
    world: &'a World,
    physics: Physics,
}

impl Aside<'_> {
    fn is_joined_by(
        &mut self,
        from: &Physics,
        (entity, place, moving): (Entity, &Place, &Moving),
    ) -> Option<RigidBodyHandle> {
        let original = from
            .world
            .bodies
            .get(self.world.get::<Embodied>(entity)?.body)?;
        let mut body = original.clone();

        body.set_position(
            pose_of(&standing_above(self.world, entity).with(place)),
            true,
        );
        body.set_linvel(vector(moving.velocity.as_dvec3()), true);
        body.set_angvel(vector(moving.spin.as_dvec3()), true);

        let aside = &mut self.physics.world;
        let handle = aside.bodies.insert(body);

        for solid in original.colliders() {
            if let Some(solid) = from.world.colliders.get(*solid) {
                aside
                    .colliders
                    .insert_with_parent(solid.clone(), handle, &mut aside.bodies);
            }
        }

        Some(handle)
    }

    fn holds_what_stands_within(&mut self, from: &Physics, reaches: Aabb, but: Entity) {
        let is_met = |_, solid: &Collider| owner(solid.user_data) != Some(but);
        let filter = QueryFilter {
            flags: QueryFilterFlags::EXCLUDE_SENSORS | QueryFilterFlags::EXCLUDE_DYNAMIC,
            ..QueryFilter::default()
        }
        .predicate(&is_met);
        let there = from.world.query_pipeline_with_filter(filter);

        for (_, solid) in there.intersect_aabb_conservative(reaches) {
            let mut solid = solid.clone();

            let stands = *solid.position();

            solid.set_position(stands);
            self.physics.world.colliders.insert(solid);
        }
    }

    fn floats(&mut self, body: RigidBodyHandle, boat: &Boat, flows: &[Flow<'_>]) {
        let world = &mut self.physics.world;
        let Some(floats) = world.bodies.get(body) else {
            return;
        };

        let keel = boat.keel(turn_of(*floats.position()));
        let pushes: Vec<_> = floats
            .colliders()
            .iter()
            .filter_map(|solid| world.colliders.get(*solid))
            .flat_map(|solid| {
                flows
                    .iter()
                    .filter(|flow| flow.may_push(solid))
                    .flat_map(|flow| flow.pushes_a_body(flows, solid, floats, Some(&keel)))
            })
            .collect();

        if let Some(body) = world.bodies.get_mut(body) {
            for push in pushes {
                body.apply_impulse_at_point(vector(push.impulse), vector(push.at), true);
            }
        }
    }
}

fn reach_of(from: &Physics, body: &RigidBody) -> f64 {
    let middle = body.position().translation;

    body.colliders()
        .iter()
        .filter_map(|solid| from.world.colliders.get(*solid))
        .map(|solid| {
            let around = solid.compute_aabb();

            wide(around.center() - middle).length() + wide(around.half_extents()).length()
        })
        .fold(0.0, f64::max)
}

pub fn drives_again(
    world: &World,
    entity: Entity,
    from: &Underway,
    hands: &[Hands],
    beside: &[Beside],
) -> Vec<Underway> {
    let seconds = world.resource::<Clock>().passed.as_secs_f64();
    let physics = world.resource::<Physics>();
    let body = world
        .get::<Embodied>(entity)
        .and_then(|embodied| physics.world.bodies.get(embodied.body));

    let Some(body) = body.filter(|_| physics.plane.is_none() && seconds > 0.0) else {
        return Vec::new();
    };

    let mut aside = Aside {
        world,
        physics: Physics::default(),
    };

    aside.physics.world.gravity = physics.world.gravity;
    aside.physics.world.integration_parameters = physics.world.integration_parameters;

    let parent = standing_above(world, entity);
    let lasts = seconds * hands.len() as f64;
    let speed = f64::from(from.moving.velocity.length())
        .max(wide(body.linvel()).length())
        .min(METRES_A_SECOND_IT_MAY_GAIN_IN_ONE * 10.0);

    let reach = reach_of(physics, body)
        + METRES_BEYOND_WHERE_IT_MAY_GET
        + (speed + METRES_A_SECOND_IT_MAY_GAIN_IN_ONE * lasts) * lasts;
    let middle = parent.with(&from.place).at;

    let reaches = Aabb::from_half_extents(vector(middle), vector(DVec3::splat(reach)));

    aside.holds_what_stands_within(physics, reaches, entity);
    aside
        .physics
        .world
        .detect_collisions(&KeptApart::default(), &());

    let Some(handle) = aside.is_joined_by(physics, (entity, &from.place, &from.moving)) else {
        return Vec::new();
    };

    for one in beside.iter().filter(|one| {
        one.entity != entity
            && standing_above(world, one.entity)
                .with(&one.place)
                .at
                .distance(middle)
                < reach
    }) {
        aside.is_joined_by(physics, (one.entity, &one.place, &one.moving));
    }

    let vehicle = world.get::<Vehicle>(entity);
    let boat = world.get::<Boat>(entity).filter(|_| vehicle.is_none());
    let mut hubs = vehicle.map_or_else(Vec::new, |_| hubs_in(world, entity));

    for (hub, spinning) in hubs.iter_mut().zip(&from.wheels) {
        hub.rolling.spins = spinning.spins;
        hub.rolling.sunk = spinning.sunk;
    }

    let fluids = boat.map_or_else(Vec::new, |_| fluids_within(world, physics, reaches));
    let seas = seas_of_the_last(world, hands.len(), seconds);
    let mut fittings = boat.map_or_else(Vec::new, |_| {
        fittings_of(
            entity,
            world,
            |below| would_be_a_body(world, below),
            |below| {
                Some((
                    world.get::<Screw>(below),
                    world.get::<Rudder>(below),
                    world.get::<Rolling>(below),
                ))
            },
        )
    });
    let mut now = from.driving;
    let mut gone = Vec::with_capacity(hands.len());

    for (hands, sea) in hands.iter().zip(&seas) {
        now.is_handled(hands, vehicle);

        if let Some(boat) = boat {
            let flows: Vec<Flow<'_>> = fluids
                .iter()
                .map(|filled| filled.flows(world, sea, seconds))
                .chain(rivers_within(world, physics, reaches, seconds))
                .collect();

            aside.floats(handle, boat, &flows);

            let chassis = sails_on(
                &aside.physics,
                handle,
                &flows,
                boat,
                &mut now,
                &mut fittings,
                seconds,
            );

            if let Some(chassis) = chassis {
                is_pushed_along(&mut aside.physics, handle, &chassis, true);
            }
        } else if let Some(vehicle) = vehicle {
            rolls_on(
                &mut aside.physics,
                handle,
                vehicle,
                &mut now,
                &mut hubs,
                seconds,
            );
        }

        aside
            .physics
            .world
            .step_with_events(&KeptApart::default(), &());

        let Some(body) = aside.physics.world.bodies.get(handle) else {
            break;
        };

        gone.push(Underway {
            place: place_of_body(&parent, from.place.scale, body),
            moving: Moving {
                velocity: near(body.linvel()),
                spin: near(body.angvel()),
            },
            driving: now,
            wheels: hubs
                .iter()
                .map(|hub| Spinning {
                    spins: hub.rolling.spins,
                    sunk: hub.rolling.sunk,
                })
                .collect(),
        });
    }

    gone
}

fn fluids_within<'a>(world: &'a World, physics: &'a Physics, reaches: Aabb) -> Vec<Filled<'a>> {
    let mut around = reaches;

    around.mins.y -= FARTHEST_A_WAVE_REACHES_OVER_ITS_WATER;

    physics
        .world
        .query_pipeline_with_filter(QueryFilter::default())
        .intersect_aabb_conservative(around)
        .filter_map(|(handle, _)| {
            let within = physics.world.colliders.get(handle)?;
            let entity = owner(within.user_data).filter(|_| within.is_sensor())?;

            Some(Filled {
                entity,
                fluid: world.get::<Fluid>(entity)?,
                within: (handle, within),
                toward: Hanging::standing(world, entity)
                    .toward(Vec3::NEG_Z)
                    .as_dvec3(),
                gravity: wide(physics.world.gravity),
            })
        })
        .collect()
}

fn rivers_within<'a>(
    world: &'a World,
    physics: &Physics,
    reaches: Aabb,
    seconds: f64,
) -> impl Iterator<Item = Flow<'a>> {
    world
        .resource::<Rivers>()
        .flows(wide(physics.world.gravity), seconds)
        .filter(move |flow| flow.reaches_with_its_crests().intersects(&reaches))
}

fn wheels_seem(
    world: &World,
    physics: &Physics,
    (entity, vehicle): (Entity, &Vehicle),
    driving: &Driving,
    before: &Standing,
    seconds: f64,
) -> Option<Vec<(Entity, Rolling)>> {
    let is = Hanging::standing(world, entity);
    let body = world.get::<Embodied>(entity)?.body;
    let [was, at] = [before, &is].map(pose_of);
    let steered = -driving.steered() * f64::from(vehicle.steers).to_radians();

    let car = Car {
        physics,
        vehicle,
        body,
        at,
        seconds,
    };

    Some(
        hubs_in(world, entity)
            .into_iter()
            .map(|hub| {
                let steered = if hub.wheel.steers { steered } else { 0.0 };
                let felt = car.feels(&hub, steered);
                let [from, to] = [was, at].map(|stands| wide((stands * hub.in_body).translation));
                let ahead = DVec3::Y.cross(felt.axle).normalize_or_zero();

                let went = (to - from).dot(ahead);
                let is_held = driving.handbrake && hub.wheel.held_by_hand
                    || went.abs() > FARTHEST_A_WHEEL_ROLLS_IN_A_FRAME;

                let turns = if is_held {
                    0.0
                } else {
                    went / f64::from(hub.wheel.radius)
                };

                (
                    hub.entity,
                    Rolling {
                        turned: (hub.rolling.turned + turns).rem_euclid(TAU),
                        spins: turns / seconds,
                        touches: felt.touch.is_some(),
                        load: felt.load,
                        slip: 0.0,
                        ..seen_at_once(felt.sunk, steered)
                    },
                )
            })
            .collect(),
    )
}

fn seen_at_once(sunk: f64, steered: f64) -> Rolling {
    Rolling {
        sunk,
        was_sunk: sunk,
        steered,
        was_steered: steered,
        ..Rolling::default()
    }
}

fn screws_seem(
    world: &World,
    physics: &Physics,
    (entity, boat): (Entity, &Boat),
    driving: &Driving,
    seconds: f64,
) -> Option<Vec<(Entity, Rolling)>> {
    let middle = physics
        .world
        .bodies
        .get(world.get::<Embodied>(entity)?.body)?
        .mass_properties()
        .local_mprops
        .local_com
        .z;
    let steered = driving.steered() * f64::from(boat.steers).to_radians();
    let turns = f64::from(driving.gear.signum()) * f64::from(driving.rpm) / 60.0 * TAU * seconds;

    let fittings = fittings_of(
        entity,
        world,
        |below| would_be_a_body(world, below),
        |below| {
            Some((
                world.get::<Screw>(below),
                world.get::<Rudder>(below),
                world.get::<Rolling>(below),
            ))
        },
    );

    Some(
        fittings
            .into_iter()
            .map(|fitting| {
                let steered = match (fitting.steers, fitting.in_body.translation.z < middle) {
                    (false, _) => 0.0,
                    (true, true) => -steered,
                    (true, false) => steered,
                };
                let turned = if fitting.is_a_screw() {
                    (fitting.rolling.turned + turns).rem_euclid(TAU)
                } else {
                    0.0
                };

                (
                    fitting.entity,
                    Rolling {
                        turned,
                        spins: turns / seconds,
                        touches: fitting.rolling.touches,
                        ..seen_at_once(0.0, steered)
                    },
                )
            })
            .collect(),
    )
}

pub fn seems_driven(
    world: &mut World,
    entity: Entity,
    driving: Driving,
    before: &Standing,
    seconds: f64,
) {
    if seconds <= 0.0 {
        return;
    }

    let physics = world.resource::<Physics>();
    let is = Hanging::standing(world, entity);
    let ahead = is.toward(Vec3::NEG_Z).as_dvec3();
    let seen = match (world.get::<Vehicle>(entity), world.get::<Boat>(entity)) {
        (Some(vehicle), _) => {
            wheels_seem(world, physics, (entity, vehicle), &driving, before, seconds)
        }

        (None, Some(boat)) => screws_seem(world, physics, (entity, boat), &driving, seconds),
        (None, None) => None,
    };
    let Some(seen) = seen else {
        return;
    };

    let touching = seen.iter().filter(|(_, rolling)| rolling.touches).count();

    let mut seems = driving;

    seems.speed = ((is.at - before.at).dot(ahead) / seconds) as f32;
    seems.touching = u32::try_from(touching).unwrap_or(u32::MAX);
    world.entity_mut(entity).insert(seems);

    for (fitting, rolling) in seen {
        world.entity_mut(fitting).insert(rolling);
    }
}

pub fn bodies_about(world: &World, of: &[Entity], reach: f64) -> Vec<Entity> {
    let physics = world.resource::<Physics>();
    let mut about = Vec::new();

    for entity in of {
        let Some(body) = world
            .get::<Embodied>(*entity)
            .and_then(|embodied| physics.world.bodies.get(embodied.body))
        else {
            continue;
        };
        let velocity = world
            .get::<Moving>(*entity)
            .map_or(DVec3::ZERO, |moving| moving.velocity.as_dvec3());
        let ahead = vector(velocity * SECONDS_LOOKED_AHEAD_FOR_WHAT_IS_MET);
        let there = physics
            .world
            .query_pipeline_with_filter(QueryFilter::exclude_fixed().exclude_sensors());

        for solid in body
            .colliders()
            .iter()
            .filter_map(|solid| physics.world.colliders.get(*solid))
        {
            let mut around = solid.compute_aabb().loosened(reach);

            around.mins = around.mins.min(around.mins + ahead);
            around.maxs = around.maxs.max(around.maxs + ahead);

            for (_, met) in there.intersect_aabb_conservative(around) {
                let borne_by = met
                    .parent()
                    .and_then(|met| physics.world.bodies.get(met))
                    .and_then(|met| owner(met.user_data))
                    .filter(|met| world.get::<Body>(*met).is_some());

                if let Some(met) = borne_by
                    && met != *entity
                    && !about.contains(&met)
                {
                    about.push(met);
                }
            }
        }
    }

    about
}

pub fn rests(world: &World, entity: Entity) -> bool {
    world
        .get::<Embodied>(entity)
        .and_then(|embodied| world.resource::<Physics>().world.bodies.get(embodied.body))
        .is_none_or(|body| body.is_sleeping())
}
