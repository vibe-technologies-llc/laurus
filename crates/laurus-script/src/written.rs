use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::Children,
    resource::Resource,
    world::{Mut, World},
};
use laurus_scene::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WrittenByAScript {
    pub entity: Entity,
    pub part: &'static str,
    pub field: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    Made(Entity),
    TookAway(Id),
    HungElsewhere(Entity),
    Named(Entity),
}

#[derive(Debug, Default, Resource)]
pub struct WhatScriptsWrote {
    fields: BTreeSet<WrittenByAScript>,
    deeds: Vec<Deed>,
    made_by_the_host: BTreeMap<Id, f64>,
}

fn asked(world: &mut World) -> Option<Mut<'_, WhatScriptsWrote>> {
    world.get_resource_mut()
}

pub(crate) fn is_noted(world: &mut World, written: WrittenByAScript) {
    if let Some(mut wrote) = asked(world) {
        wrote.fields.insert(written);
    }
}

pub fn a_script_wrote(
    world: &mut World,
    entity: Entity,
    part: &'static str,
    fields: &[&'static str],
) {
    if let Some(mut wrote) = asked(world) {
        wrote
            .fields
            .extend(fields.iter().map(|field| WrittenByAScript {
                entity,
                part,
                field: Some(field),
            }));
    }
}

pub fn a_script_put(world: &mut World, entity: Entity, part: &'static str) {
    is_noted(
        world,
        WrittenByAScript {
            entity,
            part,
            field: None,
        },
    );
}

pub fn a_script_did(world: &mut World, deed: Deed) {
    if let Some(mut wrote) = asked(world) {
        wrote.deeds.push(deed);
    }
}

pub(crate) fn is_made_by_the_host_already(world: &mut World, id: &Id) -> bool {
    asked(world).is_some_and(|mut wrote| wrote.made_by_the_host.remove(id).is_some())
}

pub fn a_script_takes_away(world: &mut World, entity: Entity) -> bool {
    if world.contains_resource::<WhatScriptsWrote>() {
        let mut left = vec![entity];

        while let Some(entity) = left.pop() {
            left.extend(world.get::<Children>(entity).into_iter().flatten());

            if let Some(id) = world.get::<Id>(entity).cloned() {
                a_script_did(world, Deed::TookAway(id));
            }
        }
    }

    world.despawn(entity)
}

impl WhatScriptsWrote {
    pub fn is_asked(world: &mut World) {
        world.init_resource::<Self>();
    }

    pub fn since_last_asked(world: &mut World) -> BTreeSet<WrittenByAScript> {
        asked(world)
            .map(|mut wrote| mem::take(&mut wrote.fields))
            .unwrap_or_default()
    }

    pub fn done_since_last_asked(world: &mut World) -> Vec<Deed> {
        asked(world)
            .map(|mut wrote| mem::take(&mut wrote.deeds))
            .unwrap_or_default()
    }

    pub fn the_host_made(world: &mut World, id: Id, at: f64) {
        if let Some(mut wrote) = asked(world) {
            wrote.made_by_the_host.insert(id, at);
        }
    }

    pub fn keeps_what_the_host_made(world: &mut World, mut keeps: impl FnMut(&mut f64) -> bool) {
        if let Some(mut wrote) = asked(world) {
            wrote.made_by_the_host.retain(|_, at| keeps(at));
        }
    }

    pub fn is_no_longer_asked(world: &mut World) {
        world.remove_resource::<Self>();
    }
}
