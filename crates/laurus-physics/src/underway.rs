use std::{f64::consts::TAU, mem};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    world::{Mut, World},
};
use glam::{DVec3, Mat3, Vec3};
use laurus_core::sea::SeaNow;
use laurus_scene::{Clock, Place, Standing, truly_standing};
use rapier3d_f64::{
    parry::bounding_volume::BoundingVolume,
    prelude::{
        Aabb, Collider, QueryFilter, QueryFilterFlags, RigidBody, RigidBodyBuilder, RigidBodyHandle,
    },
};

use crate::{
    apart::KeptApart,
    basins::Basins,
    boats::{Boat, Fitting, Rudder, Screw, fittings_of, is_pushed_along, sails_on},
    craft::Craft,
    fluids::{Flow, Fluid, Within},
    form::vector,
    hanging::{Hanging, would_be_a_body},
    parts::Body,
    physics::{Embodied, Moving, Physics, is_of_tiles, near, owner, turn_of, wide},
    plane::Plane,
    rivers::Rivers,
    stirs::Stirs,
    swells::{seas_of_the_last, sheet_over},
    vehicles::{Car, Driving, Hands, Hub, Rolling, Vehicle, Wheel, hubs_of, rolls_on},
    wakes::Ridden,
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

#[derive(Clone, Debug, PartialEq)]
pub struct Again {
    pub entity: Entity,
    pub from: Underway,
    pub hands: Vec<Hands>,
}

pub(crate) fn place_after_a_step(
    plane: Option<Plane>,
    parent: &Standing,
    place: &Place,
    body: &RigidBody,
) -> Place {
    if plane.is_some() {
        Plane::place_after(parent, place, body.position())
    } else {
        place_of_body(parent, place.scale, body)
    }
}

fn place_of_body(parent: &Standing, scale: f32, body: &RigidBody) -> Place {
    let pose = body.position();

    Place {
        scale,
        ..parent.place_of(&Standing {
            at: wide(pose.translation),
            turned: Mat3::from_quat(turn_of(*pose).as_quat()) * (parent.scale() * scale),
        })
    }
}

fn craft_of(world: &World, craft: Entity) -> Craft {
    Craft::of(
        world
            .get_resource::<Physics>()
            .and_then(|physics| physics.plane),
        &Hanging::standing(world, craft),
    )
}

fn hubs_in(world: &World, vehicle: Entity) -> Vec<Hub> {
    hubs_of(
        vehicle,
        &craft_of(world, vehicle),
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

pub fn wheels_of(world: &World, vehicle: Entity) -> Vec<(Entity, Rolling)> {
    let mut hubs = hubs_in(world, vehicle);

    hubs.sort_by_key(Hub::front_to_back_then_left_to_right);
    hubs.into_iter()
        .map(|hub| (hub.entity, hub.rolling))
        .collect()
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
    within: Within<'a>,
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
            sheet_over(world, sea, self.entity),
        )
    }
}

pub fn tied_to(
    world: &World,
    entity: Entity,
    goes_with_it: impl Fn(Entity) -> bool,
) -> Vec<Entity> {
    let physics = world.resource::<Physics>();
    let body_of = |entity| world.get::<Embodied>(entity).map(|embodied| embodied.body);
    let mut tied = vec![entity];
    let mut looked_at = 0;

    while let Some(from) = tied.get(looked_at).copied() {
        looked_at += 1;

        let Some(body) = body_of(from) else {
            continue;
        };

        let mut others: Vec<Entity> = physics
            .world
            .impulse_joints
            .attached_joints(body)
            .filter_map(|(one, other, ..)| {
                let other = if one == body { other } else { one };
                let tied = owner(physics.world.bodies.get(other)?.user_data)?;

                (body_of(tied) == Some(other)).then_some(tied)
            })
            .collect();

        others.sort_by_key(|entity| entity.index_u32());

        for other in others {
            if !tied.contains(&other) && goes_with_it(other) {
                tied.push(other);
            }
        }
    }

    tied
}

pub fn all_go_on_as(world: &mut World, all: &[(Entity, Underway)]) {
    for (entity, underway) in all {
        goes_on_as(world, *entity, underway);
    }

    for (entity, underway) in all {
        let stands = Hanging::standing(world, *entity);
        let body = world.get_mut::<Embodied>(*entity).map(|mut embodied| {
            embodied.stood = underway.place.clone();
            embodied.body
        });

        world.resource_scope(|_, mut physics: Mut<'_, Physics>| {
            let stands = physics.pose_of(&stands);

            if let Some(body) = body.and_then(|body| physics.world.bodies.get_mut(body)) {
                body.set_position(stands, true);
            }
        });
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
        (entity, stands, moving): (Entity, Standing, &Moving),
    ) -> Option<RigidBodyHandle> {
        let original = from
            .world
            .bodies
            .get(self.world.get::<Embodied>(entity)?.body)?;
        let mut body = original.clone();

        let moving = moving.felt_in(self.physics.plane);

        body.set_position(self.physics.pose_of(&stands), true);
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

    fn holds_what_stands_within(&mut self, from: &Physics, reaches: Aabb, but: &[Entity]) {
        let is_met =
            |_, solid: &Collider| owner(solid.user_data).is_none_or(|owner| !but.contains(&owner));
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

    fn are_tied_as_there(&mut self, from: &Physics, bodies: &[(RigidBodyHandle, RigidBodyHandle)]) {
        let aside = &mut self.physics.world;
        let mut bodies = bodies.to_vec();
        let mut tied = Vec::new();
        let mut looked_at = 0;
        let of_the_train = bodies.len();

        while looked_at < of_the_train {
            let (there, _) = bodies[looked_at];

            looked_at += 1;

            for (one, other, handle, joint) in from.world.impulse_joints.attached_joints(there) {
                if tied.contains(&handle) {
                    continue;
                }

                tied.push(handle);

                let [one, other] = [one, other].map(|end| {
                    if let Some((_, here)) = bodies.iter().find(|(there, _)| *there == end) {
                        return *here;
                    }

                    let stands = from.world.bodies.get(end).map(|body| *body.position());
                    let here = aside
                        .insert_body(RigidBodyBuilder::fixed().pose(stands.unwrap_or_default()));

                    bodies.push((end, here));
                    here
                });

                aside.insert_impulse_joint(one, other, joint.data);
            }
        }
    }

    fn rides(&self, body: RigidBodyHandle, steps_ago: u64) -> Ridden {
        let stirs = self.world.get_resource::<Stirs>();

        self.physics
            .world
            .bodies
            .get(body)
            .zip(stirs)
            .map_or(Ridden::NOTHING, |(body, stirs)| {
                self.physics.rides(stirs.wakes(), body, steps_ago)
            })
    }

    fn floats(
        &mut self,
        body: RigidBodyHandle,
        (boat, craft): (Option<&Boat>, &Craft),
        flows: &[Flow<'_>],
        rides: &Ridden,
    ) {
        let world = &mut self.physics.world;
        let Some(floats) = world.bodies.get(body) else {
            return;
        };

        let keel = boat.map(|boat| boat.keel(turn_of(craft.borne_by(*floats.position()))));
        let pushes: Vec<_> = floats
            .colliders()
            .iter()
            .filter_map(|solid| world.colliders.get(*solid))
            .flat_map(|solid| {
                flows
                    .iter()
                    .filter(|flow| flow.may_push(solid))
                    .flat_map(|flow| flow.pushes_a_body(flows, solid, floats, keel.as_ref(), rides))
            })
            .collect();

        if pushes.is_empty() {
            return;
        }

        self.physics.afloat.insert(body);

        if let Some(body) = world.bodies.get_mut(body) {
            for push in pushes {
                body.apply_impulse_at_point(vector(push.impulse), vector(push.at), true);
            }
        }
    }

    fn goes_a_step(&mut self, kept_apart: &KeptApart, lying: &[RigidBodyHandle], seconds: f64) {
        let afloat = mem::take(&mut self.physics.afloat);

        if self.physics.plane.is_some_and(Plane::is_seen_from_above) {
            let gripped = lying.iter().filter(|body| !afloat.contains(*body)).copied();

            self.physics.grips_what_lies_on_it(gripped, seconds);
        }

        self.physics.goes_a_step(kept_apart, &());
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

struct Driven<'a> {
    entity: Entity,
    body: RigidBodyHandle,
    hands: &'a [Hands],
    vehicle: Option<&'a Vehicle>,
    boat: Option<&'a Boat>,
    driving: Driving,
    craft: Craft,
    hubs: Vec<Hub>,
    fittings: Vec<Fitting>,
}

impl<'a> Driven<'a> {
    fn of(world: &'a World, again: &'a Again, body: RigidBodyHandle) -> Self {
        let Again {
            entity,
            from,
            hands,
        } = again;
        let vehicle = world.get::<Vehicle>(*entity);

        let boat = world.get::<Boat>(*entity).filter(|_| vehicle.is_none());
        let mut hubs = vehicle.map_or_else(Vec::new, |_| hubs_in(world, *entity));

        for (hub, spinning) in hubs.iter_mut().zip(&from.wheels) {
            hub.rolling.spins = spinning.spins;
            hub.rolling.sunk = spinning.sunk;
        }

        Self {
            entity: *entity,
            body,
            hands,
            vehicle,
            boat,
            driving: from.driving,
            craft: craft_of(world, *entity),
            hubs,
            fittings: boat.map_or_else(Vec::new, |_| {
                fittings_of(
                    *entity,
                    &craft_of(world, *entity),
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
            }),
        }
    }

    fn goes_a_step(
        &mut self,
        aside: &mut Aside<'_>,
        (step, steps_ago): (usize, u64),
        flows: &[Flow<'_>],
        seconds: f64,
    ) {
        if let Some(hands) = self.hands.get(step) {
            self.driving.is_handled(hands, self.vehicle);
        }

        if let Some(vehicle) = self.vehicle {
            rolls_on(
                &mut aside.physics,
                self.body,
                vehicle,
                &mut self.driving,
                &self.craft,
                &mut self.hubs,
                seconds,
            );

            return;
        }

        let rides = aside.rides(self.body, steps_ago);

        aside.floats(self.body, (self.boat, &self.craft), flows, &rides);

        if let Some(boat) = self.boat
            && let Some(chassis) = sails_on(
                &aside.physics,
                self.body,
                (flows, rides),
                (boat, &self.craft),
                &mut self.driving,
                &mut self.fittings,
                seconds,
            )
        {
            is_pushed_along(&mut aside.physics, self.body, &chassis, true);
        }
    }
}

pub(crate) fn standing_as(world: &World, entity: Entity, told: &EntityHashMap<Place>) -> Standing {
    truly_standing(
        entity,
        |entity| {
            told.get(&entity)
                .cloned()
                .or_else(|| world.get::<Place>(entity).cloned())
        },
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
}

fn standing_above_as(world: &World, entity: Entity, told: &EntityHashMap<Place>) -> Standing {
    world
        .get::<ChildOf>(entity)
        .map_or_else(Standing::default, |above| {
            standing_as(world, above.parent(), told)
        })
}

fn bodies_above(world: &World, train: &[Again], entity: Entity) -> usize {
    std::iter::successors(world.get::<ChildOf>(entity), |above| {
        world.get::<ChildOf>(above.parent())
    })
    .filter(|above| train.iter().any(|one| one.entity == above.parent()))
    .count()
}

pub fn drives_again(world: &World, train: &[Again], beside: &[Beside]) -> Vec<Vec<Underway>> {
    let seconds = world.resource::<Clock>().passed.as_secs_f64();
    let physics = world.resource::<Physics>();
    let steps = train.iter().map(|one| one.hands.len()).max().unwrap_or(0);

    let bodies: Option<Vec<&RigidBody>> = train
        .iter()
        .map(|one| {
            let embodied = world.get::<Embodied>(one.entity)?;

            physics.world.bodies.get(embodied.body)
        })
        .collect();
    let Some(bodies) = bodies.filter(|_| seconds > 0.0) else {
        return Vec::new();
    };

    let mut aside = Aside {
        world,
        physics: physics.of_the_same_kind(),
    };
    let kept_apart = KeptApart::over_steps_of(seconds, physics.plane);

    let told: EntityHashMap<Place> = train
        .iter()
        .map(|one| (one.entity, one.from.place.clone()))
        .chain(beside.iter().map(|one| (one.entity, one.place.clone())))
        .collect();

    let lasts = seconds * steps as f64;
    let speed = train
        .iter()
        .zip(&bodies)
        .map(|(one, body)| {
            f64::from(one.from.moving.velocity.length()).max(wide(body.linvel()).length())
        })
        .fold(0.0, f64::max)
        .min(METRES_A_SECOND_IT_MAY_GAIN_IN_ONE * 10.0);

    let stand: Vec<Standing> = train
        .iter()
        .map(|one| standing_as(world, one.entity, &told))
        .collect();
    let Some(middle) = stand.first().map(|head| physics.felt_at(head.at)) else {
        return Vec::new();
    };

    let reach = stand
        .iter()
        .zip(&bodies)
        .map(|(stands, body)| physics.felt_at(stands.at).distance(middle) + reach_of(physics, body))
        .fold(0.0, f64::max)
        + METRES_BEYOND_WHERE_IT_MAY_GET
        + (speed + METRES_A_SECOND_IT_MAY_GAIN_IN_ONE * lasts) * lasts;

    let reaches = Aabb::from_half_extents(vector(middle), vector(DVec3::splat(reach)));
    let entities: Vec<Entity> = train.iter().map(|one| one.entity).collect();

    aside.physics.surfaces = physics.surfaces.clone();
    aside.holds_what_stands_within(physics, reaches, &entities);
    aside.physics.world.detect_collisions(&kept_apart, &());

    let joined: Option<Vec<RigidBodyHandle>> = train
        .iter()
        .zip(&stand)
        .map(|(one, stands)| aside.is_joined_by(physics, (one.entity, *stands, &one.from.moving)))
        .collect();
    let Some(joined) = joined else {
        return Vec::new();
    };
    let tied: Vec<(RigidBodyHandle, RigidBodyHandle)> = train
        .iter()
        .zip(&joined)
        .filter_map(|(one, here)| Some((world.get::<Embodied>(one.entity)?.body, *here)))
        .collect();

    aside.are_tied_as_there(physics, &tied);

    let mut lying: Vec<RigidBodyHandle> = train
        .iter()
        .zip(&joined)
        .filter(|(one, _)| world.get::<Vehicle>(one.entity).is_none())
        .map(|(_, body)| *body)
        .collect();

    for one in beside.iter().filter(|one| !entities.contains(&one.entity)) {
        let stands = standing_as(world, one.entity, &told);
        let is_afloat = world
            .get::<Embodied>(one.entity)
            .is_some_and(|embodied| physics.afloat.contains(&embodied.body));

        if physics.felt_at(stands.at).distance(middle) < reach
            && let Some(body) = aside.is_joined_by(physics, (one.entity, stands, &one.moving))
            && !is_afloat
            && world.get::<Vehicle>(one.entity).is_none()
        {
            lying.push(body);
        }
    }

    let mut driven: Vec<Driven<'_>> = train
        .iter()
        .zip(joined)
        .map(|(one, body)| Driven::of(world, one, body))
        .collect();

    let may_float = driven.iter().any(|one| one.vehicle.is_none());
    let fluids = if may_float {
        fluids_within(world, physics, reaches)
    } else {
        Vec::new()
    };
    let seas = seas_of_the_last(world, steps, seconds);
    let mut from_the_top: Vec<usize> = (0..driven.len()).collect();

    from_the_top.sort_by_key(|one| bodies_above(world, train, driven[*one].entity));

    let mut now: Vec<Underway> = train.iter().map(|one| one.from.clone()).collect();
    let mut stand_now = told;
    let mut gone = Vec::with_capacity(steps);

    for (step, sea) in seas.iter().enumerate() {
        let flows: Vec<Flow<'_>> = if may_float {
            flows_within(world, physics, (&fluids, sea), (reaches, seconds))
        } else {
            Vec::new()
        };

        for one in &mut driven {
            one.goes_a_step(&mut aside, (step, (steps - step) as u64), &flows, seconds);
        }

        aside.goes_a_step(&kept_apart, &lying, seconds);

        for index in &from_the_top {
            let one = &driven[*index];
            let Some(body) = aside.physics.world.bodies.get(one.body) else {
                return gone;
            };
            let parent = standing_above_as(world, one.entity, &stand_now);

            let place = place_after_a_step(physics.plane, &parent, &now[*index].place, body);

            stand_now.insert(one.entity, place.clone());
            now[*index] = Underway {
                place,
                moving: Moving {
                    velocity: near(body.linvel()),
                    spin: near(body.angvel()),
                }
                .felt_in(physics.plane),
                driving: one.driving,
                wheels: one
                    .hubs
                    .iter()
                    .map(|hub| Spinning {
                        spins: hub.rolling.spins,
                        sunk: hub.rolling.sunk,
                    })
                    .collect(),
            };
        }

        gone.push(now.clone());
    }

    gone
}

fn fluids_within<'a>(world: &'a World, physics: &'a Physics, reaches: Aabb) -> Vec<Filled<'a>> {
    let mut around = reaches;

    around.mins.y -= FARTHEST_A_WAVE_REACHES_OVER_ITS_WATER;

    let mut pools = EntityHashSet::default();

    physics
        .world
        .query_pipeline_with_filter(QueryFilter::default())
        .intersect_aabb_conservative(around)
        .filter_map(|(handle, _)| {
            let solid = physics.world.colliders.get(handle)?;
            let entity = owner(solid.user_data).filter(|_| solid.is_sensor())?;

            let within = if is_of_tiles(solid.user_data) {
                pools
                    .insert(entity)
                    .then(|| physics.pool_of(entity))
                    .flatten()
                    .map(Within::Tiles)?
            } else {
                Within::Solid {
                    solid,
                    handle,
                    stands: *solid.position(),
                }
            };

            Some(Filled {
                entity,
                fluid: world.get::<Fluid>(entity)?,
                within,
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

fn basins_within<'a>(
    world: &'a World,
    physics: &Physics,
    (reaches, sea): (Aabb, &'a SeaNow),
    seconds: f64,
) -> impl Iterator<Item = Flow<'a>> {
    world
        .resource::<Basins>()
        .flows(wide(physics.world.gravity), seconds, sea)
        .filter(move |flow| flow.has_a_say_within(&reaches))
}

fn flows_within<'a>(
    world: &'a World,
    physics: &Physics,
    (fluids, sea): (&[Filled<'a>], &'a SeaNow),
    (reaches, seconds): (Aabb, f64),
) -> Vec<Flow<'a>> {
    fluids
        .iter()
        .map(|filled| filled.flows(world, sea, seconds))
        .chain(rivers_within(world, physics, reaches, seconds))
        .chain(basins_within(world, physics, (reaches, sea), seconds))
        .collect()
}

pub(crate) fn waters_at<'a>(
    world: &'a World,
    physics: &'a Physics,
    sea: &'a SeaNow,
    at: DVec3,
) -> Vec<Flow<'a>> {
    let reaches = Aabb::new(vector(at), vector(at));
    let fluids = fluids_within(world, physics, reaches);

    flows_within(world, physics, (&fluids, sea), (reaches, 0.0))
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
    let craft = craft_of(world, entity);

    let [was, at] = [before, &is].map(|standing| craft.standing(standing));
    let borne_from_above = physics
        .plane
        .is_some_and(Plane::is_seen_from_above)
        .then_some(0.0);
    let steered = -driving.steered() * f64::from(vehicle.steers).to_radians();

    let car = Car {
        physics,
        vehicle,
        body,
        at,
        borne_from_above,
        seconds,
    };

    Some(
        hubs_in(world, entity)
            .into_iter()
            .map(|hub| {
                let steered = if hub.wheel.steers { steered } else { 0.0 };
                let felt = car.feels(&hub, steered);
                let [from, to] = [was, at].map(|stands| wide((stands * hub.in_body).translation));
                let ahead = felt.up.cross(felt.axle).normalize_or_zero();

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
                        stands_on: felt.touch.and_then(|touch| touch.on),
                        met_at: felt.touch.map_or(DVec3::ZERO, |touch| touch.at),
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
    let craft = craft_of(world, entity);
    let body = physics
        .world
        .bodies
        .get(world.get::<Embodied>(entity)?.body)?;

    let middle = craft
        .seen_from_its_body(wide(body.mass_properties().local_mprops.local_com))
        .z;
    let steered = driving.steered() * f64::from(boat.steers).to_radians();
    let turns = f64::from(driving.gear.signum()) * f64::from(driving.rpm) / 60.0 * TAU * seconds;

    let fittings = fittings_of(
        entity,
        &craft,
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
    let ahead = turn_of(craft_of(world, entity).standing(&is)) * DVec3::NEG_Z;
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
