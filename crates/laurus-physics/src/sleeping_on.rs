use std::{
    collections::{HashMap, HashSet},
    mem,
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::{Or, With},
    system::{Commands, Query, Res, ResMut},
};
use laurus_scene::Clock;
use rapier3d_f64::prelude::{
    ColliderHandle, CollisionEvent, ContactPair, RigidBody, RigidBodyHandle, Vector,
};

use crate::{
    apart::KeptApart,
    breaking::Shard,
    physics::{Embodied, Heard, Moving, Physics},
};

const HOWEVER_FAST: f64 = f64::INFINITY;
const AT_ONCE: f64 = 0.0;

#[derive(Clone, Copy, Debug, Default, Component)]
pub struct SleepsOn;

#[derive(Clone, Copy, Debug, Default, Component)]
pub struct LiesTillAllHaveCome;

type WhatSlept = Or<(With<SleepsOn>, With<LiesTillAllHaveCome>)>;

#[derive(Clone, Copy, Debug)]
struct Come {
    any: bool,
    all: bool,
}

#[derive(Clone, Copy, Debug)]
struct Drowsy {
    body: RigidBodyHandle,
    rests_below: f64,
    sleeps_after: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Waking {
    touched: Vec<CollisionEvent>,
    drowsy: Vec<Drowsy>,
}

struct Met<'a> {
    pair: &'a ContactPair,
    other: ColliderHandle,
    faces: f64,
}

impl Come {
    fn among(physics: &Physics, slept: &Query<'_, '_, &Embodied, With<SleepsOn>>) -> Self {
        slept.iter().fold(
            Self {
                any: false,
                all: true,
            },
            |come, embodied| {
                let is_whole = physics.is_whole(embodied.body);

                Self {
                    any: come.any || is_whole,
                    all: come.all && is_whole,
                }
            },
        )
    }

    const fn is_to_be_felt(self, do_any_lie: bool) -> bool {
        self.any || (self.all && do_any_lie)
    }
}

impl<'a> Met<'a> {
    fn by(solid: ColliderHandle, pair: &'a ContactPair) -> Self {
        let (other, faces) = if pair.collider1 == solid {
            (pair.collider2, -1.0)
        } else {
            (pair.collider1, 1.0)
        };

        Self { pair, other, faces }
    }

    fn is_held_against(&self, falls: Vector) -> bool {
        self.pair
            .solver_manifolds()
            .iter()
            .filter(|met| met.data.num_active_contacts() > 0)
            .any(|met| falls.dot(met.data.normal) * self.faces < 0.0)
    }
}

fn stands_still(body: &RigidBody) -> bool {
    body.is_kinematic() && body.position() == body.next_position()
}

impl Physics {
    pub fn is_asleep(&self, embodied: &Embodied) -> bool {
        self.world
            .bodies
            .get(embodied.body)
            .is_some_and(|body| body.is_dynamic() && body.is_sleeping())
    }

    fn is_whole(&self, body: RigidBodyHandle) -> bool {
        self.world
            .bodies
            .get(body)
            .is_some_and(RigidBody::is_enabled)
    }

    fn finds_what_touches_what(&mut self, kept_apart: &KeptApart) {
        let (heard, events) = Heard::listening();
        let seconds = mem::take(&mut self.world.integration_parameters.dt);

        self.world.step_with_events(kept_apart, &heard);
        self.world.integration_parameters.dt = seconds;
        self.waking.touched.extend(events.try_iter());
    }

    pub(crate) fn takes_what_it_found_to_touch(&mut self) -> Vec<CollisionEvent> {
        mem::take(&mut self.waking.touched)
    }

    fn bears_by_itself(&self, handle: RigidBodyHandle) -> bool {
        let world = &self.world;
        let Some(body) = world.bodies.get(handle) else {
            return false;
        };

        let is_jointed = || {
            world
                .impulse_joints
                .attached_joints(handle)
                .next()
                .is_some()
        };

        !body.is_dynamic()
            || self.falls_toward(body) == Vector::ZERO
            || self.afloat.contains(&handle)
            || is_jointed()
    }

    fn falls_toward(&self, body: &RigidBody) -> Vector {
        self.world.gravity * body.gravity_scale()
    }

    fn what_may_bear(&self, handle: RigidBodyHandle) -> Vec<Option<RigidBodyHandle>> {
        let world = &self.world;
        let Some(body) = world.bodies.get(handle) else {
            return Vec::new();
        };
        let falls = self.falls_toward(body);

        body.colliders()
            .iter()
            .flat_map(|solid| {
                world
                    .contact_pairs_with(*solid)
                    .map(move |pair| Met::by(*solid, pair))
            })
            .filter(|met| met.is_held_against(falls))
            .filter_map(|met| Some(world.colliders.get(met.other)?.parent()))
            .collect()
    }

    fn borne_among(&self, slept: Vec<RigidBodyHandle>) -> Vec<RigidBodyHandle> {
        let mut borne: HashSet<RigidBodyHandle> = HashSet::new();
        let mut bears: HashMap<RigidBodyHandle, Vec<RigidBodyHandle>> = HashMap::new();

        for body in &slept {
            for beneath in self.what_may_bear(*body) {
                match beneath {
                    Some(beneath) if !self.bears_by_itself(beneath) => {
                        bears.entry(beneath).or_default().push(*body);
                    }

                    _ => {
                        borne.insert(*body);
                    }
                }
            }

            if self.bears_by_itself(*body) {
                borne.insert(*body);
            }
        }

        let mut spreads: Vec<RigidBodyHandle> = borne.iter().copied().collect();

        while let Some(beneath) = spreads.pop() {
            for body in bears.remove(&beneath).into_iter().flatten() {
                if borne.insert(body) {
                    spreads.push(body);
                }
            }
        }

        slept
            .into_iter()
            .filter(|body| borne.contains(body))
            .collect()
    }

    fn may_sleep_at_once(&mut self, handle: RigidBodyHandle) {
        let Some(body) = self.world.bodies.get_mut(handle) else {
            return;
        };
        let sleeps = body.activation_mut();

        self.waking.drowsy.push(Drowsy {
            body: handle,
            rests_below: mem::replace(&mut sleeps.normalized_linear_threshold, HOWEVER_FAST),
            sleeps_after: mem::replace(&mut sleeps.time_until_sleep, AT_ONCE),
        });
    }

    pub(crate) fn sleeps_as_lightly_as_ever(&mut self) {
        for drowsy in self.waking.drowsy.drain(..) {
            if let Some(body) = self.world.bodies.get_mut(drowsy.body) {
                let sleeps = body.activation_mut();

                sleeps.normalized_linear_threshold = drowsy.rests_below;
                sleeps.time_until_sleep = drowsy.sleeps_after;
            }
        }
    }
}

pub fn what_slept_finds_what_it_lay_on(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    clock: Res<'_, Clock>,
    slept: Query<'_, '_, &Embodied, With<SleepsOn>>,
    lying: Query<'_, '_, (Entity, &Embodied), With<LiesTillAllHaveCome>>,
    shards: Query<'_, '_, (Entity, &Shard, &ChildOf)>,
) {
    let mut lies = Vec::new();

    for (entity, embodied) in &lying {
        if physics.is_asleep(embodied) {
            lies.push(embodied.body);
        } else {
            commands.entity(entity).remove::<LiesTillAllHaveCome>();
        }
    }

    let has_come = Come::among(&physics, &slept);

    if !has_come.is_to_be_felt(!lies.is_empty()) {
        return;
    }

    for body in lies {
        physics.world.wake_up(body, true);
    }

    let kept_apart = KeptApart::now(&clock, &shards, physics.plane);

    physics.lets_go_of_solids();
    physics.finds_what_touches_what(&kept_apart);
}

pub fn what_slept_sleeps_on(
    mut commands: Commands<'_, '_>,
    mut physics: ResMut<'_, Physics>,
    slept: Query<'_, '_, &Embodied, With<SleepsOn>>,
    lying: Query<'_, '_, (Entity, &Embodied, &Moving), WhatSlept>,
) {
    let has_come = Come::among(&physics, &slept);

    if !has_come.is_to_be_felt(!lying.is_empty()) {
        return;
    }

    let mut lay_still = Vec::new();

    for (entity, embodied, moving) in &lying {
        let handle = embodied.body;

        let Some(body) = physics
            .world
            .bodies
            .get(handle)
            .filter(|body| body.is_enabled())
        else {
            continue;
        };
        let lies = body.is_dynamic() && *moving == Moving::default();
        let mut entity = commands.entity(entity);

        entity.remove::<SleepsOn>();

        if lies {
            lay_still.push(handle);
        }

        if lies && !has_come.all {
            entity.insert(LiesTillAllHaveCome);
        } else {
            entity.remove::<LiesTillAllHaveCome>();
        }
    }

    let sleepers = if has_come.all {
        physics.borne_among(lay_still)
    } else {
        lay_still
    };

    if sleepers.is_empty() {
        return;
    }

    let world = &physics.world;
    let still: Vec<RigidBodyHandle> = world
        .islands
        .active_bodies()
        .filter(|body| world.bodies.get(*body).is_some_and(stands_still))
        .collect();

    for body in sleepers.into_iter().chain(still) {
        physics.may_sleep_at_once(body);
    }
}
