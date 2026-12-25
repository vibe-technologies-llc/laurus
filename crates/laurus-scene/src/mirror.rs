use std::sync::Arc;

use bevy_ecs::{
    archetype::ArchetypeId,
    change_detection::Tick,
    component::Component,
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    query::{Changed, Or, With},
    world::{Mut, World},
};

use crate::{
    at_rest::EvenAtRest,
    id::Id,
    order::Order,
    parts::Place,
    registry::Registry,
    scene::{MadeFrom, Name, Parts, Scene, Written},
    spelt::Spelt,
};

#[derive(Clone, Debug)]
pub struct Mirrored {
    pub id: Id,
    pub number: u32,
    pub written: Arc<Written>,
    pub place: Option<Place>,
    moved_last: u64,
    archetype: ArchetypeId,
}

#[derive(Debug, Default)]
pub struct Stirred {
    pub whole: bool,
    pub changed: Vec<Entity>,
    pub gone: Vec<(Entity, Mirrored)>,
}

#[derive(Debug, Default)]
pub struct Mirror {
    since: Option<Tick>,
    whole: Parts,
    held: EntityHashMap<Mirrored>,
    numbers_given: u32,
    times: u64,
}

type WrittenBesideItsParts = Or<(
    Changed<Id>,
    Changed<Name>,
    Changed<ChildOf>,
    Changed<Order>,
    Changed<MadeFrom>,
    Changed<Spelt>,
)>;

fn every_with_an_id(world: &World) -> Vec<(Entity, ArchetypeId)> {
    let Some(id) = world.components().component_id::<Id>() else {
        return Vec::new();
    };

    world
        .archetypes()
        .iter()
        .filter(|archetype| archetype.contains(id))
        .flat_map(|archetype| {
            archetype
                .entities()
                .iter()
                .map(|entity| (entity.id(), archetype.id()))
        })
        .collect()
}

pub(crate) fn stirred_among<T: Component>(world: &mut World, stirred: &mut EntityHashSet) {
    let mut changed = world.query_filtered::<Entity, (Changed<T>, With<Id>, EvenAtRest)>();

    stirred.extend(changed.iter(world));
}

fn stirred_since(world: &mut World, registry: &Registry, since: Tick) -> EntityHashSet {
    world.last_change_tick_scope(since, |world| {
        let mut stirred = EntityHashSet::new();
        let mut beside =
            world.query_filtered::<Entity, (WrittenBesideItsParts, With<Id>, EvenAtRest)>();

        stirred.extend(beside.iter(world));

        for part in registry.parts() {
            part.stirred(world, &mut stirred);
        }

        stirred
    })
}

impl Mirror {
    pub const fn whole(&self) -> &Parts {
        &self.whole
    }

    pub fn is_moving(&self, held: &Mirrored) -> bool {
        held.moved_last == self.times
    }

    pub fn of(&self, entity: Entity) -> Option<&Mirrored> {
        self.held.get(&entity)
    }

    pub fn entities(&self) -> impl Iterator<Item = Entity> {
        self.held.keys().copied()
    }

    pub fn follows(&mut self, world: &mut World) -> Stirred {
        world.resource_scope(|world, registry: Mut<'_, Registry>| self.follows_by(world, &registry))
    }

    pub fn follows_by(&mut self, world: &mut World, registry: &Registry) -> Stirred {
        let now = world.change_tick();
        let touched = self
            .since
            .map(|since| stirred_since(world, registry, since))
            .unwrap_or_default();
        let whole = Scene::whole_of(world, registry);
        let there = every_with_an_id(world);

        let mut stirred = Stirred {
            whole: self.since.is_none() || whole != self.whole,
            ..Stirred::default()
        };

        world.increment_change_tick();
        self.since = Some(now);
        self.times += 1;
        self.whole = whole;

        if self.held.len() > there.len() || there.iter().any(|(it, _)| !self.held.contains_key(it))
        {
            let still_there: EntityHashSet = there.iter().map(|(entity, _)| *entity).collect();

            stirred.gone.extend(
                self.held
                    .extract_if(|entity, _| !still_there.contains(entity)),
            );
        }

        let mut named_anew = Vec::new();

        for (entity, archetype) in there {
            let is_as_it_was = self
                .held
                .get(&entity)
                .is_some_and(|held| held.archetype == archetype)
                && !touched.contains(&entity);

            if !is_as_it_was && self.looks_at(entity, world, registry, &mut stirred) {
                named_anew.push(entity);
            }
        }

        let below: EntityHashSet = named_anew
            .iter()
            .filter_map(|entity| world.get::<Children>(*entity))
            .flatten()
            .copied()
            .filter(|child| self.held.contains_key(child) && !stirred.changed.contains(child))
            .collect();

        for entity in below {
            self.looks_at(entity, world, registry, &mut stirred);
        }

        stirred
    }

    fn looks_at(
        &mut self,
        entity: Entity,
        world: &World,
        registry: &Registry,
        stirred: &mut Stirred,
    ) -> bool {
        let (Some(written), Ok(there)) = (
            Written::to_be_told(world, registry, entity),
            world.get_entity(entity),
        ) else {
            return false;
        };
        let Some(id) = there.get::<Id>().cloned() else {
            return false;
        };

        let archetype = there.archetype().id();
        let was = self.held.remove(&entity);

        let (was, gone) = match was {
            Some(was) if was.id == id => (Some(was), None),
            other => (None, other),
        };
        let is_named_anew = was.is_none();
        let number = was.as_ref().map_or_else(
            || {
                self.numbers_given = self.numbers_given.wrapping_add(1);
                self.numbers_given
            },
            |was| was.number,
        );
        let place = there.get::<Place>().cloned();
        let moved_last = was.as_ref().map_or(0, |was| match (&was.place, &place) {
            (Some(before), Some(now)) if now.is_seen_to_differ_from(before) => self.times,
            _ => was.moved_last,
        });
        let as_it_was = was.map(|was| was.written).filter(|was| **was == written);

        if as_it_was.is_none() {
            stirred.changed.push(entity);
        }

        stirred.gone.extend(gone.map(|gone| (entity, gone)));
        self.held.insert(
            entity,
            Mirrored {
                id,
                number,
                written: as_it_was.unwrap_or_else(|| Arc::new(written)),
                place,
                moved_last,
                archetype,
            },
        );

        is_named_anew
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{hierarchy::ChildOf, world::World};

    use super::Mirror;
    use crate::{
        id::{Id, Known},
        order::Order,
        parts::{Lamp, Place, Sky},
        registry::Registry,
        scene::{Scene, Whole, Written},
    };

    const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
haze = 4.0

[entities.gate]
place.at = [1.0, 2.0, 3.0]

[entities.lamp]
parent = "gate"
lamp.lumens = 70.0

[entities.hill]
place = {}
"#;

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    fn begun() -> World {
        let registry = Registry::default();
        let mut world = World::new();

        world.init_resource::<Known>();
        Scene::read(SCENE, &registry)
            .and_then(|scene| scene.spawned(&mut world, &registry))
            .expect("a scene");
        world.insert_resource(registry);
        world
    }

    fn is_as_the_world(mirror: &Mirror, world: &mut World) {
        let registry = Registry::default();
        let scene = Scene::of(world, &registry);

        let mirrored: std::collections::BTreeMap<Id, Written> = mirror
            .entities()
            .filter_map(|entity| mirror.of(entity))
            .map(|held| (held.id.clone(), Written::clone(&held.written)))
            .collect();

        assert_eq!(mirrored, scene.entities);
        assert_eq!(*mirror.whole(), scene.whole);
    }

    #[test]
    fn a_mirror_holds_the_world_and_says_only_what_stirred_in_it() {
        let mut world = begun();
        let mut mirror = Mirror::default();
        let [gate, lamp, hill] =
            ["gate", "lamp", "hill"].map(|text| world.resource::<Known>().entity(&id(text)));

        let [gate, lamp, hill] = [gate, lamp, hill].map(|entity| entity.expect("it"));

        let first = mirror.follows(&mut world);

        assert!(first.whole && first.gone.is_empty());
        assert_eq!(first.changed.len(), 3);

        is_as_the_world(&mirror, &mut world);

        let nothing = mirror.follows(&mut world);

        assert!(!nothing.whole && nothing.changed.is_empty() && nothing.gone.is_empty());

        world.get_mut::<Place>(gate).expect("a place").at[0] = 9.0;
        world.clear_trackers();

        assert_eq!(mirror.follows(&mut world).changed, [gate]);

        is_as_the_world(&mirror, &mut world);

        world.entity_mut(lamp).remove::<Lamp>();
        world.clear_trackers();

        assert_eq!(mirror.follows(&mut world).changed, [lamp]);
        assert!(!mirror.is_moving(mirror.of(gate).expect("mirrored")));

        world.entity_mut(lamp).insert(Order(id("b")));

        assert_eq!(mirror.follows(&mut world).changed, [lamp]);

        is_as_the_world(&mirror, &mut world);

        world
            .entity_mut(lamp)
            .get_mut::<Order>()
            .expect("an order")
            .0 = id("c");

        assert_eq!(mirror.follows(&mut world).changed, [lamp]);

        world.entity_mut(lamp).remove::<Order>();

        assert_eq!(mirror.follows(&mut world).changed, [lamp]);

        is_as_the_world(&mirror, &mut world);

        world.entity_mut(lamp).insert(ChildOf(hill));

        assert_eq!(mirror.follows(&mut world).changed, [lamp]);

        is_as_the_world(&mirror, &mut world);

        world
            .query_filtered::<&mut Sky, bevy_ecs::query::With<Whole>>()
            .single_mut(&mut world)
            .expect("a sky")
            .haze = 2.0;

        assert!(mirror.follows(&mut world).whole);

        is_as_the_world(&mirror, &mut world);
    }

    #[test]
    fn what_is_gone_and_comes_again_by_the_same_id_is_another() {
        let mut world = begun();
        let mut mirror = Mirror::default();

        let hill = world.resource::<Known>().entity(&id("hill")).expect("it");

        mirror.follows(&mut world);

        let was = mirror.of(hill).expect("mirrored").number;

        world.despawn(hill);

        let again = world.spawn((id("hill"), Place::default())).id();
        let stirred = mirror.follows(&mut world);

        assert_eq!(stirred.gone.len(), 1);
        assert_eq!(stirred.gone[0].1.number, was);
        assert_eq!(stirred.changed, [again]);
        assert_ne!(mirror.of(again).expect("mirrored").number, was);

        let gate = world.resource::<Known>().entity(&id("gate")).expect("it");
        let gate_was = mirror.of(gate).expect("mirrored").number;

        world.entity_mut(gate).insert(id("door"));

        let stirred = mirror.follows(&mut world);

        assert_eq!(stirred.gone.len(), 1);
        assert_eq!(stirred.gone[0].1.number, gate_was);
        assert!(stirred.changed.contains(&gate));

        is_as_the_world(&mirror, &mut world);
    }
}
