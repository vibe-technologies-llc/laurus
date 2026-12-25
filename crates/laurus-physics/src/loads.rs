use std::collections::{BTreeMap, HashSet, VecDeque, btree_map};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::{QueryState, With},
    world::World,
};
use glam::DVec3;
use laurus_scene::{Clock, Standing};
use rapier3d_f64::{
    math::MAX_MANIFOLD_POINTS,
    prelude::{ColliderHandle, ContactPair, RigidBody, RigidBodyHandle, RigidBodyType},
};

use crate::{
    parts::{Solid, SolidByItself, Walker},
    physics::{Embodied, InSolids, Physics, are_legs, owner, wide},
    vehicles::{Rolling, Wheel},
    walking::Walking,
};

pub const SECONDS_A_LOAD_IS_AVERAGED_OVER: f64 = 0.25;

const SECONDS_A_SUM_OF_STEPS_MAY_FALL_SHORT_BY: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    seconds: f64,
    kilograms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Averaged(VecDeque<Sample>);

#[derive(Clone, Debug, Default, PartialEq)]
struct Share {
    averaged: Averaged,
    at: Option<DVec3>,
}

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Weighing {
    by: BTreeMap<Entity, Share>,
    has_measured: bool,
    gives_way_over: Option<f64>,
    seconds_over: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub at: DVec3,
    pub impulse: DVec3,
}

#[derive(Debug, Default)]
struct Press {
    newton_seconds: f64,
    kilograms: f64,
    moment: DVec3,
    weighed_at: f64,
    is_awake: bool,
    is_solved: bool,
    sleepers: Vec<RigidBodyHandle>,
}

#[derive(Clone, Copy)]
struct Legs {
    walker: Entity,
    kilograms: f64,
    ground: ColliderHandle,
    feet: DVec3,
}

#[derive(Clone, Copy)]
struct Tyre {
    wheel: Entity,
    on: Entity,
    newtons: f64,
    at: DVec3,
}

#[derive(Default)]
struct Standers {
    legs: Vec<Legs>,
    tyres: Vec<Tyre>,
}

impl Averaged {
    fn steadily(kilograms: f64) -> Self {
        Self(VecDeque::from([Sample {
            seconds: SECONDS_A_LOAD_IS_AVERAGED_OVER,
            kilograms,
        }]))
    }

    fn takes(&mut self, seconds: f64, kilograms: f64) {
        self.0.push_back(Sample { seconds, kilograms });

        let held: f64 = self.0.iter().map(|sample| sample.seconds).sum();
        let mut too_long = held - SECONDS_A_LOAD_IS_AVERAGED_OVER;

        while too_long > 0.0
            && let Some(oldest) = self.0.front_mut()
        {
            if oldest.seconds > too_long + SECONDS_A_SUM_OF_STEPS_MAY_FALL_SHORT_BY {
                oldest.seconds -= too_long;

                break;
            }

            too_long -= oldest.seconds;
            self.0.pop_front();
        }
    }

    fn kilograms(&self) -> f64 {
        self.0
            .iter()
            .map(|sample| sample.kilograms * sample.seconds)
            .sum::<f64>()
            / SECONDS_A_LOAD_IS_AVERAGED_OVER
    }
}

impl Press {
    fn weighs(&mut self, kilograms: f64, at: Option<DVec3>) {
        self.kilograms += kilograms;

        if let Some(at) = at {
            self.moment += at * kilograms;
            self.weighed_at += kilograms;
        }
    }

    fn at(&self) -> Option<DVec3> {
        (self.weighed_at > 0.0).then(|| self.moment / self.weighed_at)
    }

    fn is_unsolved(&self) -> bool {
        !self.is_awake && !self.is_solved
    }
}

impl Weighing {
    pub fn resumed(kept: impl IntoIterator<Item = (Entity, f64)>) -> Self {
        Self {
            by: kept
                .into_iter()
                .map(|(source, kilograms)| {
                    let share = Share {
                        averaged: Averaged::steadily(kilograms),
                        at: None,
                    };

                    (source, share)
                })
                .collect(),
            has_measured: true,
            ..Self::default()
        }
    }

    pub fn kept(&self) -> impl Iterator<Item = (Entity, f64)> {
        self.by
            .iter()
            .map(|(source, share)| (*source, share.averaged.kilograms()))
    }

    pub fn kilograms(&self) -> f64 {
        self.by
            .values()
            .map(|share| share.averaged.kilograms())
            .sum()
    }

    fn middle(&self) -> Option<DVec3> {
        let (moment, kilograms) = self
            .by
            .values()
            .filter_map(|share| Some((share.at?, share.averaged.kilograms())))
            .fold((DVec3::ZERO, 0.0), |(moment, whole), (at, kilograms)| {
                (moment + at * kilograms, whole + kilograms)
            });

        (kilograms > 0.0).then(|| moment / kilograms)
    }

    fn takes(
        &mut self,
        presses: &BTreeMap<Entity, Press>,
        seconds: f64,
        still_presses: impl Fn(Entity) -> bool,
    ) {
        self.by
            .retain(|source, _| presses.contains_key(source) || still_presses(*source));

        for (source, press) in presses {
            let share = match self.by.entry(*source) {
                btree_map::Entry::Occupied(held) => {
                    let share = held.into_mut();

                    if press.is_awake {
                        share.averaged.takes(seconds, press.kilograms);
                    }

                    share
                }

                btree_map::Entry::Vacant(_) if press.is_unsolved() => continue,

                btree_map::Entry::Vacant(free) => {
                    let mut averaged = Averaged::default();

                    if self.has_measured && press.is_awake {
                        averaged.takes(seconds, press.kilograms);
                    } else {
                        averaged = Averaged::steadily(press.kilograms);
                    }

                    free.insert(Share { averaged, at: None })
                }
            };

            share.at = press.at().or(share.at);
        }

        self.has_measured |= !presses.values().any(Press::is_unsolved);

        if self
            .gives_way_over
            .is_some_and(|limit| self.kilograms() > limit)
        {
            self.seconds_over += seconds;
        } else {
            self.seconds_over = 0.0;
        }
    }
}

impl Standers {
    fn of(world: &mut World) -> Self {
        let mut walkers = world.query::<(Entity, &Walker, &Walking, &Embodied)>();
        let mut wheels = world.query_filtered::<(Entity, &Rolling), With<Wheel>>();

        let physics = world.get_resource::<Physics>();
        let legs = walkers
            .iter(world)
            .filter_map(|(walker, legs, walking, embodied)| {
                let body = physics?
                    .world
                    .bodies
                    .get(embodied.body)
                    .filter(|body| body.is_enabled())?;
                let half_its_height = legs.height(legs.is_low) / 2.0;

                Some(Legs {
                    walker,
                    kilograms: f64::from(legs.kilograms),
                    ground: walking.stands_on()?,
                    feet: wide(body.translation()) - DVec3::Y * half_its_height,
                })
            })
            .collect();
        let tyres = wheels
            .iter(world)
            .filter(|(_, rolling)| rolling.touches)
            .filter_map(|(wheel, rolling)| {
                Some(Tyre {
                    wheel,
                    on: rolling.stands_on?,
                    newtons: rolling.load,
                    at: rolling.met_at,
                })
            })
            .collect();

        Self { legs, tyres }
    }
}

pub(crate) fn solids_pressed_on(world: &World, entity: Entity) -> Option<Vec<ColliderHandle>> {
    let physics = world.get_resource::<Physics>()?;
    let body = world
        .get::<Embodied>(entity)
        .and_then(|embodied| physics.world.bodies.get(embodied.body))
        .filter(|body| body.is_enabled());

    Some(match body {
        Some(body) => body.colliders().to_vec(),
        None => physics.solids_of(entity, world.get::<InSolids>(entity)?),
    })
}

fn has_a_solid(world: &World, entity: Entity) -> bool {
    let is_said =
        || world.get::<Solid>(entity).is_some() || world.get::<SolidByItself>(entity).is_some();
    let is_borne = || solids_pressed_on(world, entity).is_some_and(|solids| !solids.is_empty());

    world.get::<Walker>(entity).is_none() && (is_said() || is_borne())
}

impl Physics {
    fn body_of_solid(&self, solid: ColliderHandle) -> Option<(RigidBodyHandle, &RigidBody)> {
        let body = self.world.colliders.get(solid)?.parent()?;

        Some((body, self.world.bodies.get(body)?))
    }

    fn goes_on_moving(&self, solid: ColliderHandle) -> bool {
        self.body_of_solid(solid)
            .is_some_and(|(_, body)| match body.body_type() {
                RigidBodyType::Fixed => false,
                RigidBodyType::Dynamic => !body.is_sleeping(),
                _ => body.linvel().length_squared() > 0.0 || body.angvel().length_squared() > 0.0,
            })
    }

    fn impulse_on_the_first(&self, pair: &ContactPair) -> (DVec3, Option<DVec3>) {
        let turns_a_step = self.world.integration_parameters.num_solver_iterations as f64;
        let mut rubbed = DVec3::ZERO;
        let mut moment = DVec3::ZERO;
        let mut pressed = 0.0;

        for manifold in pair.solver_manifolds() {
            for group in manifold.data.solver_contacts.chunks(MAX_MANIFOLD_POINTS) {
                let first = group
                    .first()
                    .map(|contact| contact.contact_indices()[0] as usize)
                    .and_then(|point| manifold.points.get(point));

                if let Some(point) = first {
                    rubbed += wide(point.data.warmstart_tangent_world) * turns_a_step;
                }
            }

            for contact in &manifold.data.solver_contacts {
                let Some(point) = manifold.points.get(contact.contact_indices()[0] as usize) else {
                    continue;
                };
                let (one, other) = manifold
                    .data
                    .solver_contact_world_points(contact, &self.world.bodies);

                moment += wide((one + other) / 2.0) * point.data.impulse;
                pressed += point.data.impulse;
            }
        }

        let at = (pressed > 0.0).then(|| moment / pressed);

        (rubbed - wide(pair.total_impulse()), at)
    }

    fn contacts_of(&self, solid: ColliderHandle) -> impl Iterator<Item = (&ContactPair, bool)> {
        self.world
            .narrow_phase
            .contact_pairs_with(solid)
            .filter(|pair| pair.has_any_active_contact())
            .map(move |pair| (pair, pair.collider1 == solid))
    }

    fn share_that_reaches(
        &self,
        body: RigidBodyHandle,
        down: DVec3,
        solids: &[ColliderHandle],
        passed: &mut HashSet<RigidBodyHandle>,
    ) -> f64 {
        if !passed.insert(body) {
            return 0.0;
        }

        let Some(body) = self.world.bodies.get(body) else {
            return 0.0;
        };
        let mut whole = 0.0;
        let mut reaches = 0.0;

        for solid in body.colliders() {
            for (pair, is_first) in self.contacts_of(*solid) {
                let other = if is_first {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let (on_first, _) = self.impulse_on_the_first(pair);
                let on_it = if is_first { on_first } else { -on_first };
                let holds = -on_it.dot(down);

                if holds <= 0.0 {
                    continue;
                }

                whole += holds;

                if solids.contains(&other) {
                    reaches += holds;
                } else if let Some((beneath, borne)) = self.body_of_solid(other)
                    && borne.is_dynamic()
                {
                    reaches += holds * self.share_that_reaches(beneath, down, solids, passed);
                }
            }
        }

        if whole > 0.0 { reaches / whole } else { 0.0 }
    }

    fn presses(&self, solids: &[ColliderHandle], standers: &Standers) -> BTreeMap<Entity, Press> {
        let gravity = wide(self.world.gravity);
        let seconds = self.world.integration_parameters.dt;
        let mut presses: BTreeMap<Entity, Press> = BTreeMap::new();

        let Some(down) = gravity.try_normalize().filter(|_| seconds > 0.0) else {
            return presses;
        };
        let weight_of_a_kilogram = gravity.length() * seconds;

        for solid in solids {
            for (pair, is_first) in self.contacts_of(*solid) {
                let other = if is_first {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let Some(source) = self
                    .world
                    .colliders
                    .get(other)
                    .filter(|_| !solids.contains(&other))
                    .filter(|other| !are_legs(other.user_data))
                    .and_then(|other| owner(other.user_data))
                else {
                    continue;
                };

                let (on_first, at) = self.impulse_on_the_first(pair);
                let on_it = if is_first { on_first } else { -on_first };
                let press = presses.entry(source).or_default();
                let is_awake = [pair.collider1, pair.collider2]
                    .into_iter()
                    .any(|solid| self.goes_on_moving(solid));

                press.newton_seconds += on_it.dot(down);
                press.is_awake |= is_awake;
                press.is_solved |= on_it != DVec3::ZERO;
                press.sleepers.extend(
                    [pair.collider1, pair.collider2]
                        .into_iter()
                        .filter_map(|solid| self.body_of_solid(solid))
                        .filter(|(_, body)| body.is_dynamic() && body.is_sleeping())
                        .map(|(body, _)| body),
                );

                if let Some(at) = at {
                    press.moment += at * on_it.dot(down).max(0.0);
                    press.weighed_at += on_it.dot(down).max(0.0);
                }
            }
        }

        for press in presses.values_mut() {
            press.kilograms = press.newton_seconds.max(0.0) / weight_of_a_kilogram;
        }

        for legs in &standers.legs {
            let share = if solids.contains(&legs.ground) {
                1.0
            } else {
                self.body_of_solid(legs.ground)
                    .filter(|(_, body)| body.is_dynamic())
                    .map_or(0.0, |(body, _)| {
                        self.share_that_reaches(body, down, solids, &mut HashSet::new())
                    })
            };

            if share > 0.0 {
                let press = presses.entry(legs.walker).or_default();

                press.weighs(legs.kilograms * share, Some(legs.feet));
                press.is_awake = true;
            }
        }

        let owners: Vec<Entity> = solids
            .iter()
            .filter_map(|solid| self.owner_of(*solid))
            .collect();

        for tyre in standers
            .tyres
            .iter()
            .filter(|tyre| owners.contains(&tyre.on))
        {
            let press = presses.entry(tyre.wheel).or_default();

            press.weighs(tyre.newtons / gravity.length(), Some(tyre.at));
            press.is_awake = true;
        }

        presses
    }
}

fn car_of(world: &World, wheel: Entity) -> Option<&Embodied> {
    let mut entity = wheel;

    loop {
        entity = world.get::<ChildOf>(entity)?.parent();

        if let Some(embodied) = world.get::<Embodied>(entity) {
            return Some(embodied);
        }
    }
}

fn still_presses(world: &World, source: Entity) -> bool {
    let waits_for_its_form = world
        .get::<InSolids>(source)
        .is_some_and(|held| held.waits_for_its_form);
    let is_a_wheel_of_a_sleeper = world.get::<Wheel>(source).is_some()
        && car_of(world, source).is_some_and(|car| {
            world
                .get_resource::<Physics>()
                .is_some_and(|physics| physics.is_asleep(car))
        });

    waits_for_its_form || is_a_wheel_of_a_sleeper
}

fn presses_on(
    world: &World,
    standers: &Standers,
    entity: Entity,
) -> Option<BTreeMap<Entity, Press>> {
    let solids = solids_pressed_on(world, entity)?;

    Some(world.get_resource::<Physics>()?.presses(&solids, standers))
}

fn is_weighed_anew(world: &mut World, entity: Entity) {
    let standers = Standers::of(world);
    let mut weighing = Weighing::default();

    let Some(presses) = presses_on(world, &standers, entity) else {
        return;
    };

    weighing.takes(&presses, 0.0, |_| false);

    let sleepers: Vec<RigidBodyHandle> = presses
        .values()
        .filter(|press| press.is_unsolved())
        .flat_map(|press| press.sleepers.iter().copied())
        .collect();

    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        for body in sleepers {
            physics.world.wake_up(body, true);
        }
    }

    world.entity_mut(entity).insert(weighing);
}

pub fn carries(world: &mut World, entity: Entity) -> Option<f64> {
    if !has_a_solid(world, entity) {
        return None;
    }

    if world.get::<Weighing>(entity).is_none() {
        is_weighed_anew(world, entity);
    }

    Some(
        world
            .get::<Weighing>(entity)
            .map_or(0.0, Weighing::kilograms),
    )
}

pub fn gives_way_under(world: &mut World, entity: Entity, kilograms: f64) -> Option<Load> {
    if world.get::<Weighing>(entity).is_none() {
        is_weighed_anew(world, entity);
    }

    let stands = world.get::<Standing>(entity).map(|standing| standing.at);
    let physics = world.get_resource::<Physics>()?;
    let gravity = wide(physics.world.gravity);
    let seconds = physics.world.integration_parameters.dt;

    let mut weighing = world.get_mut::<Weighing>(entity)?;

    if weighing.gives_way_over != Some(kilograms) {
        weighing.gives_way_over = Some(kilograms);
        weighing.seconds_over = 0.0;
    }

    let is_given_way = weighing.seconds_over
        > SECONDS_A_LOAD_IS_AVERAGED_OVER + SECONDS_A_SUM_OF_STEPS_MAY_FALL_SHORT_BY;

    is_given_way
        .then(|| {
            Some(Load {
                at: weighing.middle().or(stands)?,
                impulse: gravity * weighing.kilograms() * seconds,
            })
        })
        .flatten()
}

pub fn loads_are_weighed(world: &mut World, weighed: &mut QueryState<Entity, With<Weighing>>) {
    let weighed: Vec<Entity> = weighed.iter(world).collect();
    let is_stepped = world
        .get_resource::<Clock>()
        .is_some_and(|clock| !clock.passed.is_zero());

    if weighed.is_empty() || !is_stepped {
        return;
    }

    let standers = Standers::of(world);

    for entity in weighed {
        let Some(presses) = presses_on(world, &standers, entity) else {
            continue;
        };
        let Some(mut weighing) = world.entity_mut(entity).take::<Weighing>() else {
            continue;
        };
        let seconds = world
            .get_resource::<Physics>()
            .map_or(0.0, |physics| physics.world.integration_parameters.dt);

        weighing.takes(&presses, seconds, |source| still_presses(world, source));
        world.entity_mut(entity).insert(weighing);
    }
}
