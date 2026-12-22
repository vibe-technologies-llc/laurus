use std::f64::consts::{PI, TAU};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    system::{Query, Res},
};
use glam::DVec3;
use laurus_physics::{Doing, Walking};
use laurus_scene::{self as scene, Clock, Kind, Place, truly_standing};

const LEAST_METRES_A_SECOND_FACED: f64 = 0.3;
const DEGREES_NOT_SEEN: f32 = 0.01;

scene::part! {
    "heads" => Heads says "Turns what it is on the way the walker above it goes, whichever way that one looks." {
        over: f32 = 0.09, Kind::number(0.0, 10.0, "s"), "How many seconds it takes to turn there, in the main.";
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

pub fn who_goes_is_headed_there(
    clock: Res<'_, Clock>,
    headed: Query<'_, '_, (Entity, &Heads)>,
    walkers: Query<'_, '_, &Walking>,
    above: Query<'_, '_, &ChildOf>,
    mut places: Query<'_, '_, &mut Place>,
) {
    if clock.is_paused {
        return;
    }

    let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);

    for (entity, heads) in &headed {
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
