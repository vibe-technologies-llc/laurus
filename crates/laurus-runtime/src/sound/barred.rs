use std::iter;

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::World,
};
use laurus_physics::{Barriers, Body, Cloth, Drawn, Forms, Hearing, Physics, Shard, Solid, Walker};
use laurus_scene::{Model, Standing};

use crate::{motion::Motion, sprites::Followed};

const MOST_LOOKED_THROUGH_FOR_A_SOLID: usize = 64;

#[derive(Default)]
pub struct Barred {
    barriers: Barriers,
    followed: Option<Followed<Model>>,
    changes: u64,
}

fn and_above(world: &World, of: Entity) -> impl Iterator<Item = Entity> {
    iter::successors(Some(of), |below| {
        world.get::<ChildOf>(*below).map(ChildOf::parent)
    })
}

fn is_solid_or_goes_about(world: &World, of: Entity) -> bool {
    let of = world.entity(of);

    of.contains::<Solid>()
        || of.contains::<Body>()
        || of.contains::<Walker>()
        || of.contains::<Motion>()
        || of.contains::<Shard>()
        || of.contains::<Cloth>()
}

fn has_a_solid_below(world: &World, of: Entity) -> bool {
    let mut below = vec![of];
    let mut looked_at = 0;

    while let Some(one) = below.pop() {
        for child in world.get::<Children>(one).into_iter().flatten() {
            if world.get::<Solid>(*child).is_some() {
                return true;
            }

            looked_at += 1;

            if looked_at >= MOST_LOOKED_THROUGH_FOR_A_SOLID {
                return false;
            }

            below.push(*child);
        }
    }

    false
}

fn is_felt(world: &World, of: Entity) -> bool {
    and_above(world, of).any(|one| is_solid_or_goes_about(world, one))
        || has_a_solid_below(world, of)
}

impl Barred {
    pub fn follows(&mut self, world: &mut World) {
        if !self.followed.as_ref().is_some_and(|all| all.is_of(world)) {
            *self = Self {
                followed: Some(Followed::new(world)),
                ..Self::default()
            };
        }

        let Self {
            barriers,
            followed: Some(followed),
            changes,
        } = self
        else {
            return;
        };

        let is = world.resource::<Forms>().changes_of_the_barriers();
        let turned = followed.follow(world, *changes != is);
        let forms = world.resource::<Forms>();

        *changes = is;

        for gone in turned.gone {
            barriers.goes(gone);
        }

        for of in turned.changed {
            let (Some(model), Some(standing)) = (world.get::<Model>(of), world.get::<Standing>(of))
            else {
                continue;
            };

            match forms.barrier_of(&model.file) {
                Some(barrier) => barriers.stands(of, barrier, standing),
                None => barriers.goes(of),
            }
        }

        barriers.settles();
    }

    pub fn heard<R>(
        &self,
        world: &World,
        of: Option<Entity>,
        hears: impl FnOnce(&Hearing<'_>) -> R,
    ) -> R {
        let holds_the_sound = |entity: Entity| {
            self.barriers.is_a_thing_and_no_room(entity)
                && of.is_some_and(|of| and_above(world, of).any(|one| one == entity))
        };
        let is_felt = |entity: Entity| holds_the_sound(entity) || is_felt(world, entity);

        hears(&Hearing {
            physics: world.resource::<Physics>(),
            drawn: Some(Drawn {
                barriers: &self.barriers,
                is_felt: &is_felt,
            }),
            of,
        })
    }
}
