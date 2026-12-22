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

use crate::{cutscenes::Cutscene, net::rolls::ToldRolls, person::Person};

const MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME: f64 = 1000.0;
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
                if part.written(here) != left || left.as_ref() == told {
                    return;
                }

                let mut entity = world.entity_mut(entity);

                match told {
                    Some(told) => said_if_refused(part, part.put(&mut entity, told)),
                    None => part.take_from(&mut entity),
                }
            }

            AsLeft::Fields(fields) => {
                let Some(told) = told else {
                    return;
                };

                for (field, left) in fields {
                    let is_as_left = part.get(world.entity(entity), field) == left;
                    let told = part.within(told, field);

                    if is_as_left
                        && told != left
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
            for one in wrote {
                self.is_noted(world, &registry, one, at);
            }

            self.goes_back((world, &registry), &Told { seen, led }, at);
        });
    }

    fn is_noted(&mut self, world: &World, registry: &Registry, one: WrittenByAScript, at: f64) {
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
