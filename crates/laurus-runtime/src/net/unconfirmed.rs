use std::collections::BTreeMap;

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    world::{EntityRef, Mut, World},
};
use laurus_interface::is_of_the_interface;
use laurus_physics::{Body, Walker};
use laurus_scene::{
    self as scene, Form, Id, PaintedHere, Part, Parts, Place, Registered, Registry, Seen, Value,
    Whole, WrittenTiles,
};
use laurus_script::{WhatScriptsWrote, WrittenByAScript};

use crate::{cutscenes::Cutscene, minds::Mind, net::rolls::ToldRolls, person::Person};

pub const MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME: f64 = 1000.0;
const TURNED_ON_FROM_WHAT_WAS_SAID_TO_IT: [(&str, &str); 1] = [(Mind::NAME, "state")];
const HELD_ELSEWHERE: [&str; 3] = [Place::NAME, Body::NAME, Cutscene::NAME];
const LED_BY_WHO_PLAYS: [&str; 2] = [Walker::NAME, Person::NAME];

#[derive(Debug, PartialEq)]
enum AsLeft {
    Whole(Option<Form>),
    Fields(BTreeMap<&'static str, Option<Value>>),
}

#[derive(Debug)]
struct Said {
    last_at: f64,
    as_left: AsLeft,
    told_then: Option<Option<Form>>,
}

#[derive(Debug, Default)]
struct Written {
    said: Option<Said>,
    painted: BTreeMap<&'static str, PaintedHere>,
}

#[derive(Debug, Default)]
pub struct Unconfirmed(EntityHashMap<BTreeMap<&'static str, Written>>);

struct Told<'a> {
    seen: &'a Seen,
    led: &'a EntityHashSet,
}

#[derive(Clone, Copy)]
enum ToldOf<'a> {
    TheWhole(&'a Parts),
    AnEntity(&'a scene::Written),
}

impl ToldOf<'_> {
    fn form(self, part: &str) -> Option<Form> {
        match self {
            Self::TheWhole(parts) => parts.get(part).cloned().map(Form::of_text),
            Self::AnEntity(written) => written.form(part),
        }
    }

    fn grid(self, part: &str, field: &str) -> Option<WrittenTiles> {
        match self {
            Self::TheWhole(_) => None,
            Self::AnEntity(written) => written.grid(part, field),
        }
    }
}

impl Written {
    fn is_written_again(
        &mut self,
        at: f64,
        part: &Registered,
        entity: EntityRef<'_>,
        field: Option<&'static str>,
        told: Option<ToldOf<'_>>,
    ) {
        let is_written_whole = self.said.as_ref().is_some_and(Said::is_of_the_whole_part);

        if !is_written_whole
            && let Some(field) = field
            && let Some(here) = part.grid(entity, field)
        {
            let told = told.and_then(|told| told.grid(part.name, field));

            self.painted
                .entry(field)
                .or_default()
                .is_painted(&here, told.as_ref(), at);

            return;
        }

        if field.is_none() {
            self.painted.clear();
        }

        self.said
            .get_or_insert_with(|| Said {
                last_at: at,
                as_left: AsLeft::Fields(BTreeMap::new()),
                told_then: told.map(|told| told.form(part.name)),
            })
            .is_said_again(at, part, entity, field);
    }

    fn is_painted_over(
        &mut self,
        part: &Registered,
        entity: EntityRef<'_>,
        told: &mut scene::Written,
    ) {
        self.painted.retain(|field, painted| {
            let grids = part.grid(entity, field).zip(told.grid(part.name, field));
            let Some((here, there)) = grids else {
                return false;
            };

            if let Some(stays) = painted.stays_over(&here, &there) {
                told.lay(part.name, field, stays);
            }

            !painted.is_empty()
        });
    }

    fn cells_go_back(
        &mut self,
        part: &Registered,
        told: Option<ToldOf<'_>>,
        (world, entity): (&mut World, Entity),
        until: f64,
    ) {
        self.painted.retain(|field, painted| {
            let Some(here) = part.grid(world.entity(entity), field) else {
                return false;
            };

            let there = told.and_then(|told| told.grid(part.name, field));
            let goes_back = painted.goes_back(&here, there.as_ref(), until);

            if let Some(grid) = goes_back {
                part.lay(&mut world.entity_mut(entity), field, &grid);
            }

            !painted.is_empty()
        });
    }
}

impl Said {
    const fn is_of_the_whole_part(&self) -> bool {
        matches!(self.as_left, AsLeft::Whole(_))
    }

    fn is_said_again(
        &mut self,
        at: f64,
        part: &Registered,
        entity: EntityRef<'_>,
        field: Option<&'static str>,
    ) {
        self.last_at = at;

        match (&mut self.as_left, field) {
            (AsLeft::Fields(fields), Some(field)) => {
                fields.insert(field, part.get(entity, field));
            }

            (as_left, _) => *as_left = AsLeft::Whole(part.form(entity)),
        }
    }

    fn waits_for_the_host(
        &mut self,
        part: &Registered,
        entity: EntityRef<'_>,
        told: Option<&Form>,
    ) -> bool {
        let then = self.told_then.get_or_insert_with(|| told.cloned()).as_ref();

        match &self.as_left {
            AsLeft::Whole(_) => then == told && part.form(entity).as_ref() != told,

            AsLeft::Fields(fields) => {
                let (Some(then), Some(told)) = (then, told) else {
                    return false;
                };

                fields.keys().any(|field| {
                    let told = part.within(&told.table, field);

                    told == part.within(&then.table, field) && told != part.get(entity, field)
                })
            }
        }
    }

    fn stays_as_it_is(&self, part: &Registered, entity: EntityRef<'_>, told: &mut scene::Written) {
        match &self.as_left {
            AsLeft::Whole(_) => told.holds(part.name, part.form(entity)),

            AsLeft::Fields(fields) => {
                for field in fields.keys() {
                    if let Some(table) = told.parts.get_mut(part.name)
                        && let Some(here) = part.get(entity, field)
                        && let Ok(changed) = part.with(table, field, &here)
                    {
                        *table = changed;
                    }
                }
            }
        }
    }
}

impl AsLeft {
    fn goes_back_to(
        self,
        part: &Registered,
        told: Option<&Form>,
        world: &mut World,
        entity: Entity,
    ) {
        let here = world.entity(entity);

        match self {
            Self::Whole(left) => {
                let is_as_left = part.form(here) == left;
                let mut entity = world.entity_mut(entity);

                match told {
                    Some(told) if is_as_left && left.as_ref() != Some(told) => {
                        said_if_refused(part, part.put_form(&mut entity, told));
                    }

                    Some(_) => {}
                    None => part.take_from(&mut entity),
                }
            }

            Self::Fields(fields) => {
                let Some(told) = told else {
                    return;
                };

                for (field, left) in fields {
                    let here = part.get(world.entity(entity), field);
                    let goes_back = here == left
                        || TURNED_ON_FROM_WHAT_WAS_SAID_TO_IT.contains(&(part.name, field));
                    let told = part.within(&told.table, field);

                    if goes_back
                        && told != here
                        && let Some(told) = told
                        && let Some(set) = part.set(&mut world.entity_mut(entity), field, &told)
                    {
                        said_if_refused(part, set);
                    }
                }
            }
        }
    }
}

fn said_if_refused(part: &Registered, put: Result<(), laurus_scene::Wrong>) {
    if let Err(error) = put {
        tracing::warn!(
            part = part.name,
            error = &error as &dyn std::error::Error,
            "what a script wrote here was not put back as the host has it"
        );
    }
}

impl Told<'_> {
    fn of(&self, world: &World, entity: Entity) -> Option<ToldOf<'_>> {
        let there = world.get_entity(entity).ok()?;

        if there.contains::<Whole>() {
            return Some(ToldOf::TheWhole(self.seen.whole()));
        }

        if is_of_the_interface(there) {
            return None;
        }

        there
            .get::<Id>()
            .and_then(|id| self.seen.written(id))
            .map(ToldOf::AnEntity)
    }

    fn has_the_last_word_on(&self, world: &World, entity: Entity, part: &str) -> bool {
        let is_led = self.led.contains(&entity) && LED_BY_WHO_PLAYS.contains(&part);
        let is_covered = world.get_resource::<ToldRolls>().is_some_and(|rolls| {
            let covered = if world.get::<Whole>(entity).is_some() {
                Some(&rolls.covers.whole)
            } else {
                rolls.covers.parts.get(&entity)
            };

            covered.is_some_and(|covered| covered.contains(part))
        });

        !is_led && !is_covered && !HELD_ELSEWHERE.contains(&part)
    }
}

impl Unconfirmed {
    pub fn are_put_back(&mut self, world: &mut World, seen: &Seen, at: f64, led: &EntityHashSet) {
        let wrote = WhatScriptsWrote::since_last_asked(world);

        if wrote.is_empty() && self.0.is_empty() {
            return;
        }

        world.resource_scope(|world, registry: Mut<'_, Registry>| {
            let told = Told { seen, led };

            for one in wrote {
                self.is_noted((world, &registry), &told, one, at);
            }

            self.goes_back((world, &registry), &told, at);
        });
    }

    pub fn stays_till_the_host_says(
        &mut self,
        (world, registry): (&World, &Registry),
        entity: Entity,
        told: &mut scene::Written,
    ) {
        let Some(written) = self.0.get_mut(&entity) else {
            return;
        };
        let here = world.entity(entity);

        if is_of_the_interface(here) {
            return;
        }

        for (name, written) in written {
            let Some(part) = registry
                .part(name)
                .filter(|_| !HELD_ELSEWHERE.contains(name))
            else {
                continue;
            };

            written.is_painted_over(part, here, told);

            if let Some(said) = &mut written.said
                && said.waits_for_the_host(part, here, told.form(name).as_ref())
            {
                said.stays_as_it_is(part, here, told);
            }
        }
    }

    fn is_noted(
        &mut self,
        (world, registry): (&World, &Registry),
        told: &Told<'_>,
        one: WrittenByAScript,
        at: f64,
    ) {
        let (Some(part), Ok(entity)) = (registry.part(one.part), world.get_entity(one.entity))
        else {
            return;
        };
        let told = told.of(world, one.entity);

        self.0
            .entry(one.entity)
            .or_default()
            .entry(part.name)
            .or_default()
            .is_written_again(at, part, entity, one.field, told);
    }

    fn goes_back(&mut self, (world, registry): (&mut World, &Registry), told: &Told<'_>, at: f64) {
        let until = at - MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME;

        self.0.retain(|entity, all| {
            if world.get_entity(*entity).is_err() {
                return false;
            }

            all.retain(|name, written| {
                let Some(part) = registry.part(name) else {
                    return false;
                };

                let told = told
                    .of(world, *entity)
                    .filter(|_| told.has_the_last_word_on(world, *entity, name));

                written.cells_go_back(part, told, (world, *entity), until);

                if let Some(said) = written.said.take_if(|said| said.last_at <= until)
                    && let Some(told) = told
                {
                    said.as_left
                        .goes_back_to(part, told.form(name).as_ref(), world, *entity);
                }

                written.said.is_some() || !written.painted.is_empty()
            });

            !all.is_empty()
        });
    }
}
