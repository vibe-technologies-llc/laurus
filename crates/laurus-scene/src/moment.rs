use std::collections::HashSet;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    query::{QueryData, ReadOnlyQueryData, With},
    world::World,
};

use crate::{
    at_rest::EvenAtRest,
    id::Id,
    order::Order,
    registry::{Copies, Registry},
    scene::{MadeFrom, Name, Parts, Scene, Unknown, Written},
};

pub struct Moment {
    whole: Parts,
    ids: Vec<(Entity, Id)>,
    names: Vec<(Entity, Name)>,
    from: Vec<(Entity, MadeFrom)>,
    parents: Vec<(Entity, Entity)>,
    orders: Vec<(Entity, Order)>,
    unknown: Vec<(Entity, Unknown)>,
    parts: Vec<(&'static str, Copies)>,
}

pub struct Remembered {
    whole: Parts,
    ids: EntityHashMap<Id>,
    entities: EntityHashMap<Written>,
}

pub fn of_every<D: ReadOnlyQueryData, T>(
    world: &mut World,
    copied: impl Fn(<D as QueryData>::Item<'_, '_>) -> T,
) -> Vec<(Entity, T)> {
    let mut every = world.query_filtered::<(Entity, D), (With<Id>, EvenAtRest)>();

    every
        .iter(world)
        .map(|(entity, held)| (entity, copied(held)))
        .collect()
}

fn gives<T>(
    entities: &mut EntityHashMap<Written>,
    held: Vec<(Entity, T)>,
    given: impl Fn(&mut Written, T),
) {
    for (entity, held) in held {
        if let Some(written) = entities.get_mut(&entity) {
            given(written, held);
        }
    }
}

impl Moment {
    pub fn of(world: &mut World, registry: &Registry) -> Self {
        Self {
            whole: Scene::whole_of(world, registry),
            ids: of_every::<&Id, _>(world, Clone::clone),
            names: of_every::<&Name, _>(world, Clone::clone),
            from: of_every::<&MadeFrom, _>(world, Clone::clone),
            parents: of_every::<&ChildOf, _>(world, ChildOf::parent),
            orders: of_every::<&Order, _>(world, Clone::clone),
            unknown: of_every::<&Unknown, _>(world, Clone::clone),
            parts: registry
                .parts()
                .map(|part| (part.name, part.copied(world)))
                .collect(),
        }
    }

    pub fn remembered(self) -> Remembered {
        let ids: EntityHashMap<Id> = self.ids.into_iter().collect();
        let mut entities: EntityHashMap<Written> = ids
            .keys()
            .map(|entity| (*entity, Written::default()))
            .collect();

        gives(&mut entities, self.names, |written, Name(name)| {
            written.name = Some(name);
        });
        gives(&mut entities, self.from, |written, MadeFrom(from)| {
            written.from = Some(from);
        });
        gives(&mut entities, self.parents, |written, parent| {
            written.parent = ids.get(&parent).cloned();
        });
        gives(&mut entities, self.orders, |written, Order(order)| {
            written.order = Some(order);
        });

        for (name, copies) in self.parts {
            gives(&mut entities, copies(), |written, table| {
                written.parts.insert(name.to_owned(), table);
            });
        }

        gives(&mut entities, self.unknown, |written, Unknown(parts)| {
            written.parts.extend(parts);
        });

        Remembered {
            whole: self.whole,
            ids,
            entities,
        }
    }
}

impl Remembered {
    pub fn id(&self, entity: Entity) -> Option<Id> {
        self.ids.get(&entity).cloned()
    }

    fn scene_of(&self, entities: impl Iterator<Item = (Entity, Written)>) -> Scene {
        Scene {
            whole: self.whole.clone(),
            entities: entities
                .filter_map(|(entity, written)| Some((self.id(entity)?, written)))
                .collect(),
            ..Scene::default()
        }
    }

    pub fn take_those(&mut self, among: &HashSet<Entity>) -> Scene {
        let taken: Vec<(Entity, Written)> = among
            .iter()
            .filter_map(|entity| Some((*entity, self.entities.remove(entity)?)))
            .collect();

        self.scene_of(taken.into_iter())
    }

    pub fn take_the_rest(&mut self) -> Scene {
        let taken = std::mem::take(&mut self.entities);

        self.scene_of(taken.into_iter())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use bevy_ecs::world::World;

    use super::Moment;
    use crate::{
        id::{Id, Known},
        parts::{Lamp, Place, Sky},
        registry::Registry,
        scene::{Scene, Written},
    };

    const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
haze = 4.0

[entities.gate]
name = "the gate"
place.at = [1.0, 2.0, 3.0]

[entities.lamp]
parent = "gate"
order = "b"
lamp.lumens = 70.0
charm = { holds = "luck" }

[entities.hill]
from = "hill.toml"
"#;

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    #[test]
    fn a_moment_is_written_as_the_world_was_then_whatever_became_of_it_since() {
        let registry = Registry::default();
        let mut world = World::new();

        world.init_resource::<Known>();
        Scene::read(SCENE, &registry)
            .and_then(|scene| scene.spawned(&mut world, &registry))
            .expect("a scene");

        let then = Scene::of(&mut world, &registry);
        let moment = Moment::of(&mut world, &registry);
        let [gate, lamp] =
            ["gate", "lamp"].map(|text| world.resource::<Known>().entity(&id(text)).expect("it"));

        world.get_mut::<Place>(gate).expect("a place").at = [9.0; 3];
        world.despawn(lamp);

        let mut remembered = moment.remembered();

        assert_eq!(remembered.id(lamp), Some(id("lamp")));

        let lit = remembered.take_those(&HashSet::from([lamp]));
        let rest = remembered.take_the_rest();

        assert!(lit.part::<Sky>().is_some());
        assert!(
            lit.entities
                .values()
                .all(|written| written.part::<Lamp>().is_some())
        );
        assert_eq!(remembered.take_the_rest().entities.len(), 0);

        let together: Vec<(Id, Written)> = lit.entities.into_iter().chain(rest.entities).collect();

        assert_eq!(
            Scene {
                whole: rest.whole,
                entities: together.into_iter().collect(),
                ..Scene::default()
            },
            then
        );
    }
}
