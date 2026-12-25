use std::{
    f64::consts::{PI, TAU},
    iter,
    path::Path,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{Has, Without},
    system::{Query, Res},
};
use glam::{DVec3, Vec3};
use laurus_core::is_named_as_a_figure;
use laurus_physics::{Doing, Flattened, Moving, Walker, Walking};
use laurus_scene::{
    self as scene, Between, Clock, Kind, Model, Place, Sprite, Standing, truly_standing,
};

const LEAST_METRES_A_SECOND_FACED: f64 = 0.3;
const DEGREES_NOT_SEEN: f32 = 0.01;
const LEAST_SHARE_OF_THE_WAY_ACROSS: f32 = 0.2;
const TURNED_ROUND: f32 = 180.0;

scene::part! {
    "heads" => Heads says "Turns what it is on the way the walker above it goes, whichever way that one looks; a sprite of a flat scene is mirrored that way instead, by its own walker, body, vehicle or boat or the one above it, and a figure of cut-out pieces is turned round at once by the one above it." {
        over: f32 = 0.09, Kind::number(0.0, 10.0, "s"), "How many seconds it takes to turn there, in the main; a sprite is mirrored and a figure in a flat scene turned at once.";
        faces_left: bool = false, Kind::Flag, "Whether the picture of its sprite, or its figure, was drawn heading left and not right.";
    }
}

fn faced(walking: &Walking) -> Option<DVec3> {
    let goes = walking.goes().with_y(0.0);
    let wanted = walking.wanted.as_dvec3().with_y(0.0);

    let way = match walking.does() {
        Doing::Hanging | Doing::Climbing => walking.wall().map(|facing| -facing.with_y(0.0))?,
        _ if goes.length() >= LEAST_METRES_A_SECOND_FACED => goes,
        _ => wanted,
    };

    (way.length() >= f64::EPSILON).then(|| way.normalize())
}

fn faced_across(walking: Option<&Walking>, moving: Option<&Moving>) -> Option<Vec3> {
    let far_enough = |goes: &Vec3| f64::from(goes.length()) >= LEAST_METRES_A_SECOND_FACED;

    match (walking, moving) {
        (Some(walking), _) => faced(walking).map(|way| way.as_vec3()),
        (None, moving) => moving.map(|moving| moving.velocity).filter(far_enough),
    }
}

fn is_turned_round(within: &Standing, way: Vec3, heads: &Heads) -> Option<bool> {
    let across = (within.turned.transpose() * way.normalize_or_zero()).x;

    (across.abs() >= LEAST_SHARE_OF_THE_WAY_ACROSS).then_some((across < 0.0) != heads.faces_left)
}

fn is_a_figure(model: &Model) -> bool {
    is_named_as_a_figure(Path::new(&model.file))
}

pub fn sprites_are_mirrored_the_way_they_head(
    clock: Res<'_, Clock>,
    flattened: Flattened<'_, '_>,
    mut headed: Query<'_, '_, (Entity, &Heads, &mut Sprite)>,
    walkers: Query<'_, '_, &Walking>,
    loose: Query<'_, '_, &Moving, Without<Walker>>,
    above: Query<'_, '_, &ChildOf>,
    places: Query<'_, '_, &Place>,
) {
    if clock.is_paused || flattened.plane().is_none() {
        return;
    }

    let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);

    for (entity, heads, mut sprite) in &mut headed {
        let Some(way) = iter::once(entity)
            .chain(above.iter_ancestors(entity))
            .find_map(|above| faced_across(walkers.get(above).ok(), loose.get(above).ok()))
        else {
            continue;
        };

        let stands: Standing =
            truly_standing(entity, |entity| places.get(entity).ok().cloned(), above_it);

        if let Some(flips_across) = is_turned_round(&stands, way, heads)
            && sprite.flips_across != flips_across
        {
            sprite.flips_across = flips_across;
        }
    }
}

pub fn figures_are_turned_round_the_way_they_head(
    clock: Res<'_, Clock>,
    flattened: Flattened<'_, '_>,
    headed: Query<'_, '_, (Entity, &Heads, &Model), Without<Sprite>>,
    walkers: Query<'_, '_, &Walking>,
    loose: Query<'_, '_, &Moving, Without<Walker>>,
    above: Query<'_, '_, &ChildOf>,
    mut places: Query<'_, '_, (&mut Place, Option<&mut Between>)>,
) {
    if clock.is_paused || flattened.plane().is_none() {
        return;
    }

    let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);

    for (entity, heads, _) in headed.iter().filter(|(.., model)| is_a_figure(model)) {
        let Some(way) = above
            .iter_ancestors(entity)
            .find_map(|above| faced_across(walkers.get(above).ok(), loose.get(above).ok()))
        else {
            continue;
        };

        let place_of = |entity| places.get(entity).ok().map(|(place, _)| place.clone());
        let carried = above_it(entity)
            .map(|above| truly_standing(above, place_of, above_it))
            .unwrap_or_default();

        let Some(is_turned) = is_turned_round(&carried, way, heads) else {
            continue;
        };
        let bearing = if is_turned { TURNED_ROUND } else { 0.0 };

        let Ok((mut place, between)) = places.get_mut(entity) else {
            continue;
        };

        if place.bearing.to_bits() != bearing.to_bits() {
            place.bearing = bearing;

            if let Some(mut between) = between {
                between.before.bearing = bearing;
            }
        }
    }
}

pub fn who_goes_is_headed_there(
    clock: Res<'_, Clock>,
    flattened: Flattened<'_, '_>,
    headed: Query<'_, '_, (Entity, &Heads, Has<Sprite>, Option<&Model>)>,
    walkers: Query<'_, '_, &Walking>,
    above: Query<'_, '_, &ChildOf>,
    mut places: Query<'_, '_, &mut Place>,
) {
    if clock.is_paused {
        return;
    }

    let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);

    let is_flat = flattened.plane().is_some();

    for (entity, heads, is_a_sprite, model) in &headed {
        if is_flat && (is_a_sprite || model.is_some_and(is_a_figure)) {
            continue;
        }

        let Some(way) = above
            .iter_ancestors(entity)
            .find_map(|above| walkers.get(above).ok())
            .and_then(faced)
        else {
            continue;
        };

        let carried = above_it(entity)
            .map(|above| truly_standing(above, |entity| places.get(entity).ok().cloned(), above_it))
            .unwrap_or_default();
        let way = carried.turned.transpose() * way.as_vec3();
        let toward = f64::from(way.x).atan2(f64::from(-way.z));

        let Ok(mut place) = places.get_mut(entity) else {
            continue;
        };

        let apart = (toward - f64::from(place.bearing).to_radians() + PI).rem_euclid(TAU) - PI;
        let share = if heads.over > 0.0 {
            1.0 - (-clock.passed.as_secs_f64() / f64::from(heads.over)).exp()
        } else {
            1.0
        };

        let by = (apart * share).to_degrees() as f32;

        if by.abs() > DEGREES_NOT_SEEN {
            place.bearing = (place.bearing + by).rem_euclid(360.0);
        }
    }
}

#[cfg(test)]
mod tests;
