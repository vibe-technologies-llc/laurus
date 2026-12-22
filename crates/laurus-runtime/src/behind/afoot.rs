use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    system::{Query, Res, ResMut},
};
use glam::{DVec3, EulerRot, Mat3, Quat, Vec3};
use laurus_physics::{Physics, Seating, Walker, Walking};
use laurus_scene::{self as scene, Clock, Kind, Standing};

use super::{Trailing, follows};
use crate::game::Seat;

const MOST_LAG: f64 = 0.7;
const METRES_A_FRAME_THAT_ARE_A_LEAP: f64 = 4.0;
const SHARE_OF_THE_BODY_THE_VIEW_BEGINS_IN: f64 = 0.95;
const SECONDS_LOOKED_AHEAD: [f64; 2] = [0.12, 0.25];
const SECONDS_TO_DRAW_IN: [f64; 2] = [0.07, 0.12];
const SPEED_GATHERED_DRAWING_IN: f64 = 500.0;
const ROOM_WANTED_BESIDE: f64 = 0.6;
const SECONDS_TO_LEAN_ASIDE: f32 = 0.15;
const KEPT_FROM_WHAT_STOPS_IT: f64 = 0.05;
const SHARE_OF_A_RISE_THERE_IS_ROOM_FOR: f64 = 0.95;
const DEGREES_FELT_BESIDE: [[f32; 2]; 10] = [
    [6.0, 0.0],
    [-6.0, 0.0],
    [14.0, 0.0],
    [-14.0, 0.0],
    [26.0, 0.0],
    [-26.0, 0.0],
    [0.0, 7.0],
    [0.0, -7.0],
    [0.0, 16.0],
    [0.0, -16.0],
];
const SHARE_LEFT_OUT_A_DEGREE_BESIDE: f64 = 0.03;

scene::part! {
    "trails" => Trails says "Draws a view back from where it is placed, so who carries it is seen from behind and nothing solid comes between." {
        far: f32 = 3.5, Kind::number(0.0, 100.0, "m"), "How far behind the view stays where there is room, in metres.";
        aside: f32 = 0.0, Kind::number(-10.0, 10.0, "m"), "How far to the right of who carries it the view stays, in metres; below 0 is to the left.";
        clear: f32 = 0.2, Kind::number(0.0, 1.0, "m"), "How far from anything solid the view keeps, in metres, up to half the width of who carries it.";
        looks_up: f32 = 35.0, Kind::number(0.0, 89.0, "°"), "How far up it can look, in degrees.";
        looks_down: f32 = 70.0, Kind::number(0.0, 89.0, "°"), "How far down it can look, in degrees.";
        rides: f32 = 0.1, Kind::number(0.0, 10.0, "s"), "How many seconds it goes up and down behind who carries it, so stairs do not shake it.";
        draws_back: f32 = 0.6, Kind::number(0.0, 10.0, "s"), "How many seconds it takes to draw back once there is room again.";
    }
}

impl Trails {
    pub fn pitches(&self) -> [f32; 2] {
        [-self.looks_down, self.looks_up]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Afoot {
    eyes: Entity,
    feet: DVec3,
    lag: f64,
    aside: f64,
    reach: f64,
    draws_in: f64,
    stands: Standing,
}

impl Afoot {
    pub fn stands_for(&self, eyes: Entity) -> Option<Standing> {
        (self.eyes == eyes).then_some(self.stands)
    }

    fn drawn_toward(&self, soon: [f64; 2], passed: f64, draws_back: f32) -> (f64, f64) {
        let nearest = soon[0].min(soon[1]);

        if nearest >= self.reach {
            return (eased(self.reach, nearest, passed, draws_back), 0.0);
        }

        let asked = soon
            .into_iter()
            .zip(SECONDS_TO_DRAW_IN)
            .map(|(soon, over)| (self.reach - soon) / over)
            .fold(0.0, f64::max);
        let speed = asked.min(self.draws_in + SPEED_GATHERED_DRAWING_IN * passed);

        ((self.reach - speed * passed).max(nearest), speed)
    }
}

type Carries = (&'static Walker, &'static Walking, &'static Standing);

fn eased(from: f64, to: f64, passed: f64, over: f32) -> f64 {
    if over > 0.0 {
        from + (to - from) * (1.0 - (-passed / f64::from(over)).exp())
    } else {
        to
    }
}

fn held_within(lag: f64) -> f64 {
    MOST_LAG * (lag / MOST_LAG).tanh()
}

struct Room<'a, 'w, 's> {
    physics: &'a Physics,
    walkers: &'a Query<'w, 's, Carries>,
    across: f64,
}

impl Room<'_, '_, '_> {
    fn toward(&self, from: DVec3, way: Vec3, farthest: f64) -> f64 {
        self.physics
            .room_past(from, way, [farthest, self.across], |solid| {
                self.walkers.contains(solid)
            })
            .clamp(0.0, farthest)
    }

    fn gone(&self, from: DVec3, by: DVec3) -> DVec3 {
        let (way, far) = (by.normalize_or_zero(), by.length());

        let room = self.toward(from, way.as_vec3(), far + KEPT_FROM_WHAT_STOPS_IT);

        from + way * (room - KEPT_FROM_WHAT_STOPS_IT).clamp(0.0, far)
    }

    fn once_risen(&self, from: DVec3, turned: Mat3, far: f64, rises: f64) -> Option<f64> {
        let risen = self.gone(from, DVec3::Y * rises);

        (rises > 0.0 && risen.y - from.y >= rises * SHARE_OF_A_RISE_THERE_IS_ROOM_FOR)
            .then(|| self.toward(risen, turned * Vec3::Z, far))
    }

    fn soon(
        &self,
        (from, turned): (DVec3, Mat3),
        far: f64,
        (goes, rises): (DVec3, f64),
    ) -> [f64; 2] {
        let beside = DEGREES_FELT_BESIDE.into_iter().map(|[yaw, pitch]| {
            let felt =
                turned * Mat3::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0);
            let left_out =
                f64::from(yaw.abs().max(pitch.abs())) * SHARE_LEFT_OUT_A_DEGREE_BESIDE * far;

            self.toward(from, felt * Vec3::Z, far) + left_out
        });
        let beside = beside.fold(far, f64::min);

        let ahead = SECONDS_LOOKED_AHEAD.map(|seconds| {
            let there = self.gone(from, goes * seconds);
            let as_it_is = self.toward(there, turned * Vec3::Z, far);

            self.once_risen(there, turned, far, rises)
                .map_or(as_it_is, |risen| risen.min(as_it_is))
        });

        [ahead[0].min(beside), ahead[1]]
    }
}

pub fn a_view_trails(
    (clock, seat, physics): (Res<'_, Clock>, Res<'_, Seat>, Res<'_, Physics>),
    above: Query<'_, '_, &ChildOf>,
    seats: Query<'_, '_, (), With<Seating>>,
    views: Query<'_, '_, (&Trails, &Standing), With<scene::View>>,
    walkers: Query<'_, '_, Carries>,
    mut trailing: ResMut<'_, Trailing>,
) {
    let found = seat.watches.and_then(|eyes| {
        let (trails, looks) = views.get(eyes).ok()?;
        let carries = above
            .iter_ancestors(eyes)
            .find(|above| walkers.contains(*above))?;
        let sits = above
            .get(carries)
            .is_ok_and(|above| seats.contains(above.parent()));

        (!sits).then_some((eyes, trails, *looks, walkers.get(carries).ok()?))
    });

    let Some((eyes, trails, looks, (walker, walking, stands))) = found else {
        trailing.walker = None;
        return;
    };

    let passed = clock.passed.as_secs_f64();
    let feet = stands.at;
    let was = trailing
        .walker
        .filter(|was| was.eyes == eyes && was.feet.distance(feet) < METRES_A_FRAME_THAT_ARE_A_LEAP);

    let lag = was.map_or(0.0, |was| {
        follows(
            was.lag,
            feet.y - was.feet.y,
            passed,
            f64::from(trails.rides).max(f64::EPSILON),
        )
    });

    let height = f64::from(if walker.is_low {
        walker.crouched.min(walker.height)
    } else {
        walker.height
    });
    let widest = f64::from(walker.width) * SHARE_OF_THE_BODY_THE_VIEW_BEGINS_IN;
    let room = Room {
        physics: &physics,
        walkers: &walkers,
        across: (f64::from(trails.clear) * 2.0).min(widest),
    };

    let turned = Mat3::from_quat(Quat::from_mat3(&Mat3::from_cols(
        looks.toward(Vec3::X),
        looks.toward(Vec3::Y),
        looks.toward(Vec3::Z),
    )));
    let within = feet + DVec3::Y * (height / 2.0);
    let over = looks.at + DVec3::Y * held_within(lag);

    let over = room.gone(within, over - within);

    let rightward = turned * Vec3::X;
    let [right, left] = [rightward, -rightward]
        .map(|way| ROOM_WANTED_BESIDE - room.toward(over, way, ROOM_WANTED_BESIDE));

    let wanted = f64::from(trails.aside) + left - right;
    let leant = was.map_or(wanted, |was| {
        eased(was.aside, wanted, passed, SECONDS_TO_LEAN_ASIDE)
    });
    let sideways = rightward * leant.signum() as f32;

    let aside = room.toward(over, sideways, leant.abs()) * leant.signum();

    let from = over + rightward.as_dvec3() * aside;

    let far = f64::from(trails.far);
    let backward = turned * Vec3::Z;

    let farthest = room.toward(from, backward, far);
    let soon = room
        .soon(
            (from, turned),
            far,
            (walking.goes(), f64::from(walker.height) - height),
        )
        .map(|soon| soon.min(farthest));

    let (reach, draws_in) = was.map_or((soon[0].min(soon[1]), 0.0), |was| {
        was.drawn_toward(soon, passed, trails.draws_back)
    });
    let reach = reach.min(farthest);

    trailing.walker = Some(Afoot {
        eyes,
        feet,
        lag,
        aside,
        reach,
        draws_in,
        stands: Standing {
            at: from + backward.as_dvec3() * reach,
            turned,
        },
    });
}

#[cfg(test)]
mod tests;
