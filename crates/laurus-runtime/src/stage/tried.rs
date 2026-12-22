use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::Children, world::Mut};
use laurus_render::Emitter;
use laurus_scene::{Id, Known, Registry};

use super::Stage;
use crate::{
    minds::{Minded, minded},
    motion::{ACROSS, ALONG, GoesOnAlone, Graphed, Motion, NUMBER, Value, graphed},
    particles::{tries_out, whose},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Given {
    Number(f32),
    Flag(bool),
    Fired,
}

impl Stage {
    pub fn graph_of(&self, id: &Id) -> Option<Graphed> {
        graphed(&self.game.world, self.shown_of_what_is_edited(id)?)
    }

    pub fn mind_of(&self, id: &Id) -> Option<Minded> {
        minded(&self.game.world, self.shown_of_what_is_edited(id)?)
    }

    fn shown_of_what_is_edited(&self, id: &Id) -> Option<Entity> {
        (self.is_still() || self.plays_what_is_edited())
            .then(|| self.game.world.resource::<Known>().entity(id))
            .flatten()
    }

    pub fn tries(&mut self, of: Option<&Id>, given: &[(String, Given)]) {
        if !self.is_still() {
            return;
        }

        let entity = of.and_then(|id| self.game.world.resource::<Known>().entity(id));
        let was = self.game.world.resource::<GoesOnAlone>().of;

        if let Some(was) = was.filter(|was| Some(*was) != entity) {
            self.puts_back(was);
        }

        self.game.world.resource_mut::<GoesOnAlone>().of = entity;

        if let Some(entity) = entity {
            for (name, given) in given {
                self.gives(entity, name, *given);
            }
        }
    }

    pub fn lets_particles_go<'a>(&mut self, chosen: impl IntoIterator<Item = &'a Id>) {
        let is_still = self.is_still();

        tries_out(
            &mut self.game.world,
            chosen.into_iter().filter(|_| is_still),
        );
    }

    pub fn particles_alive_of(&self, id: &Id) -> Option<u32> {
        let whose = whose(self.game.world.resource::<Known>().entity(id)?);

        self.shown
            .emitters
            .iter()
            .find(|emitter| emitter.whose == whose)
            .map(Emitter::count)
    }

    pub(super) fn lets_the_tried_go_on(&mut self, passed: Duration) {
        self.game.world.resource_mut::<GoesOnAlone>().passed = passed;
    }

    fn gives(&mut self, entity: Entity, name: &str, given: Given) {
        let world = &mut self.game.world;
        let value = world
            .get::<Children>(entity)
            .into_iter()
            .flat_map(|children| children.iter())
            .copied()
            .find(|child| {
                world
                    .get::<Value>(*child)
                    .is_some_and(|value| value.name == name)
            });

        if let Some(value) = value
            && let Some(mut value) = world.get_mut::<Value>(value)
        {
            match given {
                Given::Number(number) if value.is == NUMBER => value.number = number,
                Given::Number(number) => value.set = number != 0.0,
                Given::Flag(set) if value.is == NUMBER => value.number = f32::from(u8::from(set)),
                Given::Flag(set) => value.set = set,
                Given::Fired => value.set = true,
            }

            return;
        }

        if let (Some(mut motion), Given::Number(number)) = (world.get_mut::<Motion>(entity), given)
        {
            match name {
                ALONG => motion.along = number,
                ACROSS => motion.across = number,
                _ => {}
            }
        }
    }

    fn puts_back(&mut self, entity: Entity) {
        let Some(edited) = &self.edited else {
            return;
        };
        let world = &mut self.game.world;
        let ids: BTreeSet<Id> = world
            .get::<Children>(entity)
            .into_iter()
            .flat_map(|children| children.iter())
            .copied()
            .filter(|child| world.get::<Value>(*child).is_some())
            .chain([entity])
            .filter_map(|of| world.get::<Id>(of).cloned())
            .collect();

        let followed = world.resource_scope(|world, registry: Mut<'_, Registry>| {
            edited.written.followed_by(world, &registry, &ids)
        });

        if let Err(error) = followed {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "a motion that was tried is not put back as it is written"
            );
        }
    }
}
