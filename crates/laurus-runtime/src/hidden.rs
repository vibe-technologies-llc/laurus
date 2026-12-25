use std::{iter::successors, mem};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    lifecycle::{HookContext, Insert, Remove},
    observer::On,
    query::Changed,
    resource::Resource,
    system::{Query, SystemState},
    world::{DeferredWorld, Mut, World},
};
use laurus_scene::{Hidden, Standing, Whole};

use crate::regions::Afar;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct OutOfSight {
    is_hidden: bool,
}

#[derive(Default, Resource)]
struct Stirred(EntityHashSet);

type Turned = Query<'static, 'static, Entity, Changed<Hidden>>;

#[derive(Default, Resource)]
struct Asking(Option<SystemState<Turned>>);

fn is_stirred(mut world: DeferredWorld<'_>, context: HookContext) {
    if let Some(mut stirred) = world.get_resource_mut::<Stirred>() {
        stirred.0.insert(context.entity);
    }
}

fn is_marked(world: &DeferredWorld<'_>, entity: Entity) -> bool {
    world
        .get::<OutOfSight>(entity)
        .is_some_and(|mark| mark.is_hidden)
}

pub fn marks_are_known(world: &mut World) {
    world.init_resource::<Stirred>();
    world.init_resource::<Asking>();
    world
        .register_component_hooks::<Hidden>()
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

pub fn is_in_sight(world: &World, entity: Entity) -> bool {
    world.get::<OutOfSight>(entity).is_none()
}

fn is_told_to_hide(world: &World, entity: Entity) -> bool {
    world
        .get::<Hidden>(entity)
        .is_some_and(|hidden| hidden.is_hidden)
        && world.get::<Whole>(entity).is_none()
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

pub fn what_is_hidden_goes_out_of_sight(world: &mut World) {
    let mut stirred = world.resource_scope(|world, mut asking: Mut<'_, Asking>| {
        let asking = asking.0.get_or_insert_with(|| SystemState::new(world));
        let turned = asking.get(world).expect("a query that only reads a world");

        turned.iter().collect::<Vec<Entity>>()
    });

    stirred.extend(mem::take(&mut world.resource_mut::<Stirred>().0));

    for entity in stirred {
        if world.get_entity(entity).is_err() {
            continue;
        }

        let is_hidden = successors(Some(entity), |entity| {
            world.get::<ChildOf>(*entity).map(ChildOf::parent)
        })
        .any(|above| is_told_to_hide(world, above));

        let mut left = vec![(entity, is_hidden)];

        while let Some((entity, is_hidden)) = left.pop() {
            is_marked_as(world, entity, is_hidden);

            let below: Vec<Entity> = world
                .get::<Children>(entity)
                .into_iter()
                .flatten()
                .copied()
                .collect();

            left.extend(
                below
                    .into_iter()
                    .map(|child| (child, is_hidden || is_told_to_hide(world, child))),
            );
        }
    }
}

#[cfg(test)]
mod tests;
