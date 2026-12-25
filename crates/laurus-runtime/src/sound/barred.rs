use std::iter;

use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::{ChildOf, Children},
    world::{EntityRef, World},
};
use laurus_physics::{
    Barriers, Body, Cloth, Drawn, Forms, Hearing, Physics, Shard, Soft, Solid, SolidByItself,
    Walker,
};
use laurus_scene::{Model, Standing};

use crate::{
    motion::{Motion, Posture, Rigs},
    sprites::Followed,
};

const MOST_LOOKED_THROUGH_FOR_A_SOLID: usize = 64;

#[derive(Default)]
pub struct Barred {
    barriers: Barriers,
    followed: Option<Followed<Model>>,
    swinging: EntityHashSet,
    changes: u64,
}

fn and_above(world: &World, of: Entity) -> impl Iterator<Item = Entity> {
    iter::successors(Some(of), |below| {
        world.get::<ChildOf>(*below).map(ChildOf::parent)
    })
}

fn is_solid(of: EntityRef<'_>) -> bool {
    of.contains::<Solid>() || of.contains::<SolidByItself>()
}

fn is_solid_or_goes_about(world: &World, of: Entity) -> bool {
    let of = world.entity(of);

    is_solid(of)
        || of.contains::<Body>()
        || of.contains::<Walker>()
        || of.contains::<Shard>()
        || of.contains::<Cloth>()
        || of.contains::<Soft>()
}

fn is_worn_by_a_figure(world: &World, of: Entity) -> bool {
    and_above(world, of).skip(1).any(|above| {
        let is_no_wall =
            |model: &Model| world.resource::<Forms>().barrier_of(&model.file).is_none();

        world.get::<Motion>(above).is_some() && world.get::<Model>(above).is_none_or(is_no_wall)
    })
}

fn has_a_solid_below(world: &World, of: Entity) -> bool {
    let mut below = vec![of];
    let mut looked_at = 0;

    while let Some(one) = below.pop() {
        for child in world.get::<Children>(one).into_iter().flatten() {
            if is_solid(world.entity(*child)) {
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
        || is_worn_by_a_figure(world, of)
        || has_a_solid_below(world, of)
}

pub fn is_passed_by<'a>(
    world: &'a World,
    barriers: &'a Barriers,
    of: Option<Entity>,
) -> impl Fn(Entity) -> bool + Sync + 'a {
    move |entity| {
        let holds_it = || {
            barriers.is_a_thing_and_no_room(entity)
                && of.is_some_and(|of| and_above(world, of).any(|one| one == entity))
        };

        holds_it() || is_felt(world, entity)
    }
}

fn swings(barriers: &mut Barriers, world: &World, of: Entity) {
    let posture = world.get::<Posture>(of).filter(|posture| {
        world.get::<Model>(of).is_some_and(|model| {
            world
                .resource::<Rigs>()
                .of(&model.file)
                .is_some_and(|rig| posture.is_of(&model.file, &rig))
        })
    });

    barriers.hangs(of, |joint| posture?.joint(joint).copied());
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
            swinging,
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
            swinging.remove(&gone);
        }

        for of in turned.changed {
            let (Some(model), Some(standing)) = (world.get::<Model>(of), world.get::<Standing>(of))
            else {
                continue;
            };

            let barrier = forms.barrier_of(&model.file);

            match barrier {
                Some(barrier) => barriers.stands(of, barrier, standing),
                None => barriers.goes(of),
            }

            if barrier.is_some_and(|barrier| barrier.moves()) {
                swinging.insert(of);
            } else {
                swinging.remove(&of);
            }
        }

        for of in &*swinging {
            swings(barriers, world, *of);
        }

        barriers.settles();
    }

    pub fn heard<R>(
        &self,
        world: &World,
        of: Option<Entity>,
        hears: impl FnOnce(&Hearing<'_>) -> R,
    ) -> R {
        let is_felt = is_passed_by(world, &self.barriers, of);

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
