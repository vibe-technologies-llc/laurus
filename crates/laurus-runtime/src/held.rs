use std::collections::BTreeMap;

use laurus_scene::{
    Id, Known, Parts, Place, Registry, Scene, Standing, Value, Written,
    ecs::{
        entity::Entity,
        hierarchy::{ChildOf, Children},
    },
    truly_standing,
};
use laurus_script::{Said, script_keeps};

use crate::{error::Result, prefabs::PrefabFiles, stage::Stage};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held {
    pub written: Written,
    pub hangs_from_the_nameless: bool,
    pub variables: BTreeMap<String, Value>,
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
        mut each: impl FnMut(&Id),
    ) -> Option<usize> {
        let world = &self.game.world;
        let mut named = world.try_query::<&Id>()?;
        let mut looked_at = 0;

        for id in named.iter(world).skip(from).take(most) {
            looked_at += 1;

            if !id.is_inside() && !self.began_with(id) {
                each(id);
            }
        }

        (looked_at == most).then_some(from + most)
    }

    pub fn copied_out_of_the_game(&self, id: &Id) -> Result<Option<String>> {
        let world = &self.game.world;
        let registry = world.resource::<Registry>();
        let Some(top) = self.entity_in_the_game(id) else {
            return Ok(None);
        };

        let mut scene = Scene::default();
        let mut reached = vec![top];

        while let Some(entity) = reached.pop() {
            let (Some(id), Some(written)) = (
                world.get::<Id>(entity),
                Written::of(world, registry, entity),
            ) else {
                continue;
            };

            scene.entities.insert(id.clone(), written);
            reached.extend(
                world
                    .get::<Children>(entity)
                    .into_iter()
                    .flat_map(|children| children.iter()),
            );
        }

        let stands = truly_standing(
            top,
            |entity| world.get::<Place>(entity).cloned(),
            |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
        );

        if let Some(written) = scene.entities.get_mut(id)
            && world.get::<ChildOf>(top).is_some()
        {
            written.parent = None;
            written.put(&Standing::default().place_of(&stands));
        }

        world
            .resource::<PrefabFiles>()
            .copied(&scene, registry)
            .map(Some)
    }
}
