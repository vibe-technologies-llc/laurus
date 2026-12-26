use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    query::{Has, Without},
    system::{In, Query, Res},
    world::World,
};
use laurus_scene::{FlatShape, Model, Strewn, Terrain, Tilemap};

use crate::{
    breaking::Shard,
    fluids::Fluid,
    form::{Forms, LaidForm},
    hanging::{Hanging, Whereabouts},
    parts::{Body, IsSolid, Solid, SolidByItself, Walker},
    physics::Physics,
    plane::Flattened,
    sorting::{Looks, Sorting},
};

type Solids<'a> = (
    Entity,
    Option<&'a Solid>,
    Option<&'a Model>,
    (
        Option<&'a Terrain>,
        Option<&'a LaidForm>,
        Has<SolidByItself>,
    ),
    Option<&'a Tilemap>,
    Option<&'a FlatShape>,
    Option<&'a Shard>,
    Has<Fluid>,
);
type AsOneThing = (IsSolid, Without<Strewn>);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    WhatStandsStill,
    AllThatIsSolid,
}

fn placed_apart(
    In(takes): In<Takes>,
    forms: Res<'_, Forms>,
    whereabouts: Whereabouts<'_, '_>,
    flattened: Flattened<'_, '_>,
    bodies: Query<'_, '_, (Has<Body>, Has<Walker>)>,
    solids: Query<'_, '_, Solids<'_>, AsOneThing>,
) -> Physics {
    let mut physics = Physics::default();

    physics.is_laid_in(flattened.plane());

    let mut sorting = Sorting {
        physics: &mut physics,
        whereabouts: &whereabouts,
        borne: EntityHashMap::default(),
        to_build: EntityHashSet::default(),
        to_weigh: EntityHashSet::default(),
        to_keep: EntityHashSet::default(),
        held_up: EntityHashSet::default(),
    };
    let moves = |entity: Entity| {
        bodies
            .get(entity)
            .is_ok_and(|(is_a_body, walks)| is_a_body || walks)
    };

    for (entity, solid, model, (terrain, laid, is_by_itself), tilemap, shape, shard, is_a_fluid) in
        &solids
    {
        if takes == Takes::WhatStandsStill && whereabouts.itself_or_above(entity, moves).is_some() {
            continue;
        }

        let looks = Looks {
            model,
            terrain,
            laid,
            is_by_itself,
            tilemap,
            shape,
            shard,
        };

        sorting.built(entity, Solid::said_or_not(solid), is_a_fluid, looks, &forms);
    }

    physics.finds_what_was_placed();
    physics
}

impl Physics {
    pub fn has_placed_nothing(&self) -> bool {
        self.world.bodies.is_empty() && self.world.colliders.is_empty()
    }

    pub fn of_what_stands_still_in(world: &mut World) -> Option<Self> {
        Self::apart_in(world, Takes::WhatStandsStill)
    }

    pub fn of_all_that_is_solid_in(world: &mut World) -> Option<Self> {
        Self::apart_in(world, Takes::AllThatIsSolid)
    }

    fn apart_in(world: &mut World, takes: Takes) -> Option<Self> {
        match world.run_system_cached_with(placed_apart, takes) {
            Ok(physics) => Some(physics),

            Err(failed) => {
                tracing::warn!(%failed, "what is solid could not be looked over");

                None
            }
        }
    }
}
