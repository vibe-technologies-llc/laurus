pub(crate) mod marks;
mod pictured;
#[cfg(test)]
pub(crate) mod tests;

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    query::Without,
    world::World as Entities,
};
use glam::{DVec3, Vec3};
use laurus_asset::Role;
use laurus_physics::{Body, Soft, Walker};
use laurus_render::{Decal as Laid, FallsOn, Leaning, Look, Strengths};
use laurus_scene::{Decal, FlatShape, Id, Model, Sprite, Standing, Terrain, Tilemap};

pub use self::{
    marks::{
        Fading, VERBS, facing_out, is_left_to_fade, marks_go, number_left_as, unused_by_a_mark,
    },
    pictured::PicturesOfDecals,
};
use crate::{films::Video, hidden::OutOfSight, meanings::as_meant, pictured::Pictured};

const DEGREES_IT_FADES_OVER_AS_IT_LEANS: f32 = 15.0;
const DEEPEST_LOOKED: usize = 64;

pub fn pictures_of_a_decal(decal: &Decal) -> [Pictured<&str>; 3] {
    [
        Pictured::alone(&decal.picture, Role::Colour),
        Pictured::alone(&decal.relief, Role::Normal),
        Pictured::alone(&decal.finish, Role::RoughnessAndMetalness).over(&decal.relief, 1.0, 1.0),
    ]
}

pub fn reach_of_a_decal(decal: &Decal) -> [Vec3; 2] {
    let half = DVec3::from(decal.size).as_vec3() * 0.5;

    [-half, half]
}

fn is_drawn(world: &Entities, entity: Entity) -> bool {
    world.get_entity(entity).is_ok_and(|entity| {
        entity.contains::<Model>()
            || entity.contains::<Terrain>()
            || entity.contains::<Video>()
            || entity.contains::<Sprite>()
            || entity.contains::<Tilemap>()
            || entity.contains::<FlatShape>()
    })
}

fn all_above(world: &Entities, entity: Entity) -> impl Iterator<Item = Entity> {
    std::iter::successors(Some(entity), |at| {
        world.get::<ChildOf>(*at).map(ChildOf::parent)
    })
    .skip(1)
    .take(DEEPEST_LOOKED)
}

fn drawn_at_or_below(world: &Entities, entity: Entity) -> Option<Entity> {
    let mut left = vec![(entity, 0)];

    while let Some((at, deep)) = left.pop() {
        if is_drawn(world, at) {
            return Some(at);
        }

        if deep < DEEPEST_LOOKED
            && let Some(children) = world.get::<Children>(at)
        {
            left.extend(children.iter().rev().map(|child| (*child, deep + 1)));
        }
    }

    None
}

fn is_carried(world: &Entities, entity: Entity) -> bool {
    all_above(world, entity).any(|above| {
        world.get_entity(above).is_ok_and(|above| {
            above.contains::<Body>() || above.contains::<Walker>() || above.contains::<Soft>()
        })
    })
}

fn falls_on(world: &Entities, entity: Entity, decal: &Decal) -> FallsOn {
    let hangs_from = all_above(world, entity)
        .find(|above| is_drawn(world, *above))
        .map(|above| above.index_u32());

    if decal.falls_on_its_parent_alone() {
        hangs_from.map_or(FallsOn::Everything, FallsOn::OneThing)
    } else if decal.falls_on_scenery() && (hangs_from.is_some() || !is_carried(world, entity)) {
        FallsOn::Scenery { and: hangs_from }
    } else {
        FallsOn::Everything
    }
}

fn laid(decal: &Decal, shows: f32, standing: &Standing, look: Look, falls_on: FallsOn) -> Laid {
    let scale = standing.scale();
    let [red, green, blue] = decal.tint;
    let is_said_by_a_picture = !decal.finish.is_empty();

    Laid {
        at: standing.at,
        turned: standing.turned * (1.0 / scale),
        half: DVec3::from(decal.size).as_vec3() * (0.5 * scale),
        look,
        colour: [red, green, blue, shows],
        strengths: Strengths {
            colour: decal.colour_shows,
            relief: decal.relief_shows,
            roughness: decal.rough_shows,
            metalness: decal.metal_shows,
        },
        roughness: if is_said_by_a_picture {
            1.0
        } else {
            decal.roughness
        },
        metalness: decal.metal,
        leaning: Leaning {
            whole_to: (decal.leans - DEGREES_IT_FADES_OVER_AS_IT_LEANS)
                .max(0.0)
                .to_radians(),
            gone_at: decal.leans.to_radians(),
        },
        fades_over: decal.fades,
        falls_on,
    }
}

pub fn decals_into(world: &mut Entities, pictures: &PicturesOfDecals, all: &mut Vec<Laid>) {
    let mut standing = world
        .query_filtered::<(Entity, &Decal, &Standing, Option<&Id>, Option<&Fading>), Without<OutOfSight>>(
        );

    let mut found: Vec<_> = standing
        .iter(world)
        .filter_map(|(entity, decal, standing, id, fading)| {
            let shows = decal.opacity * fading.map_or(1.0, Fading::left);

            (shows > 0.0).then_some((entity, decal, shows, standing, id, pictures.look_of(decal)?))
        })
        .collect();

    found.sort_by_key(|(entity, decal, _, _, id, _)| (decal.over, decal.laid, *id, *entity));

    all.clear();
    all.extend(
        found
            .into_iter()
            .map(|(entity, decal, shows, standing, _, look)| {
                laid(
                    &as_meant(world, entity, decal),
                    shows,
                    standing,
                    look,
                    falls_on(world, entity, decal),
                )
            }),
    );
}
