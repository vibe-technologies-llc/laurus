use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{entity::Entity, world::World};
use laurus_physics::Breaks;
use laurus_scene::KnownAs;

use crate::hidden::is_hidden_or_at_rest;

#[derive(Default)]
pub struct Named(BTreeMap<String, Vec<Entity>>);

fn is_there_to_be_watched(world: &World, entity: Entity) -> bool {
    !is_hidden_or_at_rest(world, entity)
        && !world
            .get::<Breaks>(entity)
            .is_some_and(|breaks| breaks.is_broken)
}

impl Named {
    pub fn sought<'a>(world: &World, names: impl IntoIterator<Item = &'a str>) -> Self {
        let sought: BTreeSet<&str> = names.into_iter().filter(|name| !name.is_empty()).collect();
        let mut named: BTreeMap<String, Vec<Entity>> = BTreeMap::new();

        if sought.is_empty() {
            return Self(named);
        }

        let Some(mut all_named) = world.try_query::<(Entity, &KnownAs)>() else {
            return Self(named);
        };

        for (entity, known) in all_named.iter(world) {
            for name in &known.names {
                if sought.contains(name.as_str()) && is_there_to_be_watched(world, entity) {
                    named.entry(name.clone()).or_default().push(entity);
                }
            }
        }

        for known in named.values_mut() {
            known.sort_unstable();
            known.dedup();
        }

        Self(named)
    }

    pub fn known_as(&self, name: &str) -> &[Entity] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }
}
