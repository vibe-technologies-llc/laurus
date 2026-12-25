use std::{collections::BTreeMap, iter};

use laurus_scene::{
    EvenAtRest, Id, Known, Name, Part, Parts, Place, Registry, Scene, Standing, Value, Whole,
    Written,
    ecs::{
        entity::Entity,
        hierarchy::{ChildOf, Children},
        world::{EntityRef, World},
    },
    truly_standing,
};
use laurus_script::{Said, script_keeps};

use crate::{
    brought::{GoesAt, GoesOnceEased},
    error::Result,
    prefabs::PrefabFiles,
    sound::GoesWhenHeard,
    stage::Stage,
};

const MADE: &str = "made";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub written: Written,
    pub hangs_from_the_nameless: bool,
    pub variables: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Nameless {
    pub name: Option<String>,
    pub parts: Vec<&'static str>,
    pub at: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct MadeInTheGame {
    pub id: Id,
    pub nameless: Option<Nameless>,
}

impl Stage {
    fn entity_in_the_game(&self, id: &Id) -> Option<Entity> {
        self.plays_what_is_edited()
            .then(|| self.game.world.resource::<Known>().entity(id))
            .flatten()
    }

    pub fn held_in_the_game(&self, id: &Id) -> Option<Held> {
        let world = &self.game.world;
        let entity = self.entity_in_the_game(id)?;

        let written = Written::of(world, world.resource::<Registry>(), entity)?;
        let variables = script_keeps(world, entity)
            .iter()
            .filter_map(|(name, said)| {
                let value = match said {
                    Said::Entity(named) => Value::Text(world.get::<Id>(*named)?.to_string()),
                    said => said.value()?,
                };

                Some((name.clone(), value))
            })
            .collect();

        Some(Held {
            hangs_from_the_nameless: written.parent.is_none()
                && world.get::<ChildOf>(entity).is_some(),
            written,
            variables,
        })
    }

    pub fn held_by_the_whole(&self) -> Option<Parts> {
        let world = &self.game.world;

        self.plays_what_is_edited()
            .then(|| Scene::whole_of(world, world.resource::<Registry>()))
    }

    pub fn look_for_what_the_game_made(
        &self,
        from: usize,
        most: usize,
        mut each: impl FnMut(MadeInTheGame),
    ) -> Option<usize> {
        let world = &self.game.world;
        let mut all = world.try_query_filtered::<EntityRef<'_>, EvenAtRest>()?;
        let mut looked_at = 0;

        for entity in all.iter(world).skip(from).take(most) {
            looked_at += 1;

            if let Some(made) = self.made_in_the_game(entity) {
                each(made);
            }
        }

        (looked_at == most).then_some(from + most)
    }

    fn made_in_the_game(&self, entity: EntityRef<'_>) -> Option<MadeInTheGame> {
        if let Some(id) = entity.get::<Id>() {
            return (!id.is_inside() && !self.began_with(id)).then(|| MadeInTheGame {
                id: id.clone(),
                nameless: None,
            });
        }

        let world = &self.game.world;
        let hangs_from_what_was_made = entity
            .get::<ChildOf>()
            .and_then(|child| world.get_entity(child.parent()).ok())
            .is_some_and(|parent| match parent.get::<Id>() {
                Some(id) => !self.began_with(id),
                None => is_a_nameless_thing(parent),
            });

        if hangs_from_what_was_made || !is_a_nameless_thing(entity) {
            return None;
        }

        Some(MadeInTheGame {
            id: told_apart_by(entity.id())?,
            nameless: Some(Nameless {
                name: entity.get::<Name>().map(|name| name.0.clone()),
                parts: parts_besides_its_place(world.resource(), entity).collect(),
                at: entity.get::<Place>()?.at,
            }),
        })
    }

    fn made_and_called(&self, id: &Id) -> Option<Entity> {
        let world = &self.game.world;

        self.entity_in_the_game(id).or_else(|| {
            let mut all = world.try_query_filtered::<EntityRef<'_>, EvenAtRest>()?;

            all.iter(world)
                .filter(|entity| is_a_nameless_thing(*entity))
                .map(|entity| entity.id())
                .find(|entity| told_apart_by(*entity).as_ref() == Some(id))
        })
    }

    pub fn copied_out_of_the_game(&self, id: &Id) -> Result<Option<String>> {
        let world = &self.game.world;
        let registry = world.resource::<Registry>();
        let Some(top) = self
            .plays_what_is_edited()
            .then(|| self.made_and_called(id))
            .flatten()
        else {
            return Ok(None);
        };

        let stands = truly_standing(
            top,
            |entity| world.get::<Place>(entity).cloned(),
            |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
        );

        let mut scene = Scene::default();
        let mut reached = vec![(top, None)];

        while let Some((entity, parent)) = reached.pop() {
            let (Ok(held), Some(mut written)) = (
                world.get_entity(entity),
                Written::of(world, registry, entity),
            ) else {
                continue;
            };

            let called = match held.get::<Id>() {
                Some(id) => Some(id.clone()),
                None if is_a_nameless_thing(held) => called_by_what_it_is(world, held, &scene),
                None => None,
            };
            let Some(called) = called else {
                continue;
            };

            if entity == top && held.contains::<ChildOf>() {
                written.put(&Standing::default().place_of(&stands));
            }

            written.parent = parent;
            scene.entities.insert(called.clone(), written);
            reached.extend(
                held.get::<Children>()
                    .into_iter()
                    .flat_map(|children| &**children)
                    .map(|child| (*child, Some(called.clone()))),
            );
        }

        world
            .resource::<PrefabFiles>()
            .copied(&scene, registry)
            .map(Some)
    }
}

fn is_a_nameless_thing(entity: EntityRef<'_>) -> bool {
    let goes_by_itself = entity.contains::<GoesAt>()
        || entity.contains::<GoesOnceEased>()
        || entity.contains::<GoesWhenHeard>();

    entity.contains::<Place>()
        && !entity.contains::<Id>()
        && !entity.contains::<Whole>()
        && !goes_by_itself
}

fn told_apart_by(entity: Entity) -> Option<Id> {
    let (index, generation) = (entity.index_u32(), entity.generation().to_bits());

    Id::new(&format!("nameless-{index}-{generation}"))
}

fn parts_besides_its_place<'a>(
    registry: &'a Registry,
    entity: EntityRef<'a>,
) -> impl Iterator<Item = &'static str> + 'a {
    registry
        .parts()
        .filter(move |part| part.name != Place::NAME && part.is_in(entity))
        .map(|part| part.name)
}

fn called_by_what_it_is(world: &World, entity: EntityRef<'_>, scene: &Scene) -> Option<Id> {
    let like = parts_besides_its_place(world.resource(), entity)
        .find(|part| Id::new(part).is_some())
        .unwrap_or(MADE);

    iter::once(like.to_owned())
        .chain((2_u32..).map(|turn| format!("{like}-{turn}")))
        .map_while(|called| Id::new(&called))
        .find(|id| {
            !scene.entities.contains_key(id) && world.resource::<Known>().entity(id).is_none()
        })
}
