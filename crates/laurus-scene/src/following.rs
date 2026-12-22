use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    world::{EntityWorldMut, World},
};

use crate::{
    error::{Error, Result},
    form::Grids,
    id::{Id, Known},
    order::Order,
    registry::Registry,
    scene::{MadeFrom, Name, Parts, Scene, Unknown, Whole},
    standing::Standing,
};

fn follows(
    following: &mut EntityWorldMut<'_>,
    registry: &Registry,
    named: &str,
    (parts, grids): (&Parts, &BTreeMap<String, Grids>),
) -> Result<()> {
    for part in registry.parts() {
        let grids = grids.get(part.name);
        let Some(written) = parts.get(part.name) else {
            if part.is_in(following.as_readonly()) {
                part.take_from(following);
            }

            continue;
        };

        if part.is_as_told(following.as_readonly(), written, grids) {
            continue;
        }

        part.put_as_told(following, written, grids)
            .map_err(|source| Error::Wrong {
                entity: named.to_owned(),
                part: part.name,
                source,
            })?;
    }

    let unknown: Parts = parts
        .iter()
        .filter(|(name, _)| registry.part(name).is_none())
        .map(|(name, table)| (name.clone(), table.clone()))
        .collect();

    if unknown.is_empty() {
        following.remove::<Unknown>();
    } else {
        following.insert(Unknown(unknown));
    }

    Ok(())
}

impl Scene {
    pub fn followed_by(
        &self,
        world: &mut World,
        registry: &Registry,
        changed: &BTreeSet<Id>,
    ) -> Result<()> {
        let known = |world: &World, id: &Id| world.resource::<Known>().entity(id);
        let here: Vec<_> = changed
            .iter()
            .filter_map(|id| Some((id, self.entities.get(id)?)))
            .collect();

        for (id, _) in &here {
            if known(world, id).is_none() {
                world.spawn(((*id).clone(), Standing::default()));
            }
        }

        for (id, written) in here {
            let Some(entity) = known(world, id) else {
                continue;
            };
            let parent = written
                .parent
                .as_ref()
                .and_then(|parent| known(world, parent));
            let mut following = world.entity_mut(entity);

            follows(
                &mut following,
                registry,
                id.as_str(),
                (&written.parts, &written.grids),
            )?;

            match &written.name {
                Some(name) => following.insert(Name(name.clone())),
                None => following.remove::<Name>(),
            };

            match &written.order {
                Some(order) => following.insert(Order(order.clone())),
                None => following.remove::<Order>(),
            };

            match &written.from {
                Some(from) => following.insert(MadeFrom(from.clone())),
                None => following.remove::<MadeFrom>(),
            };

            let hangs_from = following.get::<ChildOf>().map(ChildOf::parent);

            if hangs_from != parent {
                match parent {
                    Some(parent) => following.insert(ChildOf(parent)),
                    None => following.remove::<ChildOf>(),
                };
            }
        }

        for id in changed {
            if !self.entities.contains_key(id)
                && let Some(entity) = known(world, id)
            {
                world.despawn(entity);
            }
        }

        Ok(())
    }

    pub fn whole_followed_by(&self, world: &mut World, registry: &Registry) -> Result<()> {
        let mut wholes = world.query_filtered::<Entity, With<Whole>>();

        let whole = wholes.iter(world).next();
        let said = (&self.whole, &BTreeMap::new());

        match whole {
            Some(whole) => follows(&mut world.entity_mut(whole), registry, "scene", said),
            None => follows(&mut world.spawn(Whole), registry, "scene", said),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{
        change_detection::DetectChanges,
        hierarchy::ChildOf,
        schedule::Schedule,
        world::{Ref, World},
    };

    use crate::{
        Clock, Id, Known, Lamp, Model, Name, Place, Registry, Scene, Sky, Standing, Whole, Written,
        everything_stands,
    };

    fn id(text: &str) -> Id {
        Id::new(text).expect("an id")
    }

    fn at(x: f64) -> Place {
        Place {
            at: [x, 0.0, 0.0],
            ..Place::default()
        }
    }

    fn standing(world: &mut World, of: &str) -> Option<f64> {
        let mut schedule = Schedule::default();

        schedule.add_systems(everything_stands);
        schedule.run(world);

        let entity = world.resource::<Known>().entity(&id(of))?;

        Some(world.get::<Standing>(entity)?.at.x)
    }

    #[test]
    fn a_world_follows_what_is_changed_in_its_scene_and_back_again() {
        let registry = Registry::default();
        let mut world = World::new();

        world.init_resource::<Known>();
        world.init_resource::<Clock>();

        let before = Scene {
            entities: [
                (id("post"), Written::default().with(&at(1.0))),
                (
                    id("lamp"),
                    Written {
                        name: Some("a lamp".to_owned()),
                        parent: Some(id("post")),
                        ..Written::default().with(&at(1.0)).with(&Lamp::default())
                    },
                ),
            ]
            .into(),
            ..Scene::default()
        };

        before.spawned(&mut world, &registry).expect("a world");

        assert_eq!(standing(&mut world, "lamp"), Some(2.0));

        let mut after = before.clone();

        after.entities.remove(&id("post"));
        after.entities.insert(
            id("wall"),
            Written::default().with(&at(5.0)).with(&Model::default()),
        );
        after.entities.insert(
            id("lamp"),
            Written {
                parent: Some(id("wall")),
                order: Some(id("b")),
                ..Written::default().with(&at(1.0))
            },
        );
        after.whole.insert(
            "sky".to_owned(),
            [("lux".to_owned(), 5.0.into())].into_iter().collect(),
        );

        let changed = ["post", "lamp", "wall"].map(id).into();

        after
            .followed_by(&mut world, &registry, &changed)
            .expect("it follows");
        after
            .whole_followed_by(&mut world, &registry)
            .expect("it follows");

        let lamp = world.resource::<Known>().entity(&id("lamp")).expect("it");
        let mut skies = world.query::<(&Whole, &Sky)>();

        assert_eq!(standing(&mut world, "lamp"), Some(6.0));
        assert_eq!(standing(&mut world, "post"), None);
        assert!(world.get::<Lamp>(lamp).is_none() && world.get::<Name>(lamp).is_none());
        assert_eq!(skies.single(&world).expect("a sky").1.lux, 5.0);
        assert_eq!(Scene::of(&mut world, &registry), after);

        world.clear_trackers();
        after
            .followed_by(&mut world, &registry, &changed)
            .expect("it follows");

        let is_touched = world
            .entity(lamp)
            .get_ref::<Place>()
            .is_some_and(|place: Ref<'_, Place>| place.is_changed());

        assert!(!is_touched);

        before
            .followed_by(&mut world, &registry, &changed)
            .expect("it follows");
        before
            .whole_followed_by(&mut world, &registry)
            .expect("it follows");

        let post = world.resource::<Known>().entity(&id("post"));

        assert_eq!(world.get::<ChildOf>(lamp).map(ChildOf::parent), post);
        assert_eq!(standing(&mut world, "lamp"), Some(2.0));
        assert_eq!(Scene::of(&mut world, &registry), before);
    }
}
