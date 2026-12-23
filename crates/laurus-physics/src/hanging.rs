use std::iter;

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    system::{Query, SystemParam},
    world::World,
};
use laurus_scene::{Place, Standing, truly_standing};

use crate::{
    parts::{Body, Walker},
    vehicles::IsABody,
};

pub trait Hanging {
    fn place(&self, entity: Entity) -> Option<&Place>;
    fn above(&self, entity: Entity) -> Option<Entity>;
    fn below(&self, entity: Entity) -> &[Entity];

    fn all_above(&self, entity: Entity) -> impl Iterator<Item = Entity> {
        iter::successors(self.above(entity), |entity| self.above(*entity))
    }

    fn itself_or_above(&self, entity: Entity, is_it: impl Fn(Entity) -> bool) -> Option<Entity> {
        iter::once(entity)
            .chain(self.all_above(entity))
            .find(|entity| is_it(*entity))
    }

    fn standing(&self, entity: Entity) -> Standing {
        truly_standing(
            entity,
            |entity| self.place(entity).cloned(),
            |entity| self.above(entity),
        )
    }

    fn each_below(&self, top: Entity, mut goes_on_below: impl FnMut(Entity) -> bool) {
        let mut to_see = vec![top];

        while let Some(entity) = to_see.pop() {
            if goes_on_below(entity) {
                to_see.extend(self.below(entity));
            }
        }
    }
}

#[derive(SystemParam)]
pub struct Whereabouts<'w, 's> {
    pub places: Query<'w, 's, &'static Place>,
    above: Query<'w, 's, &'static ChildOf>,
    below: Query<'w, 's, &'static Children>,
}

impl Hanging for Whereabouts<'_, '_> {
    fn place(&self, entity: Entity) -> Option<&Place> {
        self.places.get(entity).ok()
    }

    fn above(&self, entity: Entity) -> Option<Entity> {
        self.above.get(entity).ok().map(ChildOf::parent)
    }

    fn below(&self, entity: Entity) -> &[Entity] {
        self.below.get(entity).map_or(&[], |children| children)
    }
}

impl Hanging for World {
    fn place(&self, entity: Entity) -> Option<&Place> {
        self.get(entity)
    }

    fn above(&self, entity: Entity) -> Option<Entity> {
        self.get(entity).map(ChildOf::parent)
    }

    fn below(&self, entity: Entity) -> &[Entity] {
        self.get::<Children>(entity)
            .map_or(&[], |children| children)
    }
}

impl Whereabouts<'_, '_> {
    pub(crate) fn is_carried_by_none_of(
        &self,
        entity: Entity,
        bodies: &Query<'_, '_, (), IsABody>,
    ) -> bool {
        self.itself_or_above(entity, |one| bodies.contains(one))
            .is_none()
    }
}

pub fn would_be_a_body(world: &World, entity: Entity) -> bool {
    world.get::<Body>(entity).is_some() || world.get::<Walker>(entity).is_some()
}
