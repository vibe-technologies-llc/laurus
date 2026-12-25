#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{Or, With},
    world::World,
};
use laurus_physics::{SleepsOn, Touches, can_be_touched, touching};
use laurus_scene::{EvenAtRest, Id, Known};
use laurus_script::{Hook, Script, running_file, script_answers};
use toml::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Component)]
pub struct HasFelt {
    others: BTreeSet<Id>,
    is_caught_up: bool,
}

#[derive(Default)]
pub struct CaughtUp {
    pub told_before: BTreeSet<(Entity, Entity)>,
    pub came: Vec<(Entity, Entity)>,
    pub left: Vec<(Entity, Entity)>,
}

impl HasFelt {
    pub fn read(value: &Value) -> Option<Self> {
        let others = value.as_array()?;

        Some(Self {
            others: others
                .iter()
                .filter_map(|other| Id::new(other.as_str()?))
                .collect(),
            is_caught_up: false,
        })
    }

    pub fn beside(mut self, touched: impl Iterator<Item = Id>) -> Self {
        self.others.extend(touched);
        self
    }

    pub fn written(&self) -> Value {
        self.others
            .iter()
            .map(|other| Value::from(other.as_str()))
            .collect::<Vec<_>>()
            .into()
    }
}

fn felt_by(world: &World, me: Entity) -> Option<HasFelt> {
    let before = world.get::<HasFelt>(me).cloned();
    let hears = [Hook::Touches, Hook::LetsGo]
        .into_iter()
        .any(|hook| script_answers(world, me, hook));

    (hears || before.is_some()).then(|| before.unwrap_or_default())
}

pub fn keeps_what_it_felt(world: &mut World, me: Entity) {
    let Some(before) = felt_by(world, me) else {
        return;
    };

    let touched: Vec<Id> = touching(world, me)
        .into_iter()
        .filter_map(|other| world.get::<Id>(other).cloned())
        .collect();

    world.entity_mut(me).insert(HasFelt {
        is_caught_up: false,
        ..before.beside(touched.into_iter())
    });
}

pub fn felt_by_scripts(world: &mut World) -> Vec<(Entity, Vec<Entity>, HasFelt)> {
    let mut scripted =
        world.query_filtered::<Entity, (Or<(With<Script>, With<HasFelt>)>, EvenAtRest)>();

    let scripted: Vec<Entity> = scripted.iter(world).collect();

    scripted
        .into_iter()
        .filter_map(|me| {
            let before = felt_by(world, me)?;

            Some((me, touching(world, me), before))
        })
        .collect()
}

pub fn catch_up(world: &mut World, touches: &Touches) -> CaughtUp {
    let mut felt = world.query::<(Entity, &HasFelt)>();
    let mut felt: Vec<(Entity, HasFelt)> = felt
        .iter(world)
        .map(|(me, felt)| (me, felt.clone()))
        .collect();
    let mut caught_up = CaughtUp::default();

    felt.sort_unstable_by_key(|(me, _)| *me);

    for (me, felt) in felt {
        if running_file(world, me).is_none() {
            continue;
        }

        let known = world.resource::<Known>();
        let began: Vec<Entity> = touches
            .began
            .iter()
            .filter_map(|pair| match *pair {
                [one, other] if one == me => Some(other),
                [other, one] if one == me => Some(other),
                _ => None,
            })
            .collect();
        let now = touching(world, me);

        let mut waits = BTreeSet::new();
        let mut before = Vec::new();

        for id in felt.others {
            let Some(other) = known.entity(&id) else {
                waits.insert(id);
                continue;
            };

            before.push(other);

            if now.contains(&other) || began.contains(&other) {
                caught_up.told_before.insert((me, other));
                continue;
            }

            let is_to_come = [me, other].into_iter().any(|entity| {
                world.get::<SleepsOn>(entity).is_some() || !can_be_touched(world, entity)
            });

            if is_to_come {
                waits.insert(id);
            } else {
                caught_up.left.push((me, other));
            }
        }

        if !felt.is_caught_up {
            let unheard = now
                .into_iter()
                .filter(|other| !before.contains(other) && !began.contains(other));

            caught_up.came.extend(unheard.map(|other| (me, other)));
        }

        if waits.is_empty() {
            world.entity_mut(me).remove::<HasFelt>();
        } else {
            world.entity_mut(me).insert(HasFelt {
                others: waits,
                is_caught_up: true,
            });
        }
    }

    caught_up
}
