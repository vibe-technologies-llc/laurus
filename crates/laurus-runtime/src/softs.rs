mod lying;

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{With, Without},
    world::World,
};
use laurus_core::span;
use laurus_physics::{Soft, Softened, stays_stiff_beside};
use laurus_render::Pose;
use laurus_scene::{Clock, Id, Model};
use rayon::prelude::*;

pub(crate) use self::lying::{lies_soft, written};
use crate::cloths::Draped;

#[derive(Clone, Copy, Debug, Default, Component)]
pub struct IsShownAsItLies;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
pub struct SaidToBeStiffBeside(&'static str);

pub fn soft_ones_are_shown(world: &mut World) {
    let share = world.resource::<Clock>().share_of_a_step;
    let mut moving = world
        .query_filtered::<(Entity, &Softened), (With<Soft>, With<Model>, Without<IsShownAsItLies>)>(
        );
    let mut lying =
        world.query_filtered::<(Entity, &Softened), (With<Model>, With<IsShownAsItLies>)>();
    let mut left = world.query_filtered::<Entity, (With<IsShownAsItLies>, Without<Softened>)>();

    let stirred: Vec<Entity> = lying
        .iter(world)
        .filter(|(_, softened)| !softened.stays_put())
        .map(|(entity, _)| entity)
        .chain(left.iter(world))
        .collect();

    for entity in stirred {
        world.entity_mut(entity).remove::<IsShownAsItLies>();
    }

    let shown: Vec<(Entity, bool, Draped)> = moving
        .iter(world)
        .collect::<Vec<_>>()
        .into_par_iter()
        .map_init(
            || span("bend what is soft"),
            |_, (entity, softened)| {
                let (at, rows) = softened.shown(share)?;

                let draped = Draped {
                    at,
                    joints: rows.len(),
                    pose: Pose::of(rows),
                };

                Some((entity, softened.stays_put(), draped))
            },
        )
        .flatten()
        .collect();

    for (entity, stays_put, draped) in shown {
        let mut entity = world.entity_mut(entity);

        entity.insert(draped);

        if stays_put {
            entity.insert(IsShownAsItLies);
        }
    }
}

pub fn what_stays_stiff_is_told(world: &mut World) {
    let mut soft = world.query_filtered::<(Entity, Option<&SaidToBeStiffBeside>), With<Soft>>();

    let changed: Vec<(Entity, Option<&'static str>)> = soft
        .iter(world)
        .map(|(entity, said)| (entity, said.map(|said| said.0)))
        .filter_map(|(entity, said)| {
            let beside = stays_stiff_beside(world, entity);

            (beside != said).then_some((entity, beside))
        })
        .collect();

    for (entity, beside) in changed {
        let Some(part) = beside else {
            world.entity_mut(entity).remove::<SaidToBeStiffBeside>();
            continue;
        };

        tracing::warn!(
            entity = world.get::<Id>(entity).map(Id::as_str),
            part,
            "something soft has a part beside it that is stiff, so it stays stiff"
        );
        world.entity_mut(entity).insert(SaidToBeStiffBeside(part));
    }
}

#[cfg(test)]
mod tests;
