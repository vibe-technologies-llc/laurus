pub mod afoot;
pub mod room;

use std::f64::consts::{PI, TAU};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DVec3, Mat3, Vec3};
use laurus_input::Player;
use laurus_physics::{Physics, Seating};
use laurus_scene::{Clock, Place, Standing};

use self::afoot::Afoot;
use crate::{
    driving::{IsDriven, People, driven_by_who_is_played},
    game::{Asked, Seat},
};

pub const VIEW_BEHIND: &str = "view-behind";

const DEGREES_LOOKED_DOWN: f32 = 12.0;
const DEGREES_LOOKED_DOWN_AT_MOST: f32 = 70.0;
const DEGREES_LOOKED_UP_AT_MOST: f32 = 8.0;
const METRES_ACROSS_WHAT_THE_VIEW_KEEPS_CLEAR: f64 = 0.5;
const SECONDS_TO_TURN_AFTER: f64 = 0.25;
const SECONDS_TO_RIDE_AFTER: f64 = 0.1;
const SECONDS_TO_DRAW_BACK: f64 = 0.35;
const METRES_A_FRAME_THAT_ARE_A_LEAP: f64 = 20.0;
const LEAST_OF_THE_WAY_AHEAD_THAT_IS_LEVEL: f32 = 0.3;

pub(crate) const EYES_PITCH_BEHIND: [f32; 2] = [
    DEGREES_LOOKED_DOWN - DEGREES_LOOKED_DOWN_AT_MOST,
    DEGREES_LOOKED_UP_AT_MOST + DEGREES_LOOKED_DOWN,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct ViewsBehind(pub bool);

#[derive(Clone, Copy, Debug)]
struct Trailed {
    eyes: Entity,
    car: Entity,
    at: DVec3,
    heading: f64,
    heading_shown: f64,
    height_shown: f64,
    reach: f64,
    stands: Standing,
}

#[derive(Default, Resource)]
pub struct Trailing {
    car: Option<Trailed>,
    walker: Option<Afoot>,
}

impl Trailing {
    pub fn stands_for(&self, eyes: Entity) -> Option<Standing> {
        let behind_a_car = self
            .car
            .filter(|trailed| trailed.eyes == eyes)
            .map(|trailed| trailed.stands);

        behind_a_car.or_else(|| self.walker.as_ref()?.stands_for(eyes))
    }
}

fn wrapped(radians: f64) -> f64 {
    (radians + PI).rem_euclid(TAU) - PI
}

pub fn eased(from: f64, to: f64, passed: f64, over: f32) -> f64 {
    if over > 0.0 {
        from + (to - from) * (1.0 - (-passed / f64::from(over)).exp())
    } else {
        to
    }
}

pub fn follows(lag: f64, moved: f64, passed: f64, over: f64) -> f64 {
    if passed <= 0.0 {
        return lag;
    }

    let trails = moved / passed * over;

    -trails + (lag + trails) * (-passed / over).exp()
}

pub fn the_view_is_chosen(asked: Res<'_, Asked>, mut views: ResMut<'_, ViewsBehind>) {
    if asked.0.of(Player::FIRST).pressed(VIEW_BEHIND) {
        views.0 = !views.0;
    }
}

pub fn the_view_follows(
    (views, clock, seat, physics): (
        Res<'_, ViewsBehind>,
        Res<'_, Clock>,
        Res<'_, Seat>,
        Res<'_, Physics>,
    ),
    above: Query<'_, '_, &ChildOf>,
    (people, seats, vehicles): (
        People<'_, '_>,
        Query<'_, '_, &Seating>,
        Query<'_, '_, (), IsDriven>,
    ),
    seated: Query<'_, '_, (), With<Seating>>,
    stood: Query<'_, '_, &Standing>,
    places: Query<'_, '_, &Place>,
    mut trailing: ResMut<'_, Trailing>,
) {
    let found = seat
        .watches
        .filter(|_| views.0 && physics.plane().is_none())
        .and_then(|eyes| {
            let car = driven_by_who_is_played(&seat, &above, &people, &seats, &vehicles)?;
            let seating = above
                .iter_ancestors(eyes)
                .find(|above| seated.contains(*above))
                .and_then(|seat| seats.get(seat).ok())
                .filter(|seating| seating.behind > 0.0)?;

            Some((eyes, car, seating, *stood.get(car).ok()?))
        });

    let Some((eyes, car, seating, stands)) = found else {
        trailing.car = None;
        return;
    };

    let passed = clock.passed.as_secs_f64();
    let ahead = stands.toward(Vec3::NEG_Z);
    let is_level = ahead.x.hypot(ahead.z) > LEAST_OF_THE_WAY_AHEAD_THAT_IS_LEVEL;
    let was = trailing.car.filter(|was| {
        was.eyes == eyes
            && was.car == car
            && was.at.distance(stands.at) < METRES_A_FRAME_THAT_ARE_A_LEAP
    });

    let heading = if is_level {
        f64::from(ahead.x).atan2(-f64::from(ahead.z))
    } else {
        was.map_or(0.0, |was| was.heading)
    };
    let heading_shown = was.map_or(heading, |was| {
        let moved = wrapped(heading - was.heading);
        let lag = wrapped(was.heading_shown - was.heading);

        heading + follows(lag, moved, passed, SECONDS_TO_TURN_AFTER)
    });
    let height_shown = was.map_or(stands.at.y, |was| {
        let moved = stands.at.y - was.at.y;
        let lag = was.height_shown - was.at.y;

        stands.at.y + follows(lag, moved, passed, SECONDS_TO_RIDE_AFTER)
    });

    let look = places
        .get(eyes)
        .map_or((0.0, 0.0), |place| (place.bearing, place.pitch));
    let pitch = (look.1 - DEGREES_LOOKED_DOWN)
        .clamp(-DEGREES_LOOKED_DOWN_AT_MOST, DEGREES_LOOKED_UP_AT_MOST);

    let turned = Mat3::from_rotation_y(-(heading_shown as f32 + look.0.to_radians()))
        * Mat3::from_rotation_x(pitch.to_radians());

    let middle = stands.at.with_y(height_shown);
    let lifts = physics.room_toward(
        middle,
        Vec3::Y,
        f64::from(seating.above),
        METRES_ACROSS_WHAT_THE_VIEW_KEEPS_CLEAR,
    );

    let looked_at = middle + DVec3::Y * lifts;

    let room = physics.room_toward(
        looked_at,
        turned * Vec3::Z,
        f64::from(seating.behind),
        METRES_ACROSS_WHAT_THE_VIEW_KEEPS_CLEAR,
    );
    let reach = was.map_or(room, |was| {
        let drawn = was.reach + (room - was.reach) * (1.0 - (-passed / SECONDS_TO_DRAW_BACK).exp());

        drawn.min(room)
    });

    trailing.car = Some(Trailed {
        eyes,
        car,
        at: stands.at,
        heading,
        heading_shown,
        height_shown,
        reach,
        stands: Standing {
            at: looked_at + (turned * Vec3::Z).as_dvec3() * reach,
            turned,
        },
    });
}
