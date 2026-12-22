use std::f64::consts::{PI, TAU};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    resource::Resource,
    system::{Query, Res, ResMut},
};
use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_physics::{Doing, Physics, Seating, Walker, Walking};
use laurus_scene::{self as scene, Clock, Kind, Place, Standing, truly_standing};
use laurus_script::{Said, Telling, Told};

use crate::{
    behind::{eased, follows, room::Room},
    game::Seat,
    person::Person,
};

pub const STEP: &str = "step";

const METRES_ACROSS_THE_EYES: f64 = 0.3;
const METRES_A_STEP_THAT_ARE_A_LEAP: f64 = 1.0;
const HIGHEST_FELT_OVER_THE_EYES: f64 = 2.0;
const SECONDS_LOOKED_AHEAD: [f64; 3] = [0.05, 0.1, 0.16];
const SECONDS_TO_DUCK: [f64; 3] = [0.03, 0.05, 0.08];
const HEADROOM_NOT_FELT: f64 = 0.3;
const METRES_A_SECOND_RISEN_AGAIN: f64 = 5.0;

const SECONDS_OVER_A_STAIR: f64 = 0.1;
const MOST_LAG: f64 = 0.6;
const STEEPEST_GROUND_LANDED_ON: f64 = 1.0;
const SECONDS_A_LANDING_LASTS: f64 = 0.05;
const DIPS_FULLY_FALLING_AT: f64 = 10.0;
const MOST_SPEED_TAKEN_UP: f64 = 16.0;

const SPRINGS_UP_AND_DOWN: f64 = 14.0;
const SPRINGS_LOW: f64 = 12.0;
const SPRINGS_TO_ONE_SIDE: f64 = 14.0;
const SECONDS_TO_WIDEN: f32 = 0.3;
const SECONDS_TO_FALL_INTO_STEP: f32 = 0.15;
const SPEED_OF_NO_WIDENING: f64 = 0.95;
const SPEED_OF_FULL_WIDENING: f64 = 1.6;

const METRES_OF_A_STEP_AT_A_WALK: f64 = 0.75;
const METRES_OF_A_STEP_A_METRE_A_SECOND: f64 = 0.2;
const SHARE_OF_A_STEP_BEFORE_THE_FIRST: f64 = 0.6;
const LEAST_BOB_SEEN: f64 = 0.02;
const SHARE_OF_A_BOB_SIDEWAYS: f64 = 0.5;

scene::part! {
    "carried" => Carried says "Moves a view as the body of who looks through it moves, and keeps it out of what is over them." {
        rolls: f32 = 7.0, Kind::number(0.0, 45.0, "°"), "How far it rolls away from a wall that is run along, in degrees.";
        dips: f32 = 0.14, Kind::number(0.0, 1.0, "m"), "How far it dips on landing from a fall of ten metres a second.";
        bobs: f32 = 0.018, Kind::number(0.0, 0.5, "m"), "How far it goes up and down with each step at a run, in metres.";
        widens: f32 = 8.0, Kind::number(0.0, 60.0, "°"), "How many degrees wider it sees at the greatest speed.";
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct ViewMoves(pub f32);

impl Default for ViewMoves {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sprung {
    off: DVec3,
    goes: DVec3,
}

impl Sprung {
    fn after(self, seconds: f64, springs: f64) -> Self {
        let faded = (-springs * seconds).exp();
        let pulled = self.goes + self.off * springs;

        Self {
            off: (self.off + pulled * seconds) * faded,
            goes: (self.goes - pulled * springs * seconds) * faded,
        }
    }

    fn left_behind(self, by: DVec3) -> Self {
        Self {
            off: self.off + by,
            ..self
        }
    }

    fn pushed(self, by: DVec3) -> Self {
        Self {
            goes: self.goes + by.clamp_length_max(MOST_SPEED_TAKEN_UP),
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Offset {
    up: f64,
    aside: f64,
    leans: DVec3,
    widened: f64,
    headroom: f64,
}

impl Offset {
    fn toward(&self, to: &Self, share: f64) -> Self {
        let between = |from: f64, to: f64| from + (to - from) * share;

        Self {
            up: between(self.up, to.up),
            aside: between(self.aside, to.aside),
            leans: self.leans.lerp(to.leans, share),
            widened: between(self.widened, to.widened),
            headroom: between(self.headroom, to.headroom),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Nothing,
    Ground,
    Edge,
}

#[derive(Clone, Copy, Debug)]
struct Borne {
    eyes: Entity,
    feet: DVec3,
    rises: f64,
    held: Held,
    held_for: f64,
    gives: f64,
    lag: f64,
    dips: Sprung,
    low: f64,
    lowers: Sprung,
    leans: DVec3,
    leaning: Sprung,
    in_step: f64,
    strode: f64,
    before: Offset,
    now: Offset,
}

#[derive(Default, Resource)]
pub struct Bearing {
    borne: Option<Borne>,
    shown: Option<(Entity, Standing, f32)>,
}

impl Bearing {
    pub fn stands_for(&self, eyes: Entity) -> Option<(Standing, f32)> {
        self.shown
            .filter(|(shown, ..)| *shown == eyes)
            .map(|(_, stands, wider)| (stands, wider))
    }
}

const fn holds_up(does: Doing) -> Held {
    match does {
        Doing::OnFoot | Doing::Sliding => Held::Ground,
        Doing::Vaulting | Doing::Hanging => Held::Edge,
        _ => Held::Nothing,
    }
}

const fn makes_steps(does: Doing) -> bool {
    matches!(does, Doing::OnFoot | Doing::RunningOnAWall)
}

fn dips_by(dips: f32) -> f64 {
    f64::from(dips) * SPRINGS_UP_AND_DOWN * 1f64.exp() / DIPS_FULLY_FALLING_AT
}

fn soft(lag: f64) -> f64 {
    MOST_LAG * (lag / MOST_LAG).tanh()
}

fn lowered(walker: &Walker) -> f64 {
    if walker.is_low {
        f64::from((walker.height - walker.crouched).max(0.0))
    } else {
        0.0
    }
}

fn middle_of_who_crouches(feet: DVec3, walker: &Walker) -> DVec3 {
    feet + DVec3::Y * f64::from(walker.crouched.min(walker.height)) / 2.0
}

fn head_kept_under(room: &Room<'_>, was: f64, (from, goes): (DVec3, DVec3), passed: f64) -> f64 {
    let over = |at| room.toward(at, Vec3::Y, HIGHEST_FELT_OVER_THE_EYES);

    let ducked = SECONDS_LOOKED_AHEAD
        .into_iter()
        .zip(SECONDS_TO_DUCK)
        .map(|(ahead, within)| {
            let soon = over(room.gone(from, goes.with_y(0.0) * ahead)).min(was);

            eased(was, soon, passed, within as f32)
        })
        .fold(was + METRES_A_SECOND_RISEN_AGAIN * passed, |least, soon| {
            if soon < was { least.min(soon) } else { least }
        });

    ducked.min(over(from))
}

impl Borne {
    fn begun(eyes: Entity, feet: DVec3, does: Doing, low: f64) -> Self {
        let still = Offset {
            up: -low,
            aside: 0.0,
            leans: DVec3::ZERO,
            widened: 0.0,
            headroom: HIGHEST_FELT_OVER_THE_EYES,
        };

        Self {
            eyes,
            feet,
            rises: 0.0,
            held: holds_up(does),
            held_for: SECONDS_A_LANDING_LASTS,
            gives: 1.0,
            lag: 0.0,
            dips: Sprung::default(),
            low,
            lowers: Sprung::default(),
            leans: DVec3::ZERO,
            leaning: Sprung::default(),
            in_step: 0.0,
            strode: SHARE_OF_A_STEP_BEFORE_THE_FIRST,
            before: still,
            now: still,
        }
    }

    fn follows_the_feet(self, to: DVec3, does: Doing, given: f64, seconds: f64) -> Self {
        let went = to - self.feet;
        let held = holds_up(does);

        let (held_for, gives) = if held == self.held {
            (self.held_for + seconds, self.gives)
        } else if self.held == Held::Nothing && held == Held::Ground {
            (0.0, given)
        } else {
            (0.0, 1.0)
        };
        let has_landed = |after: f64| held == Held::Ground && after > SECONDS_A_LANDING_LASTS;
        let had_landed = self.held == Held::Ground && self.held_for > SECONDS_A_LANDING_LASTS;

        let up = |by: f64| DVec3::Y * by;

        let (dips, lag, rises) = if has_landed(held_for) {
            let (dips, lag) = if had_landed {
                (self.dips, self.lag)
            } else {
                let steepest = went.with_y(0.0).length() * STEEPEST_GROUND_LANDED_ON;
                let lag = -went.y.clamp(-steepest, steepest) / seconds * SECONDS_OVER_A_STAIR;

                (self.dips.left_behind(up(-soft(lag))), lag)
            };
            let lag = follows(lag, went.y, seconds, SECONDS_OVER_A_STAIR);

            (dips, lag, -lag / SECONDS_OVER_A_STAIR)
        } else {
            let rises = went.y / seconds;
            let share = match held {
                Held::Nothing => 0.0,
                _ if held_for > SECONDS_A_LANDING_LASTS => 1.0,
                _ => gives,
            };

            (
                self.dips
                    .left_behind(up(soft(self.lag)))
                    .pushed(up((self.rises - rises) * share)),
                0.0,
                rises,
            )
        };

        Self {
            feet: to,
            rises,
            held,
            held_for,
            gives,
            lag,
            dips: dips.after(seconds, SPRINGS_UP_AND_DOWN),
            ..self
        }
    }

    fn goes_low(self, low: f64, seconds: f64) -> Self {
        Self {
            low,
            lowers: self
                .lowers
                .left_behind(DVec3::Y * (low - self.low))
                .after(seconds, SPRINGS_LOW),
            ..self
        }
    }

    fn leans_off(self, wall: DVec3, seconds: f64) -> Self {
        Self {
            leans: wall,
            leaning: self
                .leaning
                .left_behind(self.leans - wall)
                .after(seconds, SPRINGS_TO_ONE_SIDE),
            ..self
        }
    }

    fn strides(self, does: Doing, (speed, pace): (f64, f64), seconds: f64) -> Self {
        let walks = if makes_steps(does) {
            (speed / pace).min(1.0)
        } else {
            0.0
        };
        let in_step = eased(self.in_step, walks, seconds, SECONDS_TO_FALL_INTO_STEP);
        let long = METRES_OF_A_STEP_AT_A_WALK + METRES_OF_A_STEP_A_METRE_A_SECOND * speed;

        let strode = if walks > 0.0 {
            self.strode + speed * seconds / long
        } else if in_step < LEAST_BOB_SEEN {
            self.strode.floor() + SHARE_OF_A_STEP_BEFORE_THE_FIRST
        } else {
            self.strode
        };

        Self {
            in_step,
            strode,
            ..self
        }
    }
}

type Bears = (&'static Walker, &'static Walking, Option<&'static Person>);

type Views<'w, 's, T> = Query<'w, 's, T, With<scene::View>>;

fn who_bears(
    eyes: Entity,
    above: &Query<'_, '_, &ChildOf>,
    seats: &Query<'_, '_, (), With<Seating>>,
    walks: impl Fn(Entity) -> bool,
) -> Option<Entity> {
    let bears = above.iter_ancestors(eyes).find(|above| walks(*above))?;
    let sits = above
        .get(bears)
        .is_ok_and(|above| seats.contains(above.parent()));

    (!sits).then_some(bears)
}

pub fn a_view_is_borne(
    (clock, seat, physics, moves): (
        Res<'_, Clock>,
        Res<'_, Seat>,
        Res<'_, Physics>,
        Res<'_, ViewMoves>,
    ),
    above: Query<'_, '_, &ChildOf>,
    seats: Query<'_, '_, (), With<Seating>>,
    views: Views<'_, '_, &Carried>,
    walkers: Query<'_, '_, Bears>,
    places: Query<'_, '_, &Place>,
    (mut bearing, mut told): (ResMut<'_, Bearing>, ResMut<'_, Told>),
) {
    let found = seat.watches.and_then(|eyes| {
        let carried = views.get(eyes).ok()?;
        let bears = who_bears(eyes, &above, &seats, |above| walkers.contains(above))?;

        Some((eyes, carried, bears, walkers.get(bears).ok()?))
    });

    let Some((eyes, carried, bears, (walker, walking, person))) = found else {
        bearing.borne = None;
        return;
    };

    let seconds = clock.passed.as_secs_f64();

    if seconds <= 0.0 {
        return;
    }

    let stands = |entity| {
        truly_standing(
            entity,
            |entity| places.get(entity).ok().cloned(),
            |entity| above.get(entity).ok().map(ChildOf::parent),
        )
    };
    let moves = f64::from(moves.0);
    let low = lowered(walker);
    let feet = stands(bears).at;
    let (does, goes) = (walking.does(), walking.goes());
    let speed = goes.with_y(0.0).length();
    let pace = person
        .map_or(speed, |person| f64::from(person.pace))
        .max(f64::EPSILON);

    let was = bearing
        .borne
        .filter(|was| {
            let most = METRES_A_STEP_THAT_ARE_A_LEAP + goes.length() * seconds;

            was.eyes == eyes && was.feet.distance(feet) < most
        })
        .unwrap_or_else(|| Borne::begun(eyes, feet, does, low));
    let wall = walking
        .wall()
        .filter(|_| does == Doing::RunningOnAWall)
        .unwrap_or_default();

    let now = was
        .follows_the_feet(feet, does, dips_by(carried.dips) * moves, seconds)
        .goes_low(low, seconds)
        .leans_off(wall, seconds)
        .strides(does, (speed, pace), seconds);

    if makes_steps(does) && now.strode.floor() > was.strode.floor() {
        told.0.push(Telling {
            to: bears,
            what: STEP.to_owned(),
            with_it: Said::Nothing,
        });
    }

    let hurries = ((speed / pace - SPEED_OF_NO_WIDENING)
        / (SPEED_OF_FULL_WIDENING - SPEED_OF_NO_WIDENING))
        .clamp(0.0, 1.0);
    let bobs = f64::from(carried.bobs) * moves * now.in_step;

    let is_past = |solid| walkers.contains(solid);
    let room = Room {
        physics: &physics,
        is_past: &is_past,
        across: METRES_ACROSS_THE_EYES.min(f64::from(walker.width)),
    };
    let within = middle_of_who_crouches(feet, walker);
    let stands_over =
        stands(eyes).at.y - within.y + person.map_or(0.0, |person| f64::from(person.lowered));

    let offset = Offset {
        up: soft(now.lag) + now.dips.off.y - now.low + now.lowers.off.y
            - (now.strode * TAU).cos() * bobs,
        aside: (now.strode * PI).sin() * bobs * SHARE_OF_A_BOB_SIDEWAYS,
        leans: now.leans + now.leaning.off,
        widened: eased(
            was.now.widened,
            hurries * f64::from(carried.widens) * moves,
            seconds,
            SECONDS_TO_WIDEN,
        ),
        headroom: head_kept_under(
            &room,
            was.now.headroom.min(stands_over + HEADROOM_NOT_FELT),
            (within, goes),
            seconds,
        ),
    };

    bearing.borne = Some(Borne {
        before: was.now,
        now: offset,
        ..now
    });
}

pub fn a_view_is_carried(
    (clock, seat, physics, moves): (
        Res<'_, Clock>,
        Res<'_, Seat>,
        Res<'_, Physics>,
        Res<'_, ViewMoves>,
    ),
    above: Query<'_, '_, &ChildOf>,
    seats: Query<'_, '_, (), With<Seating>>,
    views: Views<'_, '_, (&Carried, &Standing)>,
    walkers: Query<'_, '_, (&Walker, &Standing, Option<&Person>)>,
    mut bearing: ResMut<'_, Bearing>,
) {
    let shown = seat.watches.and_then(|eyes| {
        let borne = bearing.borne.filter(|borne| borne.eyes == eyes)?;
        let (carried, looks) = views.get(eyes).ok()?;
        let bears = who_bears(eyes, &above, &seats, |above| walkers.contains(above))?;
        let (walker, stands, person) = walkers.get(bears).ok()?;

        let offset = borne
            .before
            .toward(&borne.now, f64::from(clock.share_of_a_step));

        let turned = Mat3::from_quat(Quat::from_mat3(&Mat3::from_cols(
            looks.toward(Vec3::X),
            looks.toward(Vec3::Y),
            looks.toward(Vec3::Z),
        )));
        let right = (turned * Vec3::X).as_dvec3();
        let roll = -offset.leans.dot(right) as f32 * carried.rolls.to_radians() * moves.0;

        let is_past = |solid| walkers.contains(solid);
        let room = Room {
            physics: &physics,
            is_past: &is_past,
            across: METRES_ACROSS_THE_EYES.min(f64::from(walker.width)),
        };
        let within = middle_of_who_crouches(stands.at, walker);

        let headroom = room
            .toward(within, Vec3::Y, HIGHEST_FELT_OVER_THE_EYES)
            .min(offset.headroom);

        let lowered = person.map_or(0.0, |person| f64::from(person.lowered));
        let height = (looks.at.y + lowered + offset.up - within.y).clamp(0.0, headroom);

        Some((
            eyes,
            Standing {
                at: looks.at.with_y(within.y + height) + right * offset.aside,
                turned: turned * Mat3::from_rotation_z(roll),
            },
            offset.widened as f32,
        ))
    });

    bearing.shown = shown;
}

#[cfg(test)]
mod tests;
