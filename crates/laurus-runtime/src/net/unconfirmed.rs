use std::collections::BTreeMap;

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    world::{EntityRef, Mut, World},
};
use laurus_interface::is_of_the_interface;
use laurus_physics::{Body, Walker};
use laurus_scene::{Id, Part, Parts, Place, Registered, Registry, Seen, Value, Whole};
use laurus_script::{WhatScriptsWrote, WrittenByAScript};
use toml::Table;

use crate::{cutscenes::Cutscene, minds::Mind, net::rolls::ToldRolls, person::Person};

pub const MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME: f64 = 1000.0;
const TURNED_ON_FROM_WHAT_WAS_SAID_TO_IT: [(&str, &str); 1] = [(Mind::NAME, "state")];
const HELD_ELSEWHERE: [&str; 3] = [Place::NAME, Body::NAME, Cutscene::NAME];
const LED_BY_WHO_PLAYS: [&str; 2] = [Walker::NAME, Person::NAME];

#[derive(Debug, PartialEq)]
enum AsLeft {
    Whole(Option<Table>),
    Fields(BTreeMap<&'static str, Option<Value>>),
}

#[derive(Debug)]
struct Written {
    last_at: f64,
    as_left: AsLeft,
    told_then: Option<Option<Table>>,
}

#[derive(Debug, Default)]
pub struct Unconfirmed(EntityHashMap<BTreeMap<&'static str, Written>>);

struct Told<'a> {
    seen: &'a Seen,
    led: &'a EntityHashSet,
}

impl Written {
    fn is_written_again(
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

            (as_left, _) => *as_left = AsLeft::Whole(part.written(entity)),
        }
    }

    fn waits_for_the_host(
        &mut self,
        part: &Registered,
        entity: EntityRef<'_>,
        told: Option<&Table>,
    ) -> bool {
        let then = self.told_then.get_or_insert_with(|| told.cloned()).as_ref();

        match &self.as_left {
            AsLeft::Whole(_) => then == told && part.written(entity).as_ref() != told,

            AsLeft::Fields(fields) => {
                let (Some(then), Some(told)) = (then, told) else {
                    return false;
                };

                fields.keys().any(|field| {
                    let told = part.within(told, field);

                    told == part.within(then, field) && told != part.get(entity, field)
                })
            }
        }
    }

    fn stays_as_it_is(&self, part: &Registered, entity: EntityRef<'_>, told: &mut Parts) {
        match &self.as_left {
            AsLeft::Whole(_) => {
                match part.written(entity) {
                    Some(here) => told.insert(part.name.to_owned(), here),
                    None => told.remove(part.name),
                };
            }

            AsLeft::Fields(fields) => {
                for field in fields.keys() {
                    if let Some(table) = told.get_mut(part.name)
                        && let Some(here) = part.get(entity, field)
                        && let Ok(changed) = part.with(table, field, &here)
                    {
                        *table = changed;
                    }
                }
            }
        }
    }

    fn goes_back_to(
        self,
        part: &Registered,
        told: Option<&Table>,
        world: &mut World,
        entity: Entity,
    ) {
        let here = world.entity(entity);

        match self.as_left {
            AsLeft::Whole(left) => {
                let is_as_left = part.written(here) == left;
                let mut entity = world.entity_mut(entity);

                match told {
                    Some(told) if is_as_left && left.as_ref() != Some(told) => {
                        said_if_refused(part, part.put(&mut entity, told));
                    }

                    Some(_) => {}
                    None => part.take_from(&mut entity),
                }
            }

            AsLeft::Fields(fields) => {
                let Some(told) = told else {
                    return;
                };

                for (field, left) in fields {
                    let here = part.get(world.entity(entity), field);
                    let goes_back = here == left
                        || TURNED_ON_FROM_WHAT_WAS_SAID_TO_IT.contains(&(part.name, field));
                    let told = part.within(told, field);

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
    fn parts_of(&self, world: &World, entity: Entity) -> Option<&Parts> {
        let there = world.get_entity(entity).ok()?;

        if there.contains::<Whole>() {
            return Some(self.seen.whole());
        }

        if is_of_the_interface(there) {
            return None;
        }

        there
            .get::<Id>()
            .and_then(|id| self.seen.written(id))
            .map(|written| &written.parts)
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
        told: &mut Parts,
    ) {
        let Some(written) = self.0.get_mut(&entity) else {
            return;
        };
        let here = world.entity(entity);

        if is_of_the_interface(here) {
            return;
        }

        for (name, written) in written {
            if let Some(part) = registry.part(name)
                && !HELD_ELSEWHERE.contains(name)
                && written.waits_for_the_host(part, here, told.get(*name))
            {
                written.stays_as_it_is(part, here, told);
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

        self.0
            .entry(one.entity)
            .or_default()
            .entry(part.name)
            .or_insert_with(|| Written {
                last_at: at,
                as_left: AsLeft::Fields(BTreeMap::new()),
                told_then: told
                    .parts_of(world, one.entity)
                    .map(|parts| parts.get(part.name).cloned()),
            })
            .is_written_again(at, part, entity, one.field);
    }

    fn goes_back(&mut self, (world, registry): (&mut World, &Registry), told: &Told<'_>, at: f64) {
        self.0.retain(|entity, written| {
            let due = written.extract_if(.., |_, written| {
                at - written.last_at >= MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME
            });

            for (name, written) in due {
                if let Some(part) = registry.part(name)
                    && let Some(parts) = told.parts_of(world, *entity)
                    && told.has_the_last_word_on(world, *entity, name)
                {
                    written.goes_back_to(part, parts.get(name), world, *entity);
                }
            }

            !written.is_empty()
        });
    }
}
