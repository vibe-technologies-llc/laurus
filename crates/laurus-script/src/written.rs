use std::{collections::BTreeSet, mem};

use bevy_ecs::{entity::Entity, resource::Resource, world::World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WrittenByAScript {
    pub entity: Entity,
    pub part: &'static str,
    pub field: Option<&'static str>,
}

#[derive(Debug, Default, Resource)]
pub struct WhatScriptsWrote(BTreeSet<WrittenByAScript>);

pub(crate) fn is_noted(world: &mut World, written: WrittenByAScript) {
    if let Some(mut wrote) = world.get_resource_mut::<WhatScriptsWrote>() {
        wrote.0.insert(written);
    }
}

impl WhatScriptsWrote {
    pub fn since_last_asked(world: &mut World) -> BTreeSet<WrittenByAScript> {
        mem::take(&mut world.get_resource_or_init::<Self>().0)
    }

    pub fn is_no_longer_asked(world: &mut World) {
        world.remove_resource::<Self>();
    }
}
