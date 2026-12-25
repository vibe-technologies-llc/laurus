use std::{iter::successors, mem};

use bevy_ecs::{
    change_detection::{DetectChanges, DetectChangesMut, Tick},
    component::{Component, ComponentId},
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    lifecycle::{HookContext, Insert, Remove},
    observer::On,
    query::{Changed, Or},
    resource::Resource,
    system::{Query, SystemState},
    world::{DeferredWorld, Mut, World},
};
use laurus_physics::{Shard, is_pushed_by_nothing_since, leaves_the_solver};
use laurus_scene::{
    EvenAtRest, Hidden, OutOfPlay, Resting, Standing, Whole, is_out_of_play, rest_is_known,
};

use crate::{felt::keeps_what_it_felt, regions::Afar};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct OutOfSight {
    is_hidden: bool,
}

#[derive(Default, Resource)]
struct Stirred(EntityHashSet);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Told {
    to_hide: bool,
    to_rest: bool,
}

#[derive(Clone, Copy)]
pub enum LooksIn {
    AStep,
    AFrame,
}

#[derive(Clone, Copy, Resource)]
struct LookedLast {
    steps: [Tick; 2],
    frames: [Tick; 2],
}

type Turned =
    Query<'static, 'static, Entity, (Or<(Changed<Hidden>, Changed<Resting>)>, EvenAtRest)>;

#[derive(Default, Resource)]
struct Asking(Option<SystemState<Turned>>);

fn is_stirred(mut world: DeferredWorld<'_>, context: HookContext) {
    if let Some(mut stirred) = world.get_resource_mut::<Stirred>() {
        stirred.0.insert(context.entity);
    }
}

impl Told {
    fn of(world: &World, entity: Entity) -> Self {
        if world.get::<Whole>(entity).is_some() {
            return Self::default();
        }

        let to_rest = world
            .get::<Resting>(entity)
            .is_some_and(|resting| resting.rests);
        let to_hide = world
            .get::<Hidden>(entity)
            .is_some_and(|hidden| hidden.is_hidden);

        Self {
            to_hide: to_hide || to_rest,
            to_rest,
        }
    }

    const fn or(self, other: Self) -> Self {
        Self {
            to_hide: self.to_hide || other.to_hide,
            to_rest: self.to_rest || other.to_rest,
        }
    }
}

impl LookedLast {
    const fn from(now: Tick) -> Self {
        Self {
            steps: [now; 2],
            frames: [now; 2],
        }
    }

    const fn looks_again(&mut self, at: LooksIn, now: Tick) {
        let looked = match at {
            LooksIn::AStep => &mut self.steps,
            LooksIn::AFrame => &mut self.frames,
        };

        *looked = [looked[1], now];
    }

    fn whatever_all_have_seen(&self, now: Tick) -> Tick {
        let [step, frame] = [self.steps[0], self.frames[0]];

        if step.is_newer_than(frame, now) {
            frame
        } else {
            step
        }
    }
}

fn is_marked(world: &DeferredWorld<'_>, entity: Entity) -> bool {
    world
        .get::<OutOfSight>(entity)
        .is_some_and(|mark| mark.is_hidden)
}

pub fn marks_are_known(world: &mut World) {
    rest_is_known(world);
    world.init_resource::<Stirred>();
    world.init_resource::<Asking>();
    world.insert_resource(LookedLast::from(world.read_change_tick()));
    world
        .register_component_hooks::<Hidden>()
        .on_remove(is_stirred);
    world
        .register_component_hooks::<Resting>()
        .on_remove(is_stirred);

    world.add_observer(|hung: On<Insert<ChildOf>>, mut world: DeferredWorld<'_>| {
        let hung = hung.entity;
        let hangs_from = world.get::<ChildOf>(hung).map(ChildOf::parent);

        if is_marked(&world, hung) || hangs_from.is_some_and(|above| is_marked(&world, above)) {
            world.resource_mut::<Stirred>().0.insert(hung);
        }
    });
    world.add_observer(
        |let_go: On<Remove<ChildOf>>, mut world: DeferredWorld<'_>| {
            if is_marked(&world, let_go.entity) {
                world.resource_mut::<Stirred>().0.insert(let_go.entity);
            }
        },
    );
}

pub(crate) fn is_hidden_or_at_rest(world: &World, entity: Entity) -> bool {
    is_out_of_play(world, entity)
        || world
            .get::<OutOfSight>(entity)
            .is_some_and(|mark| mark.is_hidden)
}

pub fn is_in_sight(world: &World, entity: Entity) -> bool {
    world.get::<OutOfSight>(entity).is_none()
}

fn is_seen_again(world: &mut World, entity: Entity) {
    let mut entity = world.entity_mut(entity);

    entity.remove::<OutOfSight>();

    if let Some(mut standing) = entity.get_mut::<Standing>() {
        standing.set_changed();
    }
}

pub fn is_far_from_all(world: &mut World, entity: Entity) {
    let mut entity = world.entity_mut(entity);

    entity.insert(Afar);
    entity.insert_if_new(OutOfSight::default());
}

pub fn is_near_again(world: &mut World, entity: Entity) {
    let was_far = world.entity_mut(entity).take::<Afar>().is_some();

    if was_far
        && !world
            .get::<OutOfSight>(entity)
            .is_some_and(|mark| mark.is_hidden)
    {
        is_seen_again(world, entity);
    }
}

fn is_marked_as(world: &mut World, entity: Entity, is_hidden: bool) {
    let was_hidden = world
        .get::<OutOfSight>(entity)
        .is_some_and(|mark| mark.is_hidden);

    if was_hidden == is_hidden {
        return;
    }

    if is_hidden || world.get::<Afar>(entity).is_some() {
        world.entity_mut(entity).insert(OutOfSight { is_hidden });
    } else {
        is_seen_again(world, entity);
    }
}

fn is_put_to_rest(world: &mut World, entity: Entity, since: Tick) {
    keeps_what_it_felt(world, entity);
    leaves_the_solver(world, entity);
    world.entity_mut(entity).insert(OutOfPlay { since });
}

fn is_told_anew_of_what_changed(world: &mut World, entity: Entity, since: Tick) {
    let now = world.change_tick();
    let held: Vec<ComponentId> = world.entity(entity).archetype().iter_components().collect();
    let mut entity = world.entity_mut(entity);

    for part in held {
        let Ok(mut part) = entity.get_mut_by_id(part) else {
            continue;
        };

        if part.added().is_newer_than(since, now) {
            part.set_added();
        } else if part.last_changed().is_newer_than(since, now) {
            part.set_changed();
        }
    }
}

fn wakes(world: &mut World, entity: Entity) {
    if let Some(OutOfPlay { since }) = world.entity_mut(entity).take::<OutOfPlay>() {
        is_pushed_by_nothing_since(world, entity);
        is_told_anew_of_what_changed(world, entity, since);

        if let Some(mut shard) = world.get_mut::<Shard>(entity) {
            shard.set_changed();
        }
    }
}

pub fn what_is_told_to_goes_in_a_step(world: &mut World) {
    let now = world.change_tick();

    what_is_told_to_goes(world);
    world
        .resource_mut::<LookedLast>()
        .looks_again(LooksIn::AStep, now);
}

pub fn what_is_told_to_goes_in_a_frame(world: &mut World) {
    let now = world.change_tick();

    what_is_told_to_goes(world);
    world
        .resource_mut::<LookedLast>()
        .looks_again(LooksIn::AFrame, now);
}

pub fn what_is_told_to_goes(world: &mut World) {
    let mut stirred = world.resource_scope(|world, mut asking: Mut<'_, Asking>| {
        let asking = asking.0.get_or_insert_with(|| SystemState::new(world));
        let turned = asking.get(world).expect("a query that only reads a world");

        turned.iter().collect::<Vec<Entity>>()
    });

    stirred.extend(mem::take(&mut world.resource_mut::<Stirred>().0));

    if stirred.is_empty() {
        return;
    }

    let now = world.change_tick();
    let since = world.resource::<LookedLast>().whatever_all_have_seen(now);

    for entity in stirred {
        if world.get_entity(entity).is_err() {
            continue;
        }

        let told = successors(Some(entity), |entity| {
            world.get::<ChildOf>(*entity).map(ChildOf::parent)
        })
        .fold(Told::default(), |told, above| {
            told.or(Told::of(world, above))
        });

        let mut left = vec![(entity, told)];

        while let Some((entity, told)) = left.pop() {
            let rested = is_out_of_play(world, entity);

            if told.to_rest && !rested {
                is_put_to_rest(world, entity, since);
            }

            if rested && !told.to_rest {
                wakes(world, entity);
            }

            is_marked_as(world, entity, told.to_hide);

            let below: Vec<Entity> = world
                .get::<Children>(entity)
                .into_iter()
                .flatten()
                .copied()
                .collect();

            left.extend(
                below
                    .into_iter()
                    .map(|child| (child, told.or(Told::of(world, child)))),
            );
        }
    }
}

#[cfg(test)]
mod tests;
