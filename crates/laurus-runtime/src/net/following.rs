use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashSet},
    hierarchy::ChildOf,
    query::{With, Without},
    system::SystemState,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_physics::{Body, Doing, Moving, WalkedApart, Walker, Walking};
use laurus_scene::{
    self as scene, Between, Elsewhere, Garbled, Id, Known, Place, Registry, Scene, Seen, Unpacked,
    Unpacking, Wire, Written,
};

use crate::{
    driving::standing,
    net::{
        driven::{Driven, Seeming},
        limbs::{LiesLimp, Lying},
        moves::{Bearing, MILLISECONDS_BETWEEN_TELLINGS, Moves, Path, Sample},
        righting::{METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE, is_seen_from},
    },
    person::Person,
};

pub const MILLISECONDS_BEHIND: f64 = 2.0 * MILLISECONDS_BETWEEN_TELLINGS as f64;
const DRIFT_PUT_RIGHT_AT_ONCE: f64 = 500.0;
const SHARE_OF_THE_DRIFT_PUT_RIGHT: f64 = 0.05;

#[derive(Debug, thiserror::Error)]
pub enum Unfollowed {
    #[error("it is cut short")]
    Unpacking {
        #[from]
        source: Unpacking,
    },
    #[error("what it tells makes no sense")]
    Garbled {
        #[from]
        source: Garbled,
    },
    #[error("the world could not become as it was told")]
    World {
        #[from]
        source: scene::Error,
    },
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct ToldLoose(Body);

#[derive(Default)]
struct HostsClock {
    shown: Option<f64>,
    heard_last: f64,
}

#[derive(Default)]
pub struct Follower {
    seen: Seen,
    paths: BTreeMap<Id, Path>,
    lying: Lying,
    seeming: Seeming,
    clock: HostsClock,
    began_with: BTreeSet<Id>,
    has_heard_it_all: bool,
    elsewhere: Option<SystemState<Elsewhere<'static, 'static>>>,
}

impl HostsClock {
    fn hears(&mut self, at: f64) {
        if at <= self.heard_last && self.shown.is_some() {
            return;
        }

        let wanted = at - MILLISECONDS_BEHIND;
        let drift = self.shown.map(|shown| wanted - shown);

        self.heard_last = at;
        self.shown = Some(match (self.shown, drift) {
            (Some(shown), Some(drift)) if drift.abs() < DRIFT_PUT_RIGHT_AT_ONCE => {
                shown + drift * SHARE_OF_THE_DRIFT_PUT_RIGHT
            }

            _ => wanted,
        });
    }

    fn passes(&mut self, passed: Duration) -> f64 {
        let shown = self.shown.get_or_insert_default();

        *shown += passed.as_secs_f64() * 1000.0;
        *shown
    }
}

fn is_put(world: &mut World, entity: Entity, place: &Place) {
    if let Some(mut between) = world.get_mut::<Between>(entity)
        && between.before != *place
    {
        between.before = place.clone();
    }

    if let Some(mut stands) = world.get_mut::<Place>(entity)
        && *stands != *place
    {
        *stands = place.clone();
    }
}

fn hangs_from(world: &World, entity: Entity) -> Option<Id> {
    let above = world.get::<ChildOf>(entity)?.parent();

    world.get::<Id>(above).cloned()
}

fn is_told_loose(world: &mut World, entity: Entity, body: Option<Body>) {
    let mut entity = world.entity_mut(entity);

    match body.filter(|body| !body.is_led()) {
        Some(body) => {
            entity.insert(ToldLoose(body));
        }

        None => {
            entity.remove::<ToldLoose>();
        }
    }
}

fn as_held_here(world: &World, entity: Entity, written: &mut Written) {
    if world.get::<Walker>(entity).is_some() {
        written.parent = hangs_from(world, entity);
    }

    if let Some(place) = world.get::<Place>(entity) {
        written.put(place);
    }

    if let (Some(mut told), Some(here)) = (written.part::<Walker>(), world.get::<Walker>(entity)) {
        told.crouches = here.crouches;
        told.is_low = here.is_low;
        written.put(&told);
    }

    if let (Some(mut told), Some(here)) = (written.part::<Person>(), world.get::<Person>(entity)) {
        told.lowered = here.lowered;
        written.put(&told);
    }
}

fn at_rest(does: Doing) -> Doing {
    match does {
        Doing::OnFoot
        | Doing::InTheAir
        | Doing::Sliding
        | Doing::Vaulting
        | Doing::RunningOnAWall => Doing::OnFoot,
        does @ (Doing::Climbing | Doing::Swimming | Doing::Hanging) => does,
    }
}

pub fn stamp_read(bytes: &[u8]) -> Result<(u32, &[u8]), Unpacking> {
    let mut bytes = Unpacked(bytes);

    let at = bytes.small_count()?;
    let Unpacked(rest) = bytes;

    Ok((at, rest))
}

impl Follower {
    pub fn of(world: &mut World) -> Self {
        let mut ids = world.query::<&Id>();

        Self {
            began_with: ids.iter(world).cloned().collect(),
            ..Self::default()
        }
    }

    pub const fn has_heard_it_all(&self) -> bool {
        self.has_heard_it_all
    }

    pub fn entity(&self, world: &World, number: u32) -> Option<Entity> {
        world.resource::<Known>().entity(self.seen.id(number)?)
    }

    pub fn is_told_of(&self, id: &Id) -> bool {
        self.seen.written(id).is_some()
    }

    pub fn hears_changes(
        &mut self,
        world: &mut World,
        bytes: &[u8],
        led: &EntityHashSet,
    ) -> Result<(), Unfollowed> {
        let (at, bytes) = stamp_read(bytes)?;

        self.clock.hears(at.into());

        world.resource_scope(|world, registry: Mut<'_, Registry>| {
            let followed = Wire::of(&registry).unpacked(bytes, &mut self.seen)?;
            let mut told = Scene {
                whole: self.seen.whole().clone(),
                ..Scene::default()
            };

            for id in &followed.changed {
                match self.seen.written(id).cloned() {
                    Some(written) => {
                        let is_placed = followed.placed.contains(id);
                        let written =
                            self.as_it_is_followed(world, id, written, is_placed, at, led);

                        told.entities.insert(id.clone(), written);
                    }

                    None => {
                        self.paths.remove(id);
                    }
                }
            }

            told.followed_by(world, &registry, &followed.changed)?;

            for id in &followed.changed {
                let body = self.seen.written(id).and_then(Written::part::<Body>);

                if let Some(entity) = world.resource::<Known>().entity(id) {
                    is_told_loose(world, entity, body);
                }
            }

            if followed.whole {
                told.whole_followed_by(world, &registry)?;
            }

            Ok(())
        })
    }

    fn as_it_is_followed(
        &mut self,
        world: &World,
        id: &Id,
        mut written: Written,
        is_placed: bool,
        at: u32,
        led: &EntityHashSet,
    ) -> Written {
        let here = world.resource::<Known>().entity(id);
        let is_led_here = here.is_some_and(|entity| led.contains(&entity));

        if let Some(body) = written.part::<Body>()
            && !body.is_led()
            && !is_led_here
        {
            written.put(&body.led());
        }

        let Some(entity) = here else {
            return written;
        };
        let Some(here) = world.get::<Place>(entity) else {
            return written;
        };
        let Some(place) = written.part::<Place>() else {
            return written;
        };

        if is_led_here {
            as_held_here(world, entity, &mut written);

            return written;
        }

        if hangs_from(world, entity) != written.parent {
            self.paths
                .insert(id.clone(), Path::standing(at.into(), place));

            return written;
        }

        if is_placed && self.has_heard_it_all {
            let at = f64::from(at);
            let path = self.paths.entry(id.clone()).or_insert_with(|| {
                Path::standing(at - f64::from(MILLISECONDS_BETWEEN_TELLINGS), here.clone())
            });

            path.goes_on(
                Sample {
                    at,
                    place,
                    walks: None,
                },
                true,
            );
        }

        if !is_placed || self.has_heard_it_all {
            written.put(here);
        }

        written
    }

    pub fn hears_moves(&mut self, world: &World, moves: Moves) {
        let at = f64::from(moves.at);

        self.clock.hears(at);

        for one in moves.all {
            let Some(id) = self.seen.id(one.number) else {
                continue;
            };
            let here = || {
                let entity = world.resource::<Known>().entity(id)?;

                world.get::<Place>(entity).cloned()
            };
            let sample = Sample {
                at,
                place: one.place,
                walks: one.walks,
            };

            if let Some(path) = self.paths.get_mut(id) {
                path.goes_on(sample, false);
            } else if let Some(here) = here() {
                let since = at - f64::from(MILLISECONDS_BETWEEN_TELLINGS);
                let mut path = Path::standing(since, here);

                path.goes_on(sample, false);
                self.paths.insert(id.clone(), path);
            }
        }
    }

    pub fn lets_go(self, world: &mut World) {
        let mut apart = world.query_filtered::<Entity, With<WalkedApart>>();

        let apart: Vec<Entity> = apart.iter(world).collect();

        for walker in apart {
            world.entity_mut(walker).remove::<WalkedApart>();
        }

        for id in self.seen.ids() {
            let body = self.seen.written(id).and_then(Written::part::<Body>);

            if let Some(body) = body.filter(|body| !body.is_led())
                && let Some(entity) = world.resource::<Known>().entity(id)
            {
                world.entity_mut(entity).insert(body).remove::<ToldLoose>();
            }
        }
    }

    pub fn hears_driven(&mut self, at: u32, all: Vec<Driven>) {
        self.clock.hears(at.into());

        for one in all {
            if let Some(id) = self.seen.id(one.number) {
                self.seeming.hears(at.into(), id, one);
            }
        }
    }

    pub fn hears_limbs(&mut self, world: &World, at: u32, limp: Vec<LiesLimp>) {
        let at = f64::from(at);

        self.clock.hears(at);

        let shown = self.clock.shown.unwrap_or(at);

        for one in limp {
            if let Some(id) = self.seen.id(one.number) {
                self.lying.hears(world, at, shown, id, one.limbs);
            }
        }
    }

    pub fn has_been_told_it_all(&mut self, world: &mut World) {
        self.has_heard_it_all = true;

        let strays: Vec<Entity> = self
            .began_with
            .iter()
            .filter(|id| !self.is_told_of(id))
            .filter_map(|id| world.resource::<Known>().entity(id))
            .collect();

        for stray in strays {
            if let Ok(stray) = world.get_entity_mut(stray) {
                stray.despawn();
            }
        }
    }

    pub fn is_shown(&mut self, world: &mut World, passed: Duration, led: &EntityHashSet) {
        let at = self.clock.passes(passed);
        let mut free =
            world.query_filtered::<(Entity, &Id), (With<Walker>, Without<WalkedApart>)>();

        let told_to_walk: Vec<Entity> = free
            .iter(world)
            .filter(|(_, id)| self.is_told_of(id))
            .map(|(entity, _)| entity)
            .collect();

        for entity in told_to_walk {
            world.entity_mut(entity).insert(WalkedApart);
        }

        self.lends_and_takes_back(world, led, at);
        self.puts_back_what_was_moved_here(world, led);

        let mut over = Vec::new();

        for (id, path) in &mut self.paths {
            let Some(entity) = world.resource::<Known>().entity(id) else {
                over.push(id.clone());

                continue;
            };

            if led.contains(&entity) {
                continue;
            }

            let is_over = path.is_over(at);

            if let Some(sample) = path.shown(at) {
                is_put(world, entity, &sample.place);

                if let Some(mut walking) = world.get_mut::<Walking>(entity) {
                    let (does, goes) = match sample.walks {
                        Some(walks) if !is_over => (walks.does, walks.goes),
                        _ => (at_rest(walking.does()), DVec3::ZERO),
                    };
                    let wall = sample
                        .walks
                        .and_then(|walks| walks.wall)
                        .map(Bearing::toward);

                    *walking = walking.seeming(does, goes, wall);
                }
            }

            if is_over {
                over.push(id.clone());
            }
        }

        for id in over {
            self.paths.remove(&id);
        }

        self.lying.is_shown(world, at);
        self.seeming.is_shown(world, at, passed, led);
    }

    fn lends_and_takes_back(&mut self, world: &mut World, led: &EntityHashSet, at: f64) {
        let mut loose = world.query::<(Entity, &Id, &ToldLoose, &Body)>();

        let turned: Vec<(Entity, Id, Body)> = loose
            .iter(world)
            .filter(|(entity, _, _, body)| body.is_led() == led.contains(entity))
            .map(|(entity, id, told, _)| (entity, id.clone(), told.0.clone()))
            .collect();

        for (entity, id, told) in turned {
            if led.contains(&entity) {
                let velocity = self
                    .paths
                    .get(&id)
                    .map_or(DVec3::ZERO, |path| path.velocity(at));

                world.entity_mut(entity).insert((
                    told,
                    Moving {
                        velocity: velocity.as_vec3(),
                        ..Moving::default()
                    },
                ));

                continue;
            }

            let was = standing(world, entity);
            let place = self
                .paths
                .get_mut(&id)
                .and_then(|path| path.shown(at))
                .map(|sample| sample.place)
                .or_else(|| self.seen.written(&id)?.part::<Place>());

            world.entity_mut(entity).insert(told.led());

            if let Some(place) = place {
                is_put(world, entity, &place);
                is_seen_from(world, entity, &was, METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE);
            }
        }
    }

    fn puts_back_what_was_moved_here(&mut self, world: &mut World, led: &EntityHashSet) {
        let elsewhere = self
            .elsewhere
            .get_or_insert_with(|| SystemState::new(world));
        let moved = elsewhere
            .get(world)
            .map(|elsewhere| elsewhere.put_in_another_place().entities)
            .unwrap_or_default();

        for entity in moved {
            let is_kept_elsewhere = |id: &Id| self.paths.contains_key(id);
            let place = world
                .get::<Id>(entity)
                .filter(|id| !led.contains(&entity) && !is_kept_elsewhere(id))
                .and_then(|id| self.seen.written(id))
                .and_then(Written::part::<Place>);

            if let Some(place) = place {
                is_put(world, entity, &place);
            }
        }
    }
}
