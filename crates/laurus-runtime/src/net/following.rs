use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    mem,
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
use laurus_physics::{Body, Doing, MOST_TRACKS, Moving, Tracks, WalkedApart, Walker, Walking};
use laurus_scene::{
    self as scene, Between, Clock, Elsewhere, EvenAtRest, Garbled, Id, Known, Name, Place,
    Registry, Scene, Seen, Tide, Unpacked, Unpacking, Whole, Wire, Written,
};
use laurus_script::WhatScriptsWrote;

use crate::{
    cutscenes::{Cutscene, Rollings},
    decals::is_left_to_fade,
    driving::standing,
    game::STEP,
    jolts::{Jolted, Jolts},
    motion::{Grip, goes_with_a_joint},
    net::{
        alone::{Alone, hangs, hangs_below},
        cut_to::ToldCut,
        driven::{Driven, Seeming},
        jolted::ToldJolt,
        limbs::{LiesLimp, Lying},
        moves::{Bearing, MILLISECONDS_BETWEEN_TELLINGS, Moves, Path, Sample},
        righting::{METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE, is_seen_from},
        rolls::{Roll, ToldRolls},
        tides::{Stood, Tides},
        trodden::ToldTrack,
        unconfirmed::Unconfirmed,
    },
    panning::cuts_as_told_by_the_host,
    person::Person,
};

const MOST_JOLTS_AWAITED: usize = 256;
const MOST_CUTS_AWAITED: usize = 256;
pub const MILLISECONDS_BEHIND: f64 = 2.0 * MILLISECONDS_BETWEEN_TELLINGS as f64;
const DRIFT_PUT_RIGHT_AT_ONCE: f64 = 500.0;
const MILLISECONDS_THE_DRIFT_IS_PUT_RIGHT_OVER: f64 = 1000.0;
const TIMES_HEARD_BEFORE_IT_GOES_EVENLY: u32 = 10;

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
    times_heard: u32,
    drift: f64,
}

#[derive(Default)]
pub struct Follower {
    seen: Seen,
    paths: BTreeMap<Id, Path>,
    lying: Lying,
    seeming: Seeming,
    unconfirmed: Unconfirmed,
    alone: Alone,
    clock: HostsClock,
    tides: Tides,
    jolts: Vec<(f64, Jolted)>,
    cuts: Vec<(f64, u32)>,
    tracks: VecDeque<(f64, ToldTrack)>,
    began_with: BTreeSet<Id>,
    has_heard_it_all: bool,
    led_last: EntityHashSet,
    elsewhere: Option<SystemState<Elsewhere<'static, 'static>>>,
}

impl HostsClock {
    fn hears(&mut self, at: f64) {
        if at <= self.heard_last && self.shown.is_some() {
            return;
        }

        let wanted = at - MILLISECONDS_BEHIND;
        let drift = self.shown.map_or(f64::INFINITY, |shown| wanted - shown);
        let first_were_late = drift > 0.0 && self.times_heard < TIMES_HEARD_BEFORE_IT_GOES_EVENLY;

        self.heard_last = at;
        self.times_heard = self.times_heard.saturating_add(1);

        if drift.abs() >= DRIFT_PUT_RIGHT_AT_ONCE || first_were_late {
            self.shown = Some(wanted);
            self.drift = 0.0;
        } else {
            self.drift = drift;
        }
    }

    fn passes(&mut self, passed: Duration) -> f64 {
        let passed = passed.as_secs_f64() * 1000.0;
        let put_right =
            self.drift * (1.0 - (-passed / MILLISECONDS_THE_DRIFT_IS_PUT_RIGHT_OVER).exp());
        let shown = self.shown.get_or_insert_default();

        self.drift -= put_right;
        *shown += passed + put_right;
        *shown
    }
}

fn is_not_put_back(error: &Unfollowed) {
    tracing::warn!(
        error = error as &dyn std::error::Error,
        "what a script did here was not put back as the host has it"
    );
}

pub fn is_put(world: &mut World, entity: Entity, place: &Place) {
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

pub fn hangs_from(world: &World, entity: Entity) -> Option<Id> {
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

fn as_it_rolls_here((world, registry): (&World, &Registry), entity: Entity, written: &mut Written) {
    if let (Some(mut told), Some(here)) =
        (written.part::<Cutscene>(), world.get::<Cutscene>(entity))
    {
        told.plays = here.plays;
        told.seconds = here.seconds;
        written.put(&told);
    }

    let covers = world.get_resource::<ToldRolls>().map(|told| &told.covers);

    if let Some(covered) = covers.and_then(|covers| covers.parts.get(&entity)) {
        is_covered((world, registry), entity, covered, written);
    }
}

fn is_covered(
    (world, registry): (&World, &Registry),
    entity: Entity,
    covered: &BTreeSet<String>,
    told: &mut Written,
) {
    for name in covered {
        let here = registry
            .part(name)
            .and_then(|part| part.form(world.entity(entity)));

        if here.is_some() && told.parts.contains_key(name) {
            told.holds(name, here);
        }
    }
}

fn who_go_with_a_joint(world: &mut World) -> Vec<Entity> {
    let mut gripping = world.query_filtered::<Entity, With<Grip>>();

    gripping
        .iter(world)
        .filter(|entity| goes_with_a_joint(world, *entity))
        .collect()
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
        WhatScriptsWrote::is_asked(world);

        let mut ids = world.query_filtered::<&Id, EvenAtRest>();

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

        let shown = self.clock.shown.unwrap_or_default();

        if let Err(error) = self.hears_what_scripts_did(world, shown, led) {
            is_not_put_back(&error);
        }

        world.resource_scope(|world, registry: Mut<'_, Registry>| {
            let followed = Wire::of(&registry).unpacked(bytes, &mut self.seen)?;
            let changed = self.what_may_be_followed(world, followed.changed, shown);

            self.is_as_told(
                (world, &registry),
                &changed,
                |id| followed.placed.contains(id).then_some(at),
                led,
            )?;

            if followed.whole {
                self.whole_is_as_told(world, &registry)?;
            }

            Ok(())
        })
    }

    fn hears_what_scripts_did(
        &mut self,
        world: &mut World,
        at: f64,
        led: &EntityHashSet,
    ) -> Result<(), Unfollowed> {
        let again = self.alone.hears_what_scripts_did(world, &self.seen, at);

        self.is_told_again(world, &again, led)
    }

    fn is_told_again(
        &mut self,
        world: &mut World,
        again: &BTreeSet<Id>,
        led: &EntityHashSet,
    ) -> Result<(), Unfollowed> {
        if again.is_empty() {
            return Ok(());
        }

        world.resource_scope(|world, registry: Mut<'_, Registry>| {
            self.is_as_told((world, &registry), again, |_| None, led)
        })
    }

    fn what_may_be_followed(
        &mut self,
        world: &mut World,
        mut changed: BTreeSet<Id>,
        at: f64,
    ) -> BTreeSet<Id> {
        let held: Vec<Entity> = self.alone.hung_elsewhere().collect();

        self.alone
            .takes_the_names_the_host_gave(world, &self.seen, &changed, at);
        self.alone.are_the_hosts_too(world, &self.seen, &changed);

        for entity in held {
            if !self.alone.keeps_where_it_hangs(entity)
                && let Some(id) = world.get::<Id>(entity)
            {
                self.paths.remove(id);
            }
        }

        let gone: Vec<(Id, Entity)> = changed
            .iter()
            .filter(|id| !self.is_told_of(id))
            .filter_map(|id| Some((id.clone(), world.resource::<Known>().entity(id)?)))
            .collect();

        for (id, entity) in gone {
            self.is_emptied_of_what_is_told(world, entity);

            if is_left_to_fade(world, entity) {
                self.paths.remove(&id);
                changed.remove(&id);
            }
        }

        if !self.has_heard_it_all {
            return changed;
        }

        changed
            .into_iter()
            .filter(|id| !self.alone.withholds(world, &self.seen, id))
            .collect()
    }

    fn is_emptied_of_what_is_told(&mut self, world: &mut World, entity: Entity) {
        for (entity, id) in self.alone.hangs_back_from_under(world, &self.seen, entity) {
            self.hangs_as_told(world, entity, &id);
        }
    }

    fn hangs_as_told(&mut self, world: &mut World, entity: Entity, id: &Id) {
        let Some(written) = self.seen.written(id) else {
            return;
        };
        let place = written.part::<Place>();
        let was = standing(world, entity);
        let above = written
            .parent
            .as_ref()
            .and_then(|above| world.resource::<Known>().entity(above));

        let in_the_way = above
            .map(|above| self.taken_out_from_between(world, above, entity))
            .unwrap_or_default();

        self.alone.is_hung_back(entity);
        hangs(world, entity, above);

        if !self.paths.contains_key(id)
            && let Some(place) = place
        {
            is_put(world, entity, &place);
        }

        is_seen_from(world, entity, &was, METRES_WHAT_GOES_IS_PUT_RIGHT_AT_ONCE);

        for (entity, id) in in_the_way {
            self.hangs_as_told(world, entity, &id);
        }
    }

    fn taken_out_from_between(
        &self,
        world: &mut World,
        below: Entity,
        top: Entity,
    ) -> Vec<(Entity, Id)> {
        let mut taken_out = Vec::new();

        for entity in hangs_below(world, below, top) {
            let id = world.get::<Id>(entity).cloned();
            let told = id.as_ref().and_then(|id| self.seen.written(id));

            if let Some(told) = told
                && hangs_from(world, entity) == told.parent
            {
                continue;
            }

            hangs(world, entity, None);
            taken_out.extend(id.map(|id| (entity, id)));
        }

        taken_out
    }

    fn what_scripts_did_goes_back(
        &mut self,
        world: &mut World,
        at: f64,
        led: &EntityHashSet,
    ) -> Result<(), Unfollowed> {
        self.hears_what_scripts_did(world, at, led)?;

        if !self.has_heard_it_all {
            return Ok(());
        }

        let back = self.alone.comes_back(world, &self.seen, at);

        self.is_told_again(world, &back, led)?;

        for id in &back {
            self.rests_where_it_was_told(world, id, led);
        }

        for (entity, id) in self.alone.hangs_back(world, &self.seen, at, led) {
            self.hangs_as_told(world, entity, &id);
        }

        self.alone.is_named_back(world, &self.seen, at);

        let unmade = world.resource_scope(|world, registry: Mut<'_, Registry>| {
            self.alone.is_the_hosts_to_make((world, &registry), at)
        });

        for entity in unmade {
            if world.get_entity(entity).is_ok() {
                self.is_emptied_of_what_is_told(world, entity);
                world.despawn(entity);
            }
        }

        Ok(())
    }

    fn is_as_told(
        &mut self,
        (world, registry): (&mut World, &Registry),
        changed: &BTreeSet<Id>,
        placed_at: impl Fn(&Id) -> Option<u32>,
        led: &EntityHashSet,
    ) -> Result<(), Unfollowed> {
        let mut told = Scene::default();
        let hung: Vec<(Entity, Option<Entity>)> = self
            .alone
            .hung_elsewhere()
            .map(|entity| (entity, world.get::<ChildOf>(entity).map(ChildOf::parent)))
            .collect();

        for id in changed {
            match self.seen.written(id).cloned() {
                Some(written) => {
                    let written =
                        self.as_it_is_followed((world, registry), id, written, placed_at(id), led);

                    told.entities.insert(id.clone(), written);
                }

                None => {
                    self.paths.remove(id);
                }
            }
        }

        let is_hung_anew = told.entities.iter().any(|(id, written)| {
            world
                .resource::<Known>()
                .entity(id)
                .is_some_and(|entity| hangs_from(world, entity) != written.parent)
        });

        told.followed_by(world, registry, changed)?;

        if is_hung_anew {
            for (entity, _) in &hung {
                hangs(world, *entity, None);
            }
        }

        for (entity, above) in hung {
            hangs(world, entity, above);
        }

        for id in changed {
            let body = self.seen.written(id).and_then(Written::part::<Body>);

            if let Some(entity) = world.resource::<Known>().entity(id) {
                is_told_loose(world, entity, body);
            }
        }

        Ok(())
    }

    fn whole_is_as_told(
        &mut self,
        world: &mut World,
        registry: &Registry,
    ) -> Result<(), Unfollowed> {
        let mut told = Written {
            parts: self.seen.whole().clone(),
            ..Written::default()
        };
        let mut wholes = world.query_filtered::<Entity, With<Whole>>();

        let whole = wholes.iter(world).next();

        if let Some(whole) = whole {
            self.unconfirmed
                .stays_till_the_host_says((world, registry), whole, &mut told);
        }

        if let Some(whole) = whole
            && let Some(rolls) = world.get_resource::<ToldRolls>()
        {
            is_covered((world, registry), whole, &rolls.covers.whole, &mut told);
        }

        let told = Scene {
            whole: told.in_text(),
            ..Scene::default()
        };

        told.whole_followed_by(world, registry)?;

        Ok(())
    }

    pub fn hears_rolls(&mut self, world: &mut World, at: u32, rolls: &[Roll]) {
        self.clock.hears(at.into());

        world.try_resource_scope(|world, mut told: Mut<'_, ToldRolls>| {
            for roll in rolls {
                if let Some(id) = self.seen.id(roll.number) {
                    told.hears(at.into(), id, roll);
                }
            }

            world.resource_scope(|world, rollings: Mut<'_, Rollings>| {
                told.covers_anew(world, &rollings);
            });
        });
    }

    fn takes_up_what_a_cutscene_held(
        &mut self,
        world: &mut World,
        led: &EntityHashSet,
    ) -> Result<(), Unfollowed> {
        let Some(mut told) = world.get_resource_mut::<ToldRolls>() else {
            return Ok(());
        };

        let let_go: BTreeSet<Id> = mem::take(&mut told.let_go)
            .into_iter()
            .filter(|id| self.is_told_of(id))
            .collect();
        let lets_go_of_the_whole = mem::take(&mut told.lets_go_of_the_whole);

        if let_go.is_empty() && !lets_go_of_the_whole {
            return Ok(());
        }

        world.resource_scope(|world, registry: Mut<'_, Registry>| {
            self.is_as_told((world, &registry), &let_go, |_| None, led)?;

            if lets_go_of_the_whole {
                self.whole_is_as_told(world, &registry)?;
            }

            for id in &let_go {
                self.rests_where_it_was_told(world, id, led);
            }

            Ok(())
        })
    }

    fn rests_where_it_was_told(&self, world: &mut World, id: &Id, led: &EntityHashSet) {
        let place = self.seen.written(id).and_then(Written::part::<Place>);

        if !self.paths.contains_key(id)
            && let Some(entity) = world.resource::<Known>().entity(id)
            && !led.contains(&entity)
            && let Some(place) = place
        {
            is_put(world, entity, &place);
        }
    }

    fn as_it_is_followed(
        &mut self,
        (world, registry): (&World, &Registry),
        id: &Id,
        mut written: Written,
        placed_at: Option<u32>,
        led: &EntityHashSet,
    ) -> Written {
        let shown = self.clock.shown.unwrap_or_default();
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

        self.unconfirmed
            .stays_till_the_host_says((world, registry), entity, &mut written);
        as_it_rolls_here((world, registry), entity, &mut written);

        if self.alone.keeps_its_name(entity) {
            written.name = world.get::<Name>(entity).map(|name| name.0.clone());
        }

        let hangs_elsewhere = self.alone.keeps_where_it_hangs(entity);

        let Some(here) = world.get::<Place>(entity) else {
            return written;
        };
        let Some(place) = written.part::<Place>() else {
            return written;
        };

        if goes_with_a_joint(world, entity) && hangs_from(world, entity) == written.parent {
            self.paths.remove(id);
            written.put(here);

            return written;
        }

        if is_led_here {
            if let Some(at) = placed_at {
                self.rests_there_once_it_is_let_go(id, at.into(), &place, shown);
            }

            as_held_here(world, entity, &mut written);

            if hangs_elsewhere {
                written.parent = hangs_from(world, entity);
            }

            return written;
        }

        if hangs_elsewhere {
            if let (Some(at), Some(path)) = (placed_at, self.paths.get_mut(id)) {
                path.goes_on(
                    Sample {
                        at: at.into(),
                        place,
                        walks: None,
                    },
                    true,
                    shown,
                );
            }

            written.parent = hangs_from(world, entity);
            written.put(here);

            return written;
        }

        if hangs_from(world, entity) != written.parent {
            self.paths.insert(
                id.clone(),
                Path::standing(placed_at.unwrap_or_default().into(), place),
            );

            return written;
        }

        if let Some(at) = placed_at.filter(|_| self.has_heard_it_all) {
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
                shown,
            );
        }

        if placed_at.is_none() || self.has_heard_it_all {
            written.put(here);
        }

        written
    }

    fn rests_there_once_it_is_let_go(&mut self, id: &Id, at: f64, place: &Place, shown: f64) {
        let rests = Sample {
            at,
            place: place.clone(),
            walks: None,
        };

        match self.paths.get_mut(id) {
            Some(path) => path.goes_on(rests, true, shown),

            None => {
                self.paths.insert(id.clone(), Path::beginning(rests, true));
            }
        }
    }

    pub fn hears_moves(&mut self, world: &World, moves: Moves) {
        let at = f64::from(moves.at);

        self.clock.hears(at);

        let shown = self.clock.shown.unwrap_or(at);

        for one in moves.all {
            let Some(id) = self.seen.id(one.number) else {
                continue;
            };
            let here = || {
                let entity = world.resource::<Known>().entity(id)?;

                if self.alone.keeps_where_it_hangs(entity) {
                    return Some(one.place.clone());
                }

                world.get::<Place>(entity).cloned()
            };
            let sample = Sample {
                at,
                place: one.place.clone(),
                walks: one.walks,
            };

            if let Some(path) = self.paths.get_mut(id) {
                path.goes_on(sample, false, shown);
            } else if let Some(here) = here() {
                let since = at - f64::from(MILLISECONDS_BETWEEN_TELLINGS);
                let mut path = Path::standing(since, here);

                path.goes_on(sample, false, shown);
                self.paths.insert(id.clone(), path);
            }
        }
    }

    pub fn lets_go(self, world: &mut World) {
        WhatScriptsWrote::is_no_longer_asked(world);

        let mut apart = world.query_filtered::<Entity, (With<WalkedApart>, EvenAtRest)>();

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

    pub fn hears_the_time(&mut self, at: u32) {
        self.clock.hears(at.into());
    }

    pub fn hears_the_tide(&mut self, stood: Stood) {
        self.clock.hears(stood.at.into());
        self.tides.hears(stood);
    }

    pub fn hears_jolts(&mut self, at: u32, jolts: &[ToldJolt]) {
        self.clock.hears(at.into());

        let room = MOST_JOLTS_AWAITED.saturating_sub(self.jolts.len());

        self.jolts.extend(jolts.iter().take(room).map(|jolt| {
            let was_at = f64::from(at) - f64::from(jolt.milliseconds_ago);

            (was_at, jolt.jolted)
        }));
    }

    pub fn hears_cuts(&mut self, at: u32, cuts: &[ToldCut]) {
        self.clock.hears(at.into());

        let room = MOST_CUTS_AWAITED.saturating_sub(self.cuts.len());

        self.cuts.extend(cuts.iter().take(room).map(|cut| {
            let was_at = f64::from(at) - f64::from(cut.milliseconds_ago);

            (was_at, cut.number)
        }));
    }

    pub fn hears_tracks(&mut self, at: u32, tracks: &[ToldTrack]) {
        self.clock.hears(at.into());

        let room = MOST_TRACKS.saturating_sub(self.tracks.len());

        self.tracks
            .extend(tracks.iter().take(room).map(|track| (at.into(), *track)));
    }

    fn snow_is_trodden_as_told(&mut self, world: &mut World, at: f64) {
        if self.tracks.is_empty() {
            return;
        }

        let mut tracks = world.resource_mut::<Tracks>();

        while let Some((_, told)) = self.tracks.pop_front_if(|(was_at, _)| *was_at <= at) {
            tracks.is_told_of(told.number, told.track);
        }
    }

    fn is_jolted_as_told(&mut self, world: &mut World, at: f64) {
        let tide = *world.resource::<Tide>();
        let mut jolts = world.resource_mut::<Jolts>();

        for (_, jolted) in self.jolts.extract_if(.., |(was_at, _)| *was_at <= at) {
            jolts.is_told_by_the_host(&tide, jolted);
        }
    }

    fn is_cut_as_told(&mut self, world: &mut World, at: f64) {
        let due: Vec<(f64, u32)> = self
            .cuts
            .extract_if(.., |(was_at, _)| *was_at <= at)
            .collect();

        for (_, number) in due {
            if let Some(eyes) = self.entity(world, number) {
                cuts_as_told_by_the_host(world, eyes);
            }
        }
    }

    pub fn hears_limbs(&mut self, at: u32, limp: Vec<LiesLimp>, rest: bool) {
        let at = f64::from(at);

        self.clock.hears(at);

        let shown = self.clock.shown.unwrap_or(at);

        for one in limp {
            if let Some(id) = self.seen.id(one.number) {
                self.lying.hears(at, shown, id, one.limbs, rest);
            }
        }
    }

    pub fn has_been_told_it_all(&mut self, world: &mut World) {
        self.has_heard_it_all = true;
        self.alone
            .is_given_as_long_from(world, self.clock.shown.unwrap_or_default());

        if let Some(mut told) = world.get_resource_mut::<ToldRolls>() {
            told.is_told_the_world = true;
        }

        world.resource_mut::<Tracks>().comes_back([]);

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

        if let Some(seconds) = self.tides.shown(at) {
            let clock = *world.resource::<Clock>();

            world.resource_mut::<Tide>().shows(seconds, &clock, STEP);
        }

        self.is_jolted_as_told(world, at);
        self.is_cut_as_told(world, at);
        self.snow_is_trodden_as_told(world, at);

        let mut free = world
            .query_filtered::<(Entity, &Id), (With<Walker>, Without<WalkedApart>, EvenAtRest)>();

        let told_to_walk: Vec<Entity> = free
            .iter(world)
            .filter(|(_, id)| self.is_told_of(id))
            .map(|(entity, _)| entity)
            .collect();

        for entity in told_to_walk {
            world.entity_mut(entity).insert(WalkedApart);
        }

        self.lends_and_takes_back(world, led, at);

        if let Err(error) = self.takes_up_what_a_cutscene_held(world, led) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "what a cutscene held was not taken up as the host has it"
            );
        }

        let led = &self.moved_here(world, at, led);

        if let Err(error) = self.what_scripts_did_goes_back(world, at, led) {
            is_not_put_back(&error);
        }

        let kept_here: EntityHashSet = led
            .iter()
            .copied()
            .chain(self.alone.hung_elsewhere())
            .chain(who_go_with_a_joint(world))
            .collect();

        self.puts_back_what_was_moved_here(world, &kept_here);
        self.takes_up_what_was_led(world, at, led, &kept_here);

        let mut over = Vec::new();

        for (id, path) in &mut self.paths {
            let Some(entity) = world.resource::<Known>().entity(id) else {
                over.push(id.clone());

                continue;
            };

            if kept_here.contains(&entity) {
                continue;
            }

            let is_over = path.is_over(at);

            if let Some(sample) = path.shown(at) {
                is_put(world, entity, &sample.place);

                let told = sample.walks.and_then(|walks| {
                    walks
                        .on_a_rope(|number| world.resource::<Known>().entity(self.seen.id(number)?))
                });

                if let Some(mut walking) = world.get_mut::<Walking>(entity) {
                    let (does, goes) = match sample.walks {
                        Some(walks) if !is_over => (walks.does, walks.goes),
                        _ => (at_rest(walking.does()), DVec3::ZERO),
                    };
                    let wall = sample
                        .walks
                        .and_then(|walks| walks.wall)
                        .map(Bearing::toward);

                    let rope = told
                        .or_else(|| walking.on_a_rope().filter(|_| is_over))
                        .filter(|_| does == Doing::Climbing);

                    *walking = walking.seeming(does, goes, wall).seeming_on(rope);
                }
            }

            if is_over {
                over.push(id.clone());
            }
        }

        for id in over {
            self.paths.remove(&id);
        }

        if self.has_heard_it_all {
            self.unconfirmed.are_put_back(world, &self.seen, at, led);
        }

        self.lying.is_shown(world, at);
        self.seeming.is_shown(world, at, passed, led);
    }

    fn moved_here(&self, world: &mut World, at: f64, led: &EntityHashSet) -> EntityHashSet {
        let Some(mut told) = world.get_resource_mut::<ToldRolls>() else {
            return led.clone();
        };

        told.shown = at;

        led.union(&told.covers.places).copied().collect()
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

    fn takes_up_what_was_led(
        &mut self,
        world: &World,
        at: f64,
        led: &EntityHashSet,
        kept_here: &EntityHashSet,
    ) {
        let was_led = mem::replace(&mut self.led_last, led.clone());

        for entity in was_led.difference(kept_here) {
            if world.get::<ToldLoose>(*entity).is_none()
                && let Some(place) = world.get::<Place>(*entity).cloned()
                && let Some(path) = world
                    .get::<Id>(*entity)
                    .and_then(|id| self.paths.get_mut(id))
            {
                path.is_led_there_from(Sample {
                    at,
                    place,
                    walks: None,
                });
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{HostsClock, MILLISECONDS_BEHIND, TIMES_HEARD_BEFORE_IT_GOES_EVENLY};

    const A_FRAME: Duration = Duration::from_millis(10);

    fn hears_every_telling(clock: &mut HostsClock, tellings: u32) {
        for telling in 1..=tellings {
            for _ in 0..5 {
                clock.passes(A_FRAME);
            }

            clock.hears(f64::from(telling) * 50.0);
        }
    }

    #[test]
    fn the_clock_of_a_host_first_heard_late_is_right_as_soon_as_it_is_heard_again() {
        let mut clock = HostsClock::default();

        clock.hears(1000.0);
        clock.passes(Duration::from_millis(50));
        clock.hears(1250.0);

        assert_eq!(clock.shown, Some(1250.0 - MILLISECONDS_BEHIND));
    }

    #[test]
    fn a_clock_that_is_off_is_put_right_a_little_every_frame_and_never_by_a_leap() {
        let mut clock = HostsClock::default();

        hears_every_telling(&mut clock, 2 * TIMES_HEARD_BEFORE_IT_GOES_EVENLY);

        let told_last = f64::from(TIMES_HEARD_BEFORE_IT_GOES_EVENLY) * 100.0;
        let was = clock.shown.expect("it was heard");

        clock.hears(told_last + 150.0);

        assert_eq!(clock.shown, Some(was));

        let mut was = was;

        for _ in 0..500 {
            let is = clock.passes(A_FRAME);
            let gone = is - was;

            assert!((10.0..11.6).contains(&gone), "{gone}");

            was = is;
        }

        let ends = told_last + 150.0 - MILLISECONDS_BEHIND + 5000.0;

        assert!((was - ends).abs() < 2.0, "{was} {ends}");
    }
}
