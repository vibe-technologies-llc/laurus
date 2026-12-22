use std::mem;

use glam::DVec3;

use super::{
    Doing, KEPT_FROM_WHAT_IS_MET, LEAST_SNAP, Landed, SECONDS_TO_GATHER_PACE_ON_A_WALL,
    STARTED_BEHIND, Walk,
    climbing::{Hold, straight_into},
};
use crate::{around::Meeting, parts::Walker};

const METRES_A_SECOND_A_SLIDE_STARTS_FROM: f64 = 3.5;
const METRES_A_SECOND_A_SLIDE_ENDS_AT: f64 = 1.8;
const SECONDS_TO_STEER_A_SLIDE: f64 = 0.6;

const LEAST_METRES_A_SECOND_TO_VAULT: f64 = 2.0;
const METRES_A_SECOND_A_VAULT_RISES: f64 = 4.5;
const METRES_A_SECOND_A_VAULT_RISES_AT_MOST: f64 = 6.5;
const CLEARED_BY: f64 = 0.02;
const CLEARED_IN_A_LEAP_BY: f64 = 0.06;
const METRES_CARRIED_OVER: f64 = 0.7;
const LONGEST_VAULT: f64 = 1.2;
const LEAST_SHARE_HEADED_INTO_IT: f64 = 0.6;
const LEAST_SHARE_OF_THE_WAY_GONE: f64 = 0.1;

const FURTHEST_WALL_RUN_ON: f64 = 0.35;
const STEEPEST_LEAN_OF_A_WALL: f64 = 0.2;
const LEAST_METRES_A_SECOND_ALONG_A_WALL: f64 = 3.0;
const SHARE_OF_THAT_KEPT_RUNNING_ON: f64 = 0.7;
const FASTEST_FALL_CAUGHT_BY_A_WALL: f64 = -3.0;
const FASTEST_RISE_ALONG_A_WALL: f64 = 4.0;
const LEAST_RISE_OF_A_LEAP: f64 = 0.5;
const LEAST_AIR_UNDER_A_RUN: f64 = 1.0;
const LEAST_OF_THE_WAY_ALONG: f64 = 0.7;
const MOST_OF_A_WISH_AWAY: f64 = 0.35;
const LEAST_WEIGHT_ON_A_WALL: f64 = 0.2;
const HELD_A_LITTLE_OFF: f64 = 0.005;
const METRES_A_SECOND_DRAWN_TO_A_WALL: f64 = 3.0;
const MORE_OF_A_WISH_ALONG_A_WALL: f64 = 2.0;
const SECONDS_TO_CATCH_A_FALL: f64 = 0.06;
const SECONDS_A_FALL_IS_CAUGHT_FOR: f64 = 0.25;
const SECONDS_TO_HOLD_A_RISE_BACK: f64 = 0.1;
const ALIKE: f64 = 0.8;
const METRES_A_WALL_IS_FELT_AHEAD: f64 = 0.2;
const LEAST_ALIKE_AHEAD: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Waiting {
    speed: f64,
    left: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Vault {
    toward: DVec3,
    speed: f64,
    rises: f64,
    top: f64,
    left: f64,
    lasts: f64,
    is_up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OnAWall {
    face: Meeting,
    along: DVec3,
    ran: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LeftWall {
    facing: DVec3,
    ago: f64,
    was_kicked: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nimble {
    waits: Option<Waiting>,
    off_its_feet_for: Option<f64>,
    slope: Option<DVec3>,
    slides: bool,
    vaults: Option<Vault>,
    on_a_wall: Option<OnAWall>,
    left_a_wall: Option<LeftWall>,
}

fn level(of: DVec3) -> DVec3 {
    of.with_y(0.0)
}

fn eased(over: f64, seconds: f64) -> f64 {
    if over > 0.0 {
        1.0 - (-seconds / over).exp()
    } else {
        1.0
    }
}

impl Nimble {
    pub fn slides(&self) -> bool {
        self.slides
    }

    pub fn is_vaulting(&self) -> bool {
        self.vaults.is_some()
    }

    #[must_use]
    pub fn put_right(self, does: Doing) -> Self {
        Self {
            slides: does == Doing::Sliding,
            vaults: self.vaults.filter(|_| does == Doing::Vaulting),
            on_a_wall: self.on_a_wall.filter(|_| does == Doing::RunningOnAWall),
            ..self
        }
    }

    pub fn wall(&self) -> Option<&Meeting> {
        self.on_a_wall.as_ref().map(|on| &on.face)
    }

    pub fn is_asked_to_leap(&mut self, speed: f64, walker: &Walker) {
        if speed > 0.0 {
            self.waits = Some(Waiting {
                speed,
                left: f64::from(walker.leaps_early),
            });
        }
    }

    pub fn forgets_a_leap(&mut self) -> bool {
        let was_asked = self.waits.take().is_some();

        if was_asked {
            self.off_its_feet_for = None;
        }

        was_asked
    }

    pub fn leaps(&mut self, stands: bool, walker: &Walker) -> Option<f64> {
        let has_just_left = self
            .off_its_feet_for
            .is_some_and(|ago| ago <= f64::from(walker.leaps_late));

        if !stands && !has_just_left {
            return None;
        }

        let speed = mem::take(&mut self.waits)?.speed;

        *self = Self::default();

        Some(speed)
    }

    pub fn kept(
        &self,
        goes: DVec3,
        wanted: DVec3,
        walker: &Walker,
        gathers_over: f64,
        seconds: f64,
    ) -> DVec3 {
        let (goes, most) = (level(goes), wanted.length());
        let speed = goes.length();
        let over = f64::from(walker.keeps);

        if over <= 0.0 || most <= 0.0 || speed <= most {
            return wanted;
        }

        let toward = wanted / most;
        let agrees = (goes.dot(toward) / speed).max(0.0);
        let lost = (eased(over, seconds) / eased(gathers_over, seconds)).min(1.0);

        let beyond = (speed - most) * agrees * (1.0 - lost);

        toward * (most + beyond)
    }

    pub fn slid(
        &self,
        goes: DVec3,
        wanted: DVec3,
        walker: &Walker,
        falls: f64,
        seconds: f64,
    ) -> DVec3 {
        let down = self
            .slope
            .map_or(DVec3::ZERO, |facing| level(facing) * facing.y * falls);
        let goes = level(goes) * (1.0 - eased(f64::from(walker.slides), seconds)) + down * seconds;

        let speed = goes.length();
        let steered = goes.lerp(
            level(wanted).normalize_or(goes.normalize_or_zero()) * speed,
            eased(SECONDS_TO_STEER_A_SLIDE, seconds),
        );

        steered.normalize_or_zero() * speed
    }

    pub fn ends_the_step(
        &mut self,
        walker: &Walker,
        landed: &Landed,
        goes: DVec3,
        seconds: f64,
        is_held: bool,
    ) {
        if let Some(Waiting { left, .. }) = &mut self.waits {
            *left -= seconds;
        }

        if let Some(LeftWall { ago, .. }) = &mut self.left_a_wall {
            *ago += seconds;
        }

        self.waits = self.waits.filter(|waiting| waiting.left >= 0.0);

        let stands = landed.ground.is_some();

        self.off_its_feet_for = if stands {
            Some(0.0)
        } else {
            self.off_its_feet_for
                .filter(|_| !is_held && !self.is_vaulting() && self.on_a_wall.is_none())
                .map(|ago| ago + seconds)
        };

        self.slope = landed
            .ground
            .map(|hit| hit.facing)
            .filter(|_| walker.slides > 0.0);

        if stands || is_held {
            self.left_a_wall = None;
            self.on_a_wall = None;
        }

        let least = if self.slides {
            METRES_A_SECOND_A_SLIDE_ENDS_AT
        } else {
            METRES_A_SECOND_A_SLIDE_STARTS_FROM
        };

        self.slides = walker.slides > 0.0
            && stands
            && walker.is_low
            && (self.slides || walker.crouches)
            && !self.is_vaulting()
            && level(goes).length() >= least;
    }

    pub fn begins_to_vault(
        &mut self,
        walk: &Walk<'_>,
        walker: &Walker,
        from: DVec3,
        (goes, wanted): (DVec3, DVec3),
        (stands, gravity, seconds): (bool, f64, f64),
    ) {
        let highest = f64::from(walker.vaults);
        let speed = level(goes).length();

        if highest <= 0.0
            || self.is_vaulting()
            || self.on_a_wall.is_some()
            || speed < LEAST_METRES_A_SECOND_TO_VAULT
            || wanted.dot(goes) <= 0.0
        {
            return;
        }

        let toward = level(goes) / speed;
        let rises_for = (highest + CLEARED_BY) / METRES_A_SECOND_A_VAULT_RISES;
        let farthest = speed * (rises_for + seconds) + KEPT_FROM_WHAT_IS_MET;

        let Some(ledge) = walk
            .ledge_ahead(from, toward, farthest, highest)
            .filter(|ledge| toward.dot(ledge.into) >= LEAST_SHARE_HEADED_INTO_IT)
        else {
            return;
        };

        let far = ledge.face.far.max(0.0);
        let there_in = far / speed;

        let gets_over_by_itself = if stands {
            ledge.above_the_feet <= walk.step
        } else {
            goes.y * there_in + gravity * there_in * there_in / 2.0
                > ledge.above_the_feet + CLEARED_IN_A_LEAP_BY
        };
        let rises_for = (ledge.above_the_feet + CLEARED_BY) / METRES_A_SECOND_A_VAULT_RISES;
        let has_to_rise_now = far <= speed * (rises_for + seconds) + STARTED_BEHIND;

        if gets_over_by_itself || !has_to_rise_now {
            return;
        }

        self.vaults = Some(Vault {
            toward,
            speed,
            rises: ((ledge.above_the_feet + CLEARED_BY) / there_in.max(seconds)).clamp(
                METRES_A_SECOND_A_VAULT_RISES,
                METRES_A_SECOND_A_VAULT_RISES_AT_MOST,
            ),
            top: from.y - walk.half_its_height + ledge.above_the_feet,
            left: far + METRES_CARRIED_OVER,
            lasts: 0.0,
            is_up: false,
        });
    }

    pub fn vaults_on(
        &mut self,
        walk: &mut Walk<'_>,
        from: DVec3,
        seconds: f64,
    ) -> Option<(Landed, DVec3)> {
        let vault = self.vaults.as_mut()?;

        let feet = from.y - walk.half_its_height;
        let lacks = if vault.is_up {
            0.0
        } else {
            (vault.top + CLEARED_BY - feet).max(0.0)
        };
        let rises = (lacks / seconds).min(vault.rises);
        let goes = vault.toward * vault.speed;

        let (at, _) = walk.slid(from, (goes + DVec3::Y * rises) * seconds, true);
        let gone = (at - from).dot(vault.toward);

        vault.is_up |= lacks <= 0.0;
        vault.left -= gone;
        vault.lasts += seconds;

        let is_stopped = lacks <= 0.0 && gone < vault.speed * seconds * LEAST_SHARE_OF_THE_WAY_GONE;
        let is_too_long = vault.lasts > LONGEST_VAULT;
        let is_past = vault.left <= 0.0;

        let is_upon_it = lacks <= 0.0 && vault.left <= METRES_CARRIED_OVER - walk.round;
        let lowest = vault.top + walk.half_its_height;

        let ground = is_upon_it
            .then(|| walk.landed(at, LEAST_SNAP))
            .filter(|landed| {
                landed.at.y >= lowest
                    && landed
                        .ground
                        .is_some_and(|hit| walk.can_be_stood_on(&hit, landed.at))
            });

        let is_over = is_upon_it && ground.is_none();

        if is_stopped || is_too_long || is_past || is_over {
            self.vaults = None;
        }

        let rises = if ground.is_some() || is_over {
            0.0
        } else {
            rises
        };
        let goes = if is_stopped { DVec3::ZERO } else { goes };

        Some((
            ground.unwrap_or(Landed { at, ground: None }),
            goes + DVec3::Y * rises,
        ))
    }

    pub fn weight_on_a_wall(&self, walker: &Walker) -> f64 {
        self.on_a_wall.map_or(1.0, |on| {
            let share = (on.ran / f64::from(walker.runs_on_walls)).min(1.0);

            LEAST_WEIGHT_ON_A_WALL + (1.0 - LEAST_WEIGHT_ON_A_WALL) * share * share
        })
    }

    pub fn rises_along_the_wall(&self, rises: f64, seconds: f64) -> f64 {
        let is_caught = self
            .on_a_wall
            .is_some_and(|on| on.ran < SECONDS_A_FALL_IS_CAUGHT_FOR);

        if rises > FASTEST_RISE_ALONG_A_WALL {
            let beyond = rises - FASTEST_RISE_ALONG_A_WALL;

            FASTEST_RISE_ALONG_A_WALL + beyond * (-seconds / SECONDS_TO_HOLD_A_RISE_BACK).exp()
        } else if is_caught && rises < 0.0 {
            rises * (-seconds / SECONDS_TO_CATCH_A_FALL).exp()
        } else {
            rises
        }
    }

    pub fn along_the_wall(
        &self,
        goes: DVec3,
        wanted: DVec3,
        walker: &Walker,
        seconds: f64,
    ) -> Option<DVec3> {
        let on = self.on_a_wall.as_ref()?;
        let speed = level(goes).dot(on.along).max(0.0);
        let most = (wanted.dot(on.along) * MORE_OF_A_WISH_ALONG_A_WALL).clamp(0.0, wanted.length());

        let over = if speed > most {
            f64::from(walker.keeps)
        } else {
            SECONDS_TO_GATHER_PACE_ON_A_WALL
        };

        Some(on.along * (speed + (most - speed) * eased(over, seconds)))
    }

    pub fn runs_on(
        &mut self,
        walk: &mut Walk<'_>,
        walker: &Walker,
        from: DVec3,
        (goes, wanted): (DVec3, DVec3),
        seconds: f64,
    ) -> Option<Landed> {
        let on = self.on_a_wall?;
        let before = walk.met.len();
        let (at, _) = walk.slid(from, goes * seconds, true);

        if goes.y <= 0.0
            && let Some(ground) = walk.ground_among(before, at)
        {
            return Some(Landed {
                at,
                ground: Some(ground),
            });
        }

        let ran = on.ran + seconds;
        let into = straight_into(on.face.facing).unwrap_or(DVec3::ZERO);
        let speed = level(at - from).length() / seconds;

        let face = walk.wall_beside(at, into).filter(|face| {
            let away = wanted.dot(level(face.facing));

            ran < f64::from(walker.runs_on_walls)
                && goes.y >= FASTEST_FALL_CAUGHT_BY_A_WALL
                && wanted != DVec3::ZERO
                && away <= wanted.length() * MOST_OF_A_WISH_AWAY
                && wanted.dot(on.along) > 0.0
                && speed >= LEAST_METRES_A_SECOND_ALONG_A_WALL * SHARE_OF_THAT_KEPT_RUNNING_ON
        });

        if face.is_none() {
            self.leaves_the_wall();

            return Some(Landed { at, ground: None });
        }

        let face = walk.wall_ahead(at, into, on.along).unwrap_or(Meeting {
            far: HELD_A_LITTLE_OFF,
            ..on.face
        });

        let straight = straight_into(face.facing).unwrap_or(into);
        let nearer = (face.far - HELD_A_LITTLE_OFF).min(METRES_A_SECOND_DRAWN_TO_A_WALL * seconds);

        self.on_a_wall = Some(OnAWall {
            face,
            along: on
                .along
                .reject_from_normalized(straight)
                .normalize_or(on.along),
            ran,
        });

        Some(Landed {
            at: walk.nudged(at, into * nearer),
            ground: None,
        })
    }

    pub fn leaves_the_wall(&mut self) {
        if let Some(on) = mem::take(&mut self.on_a_wall) {
            self.left_a_wall = Some(LeftWall {
                facing: level(on.face.facing).normalize_or_zero(),
                ago: 0.0,
                was_kicked: false,
            });
        }
    }

    fn is_another_wall(&self, facing: DVec3) -> bool {
        self.left_a_wall
            .is_none_or(|left| level(facing).normalize_or_zero().dot(left.facing) < ALIKE)
    }

    pub fn finds_a_wall(
        &mut self,
        walk: &Walk<'_>,
        walker: &Walker,
        at: DVec3,
        (goes, wanted): (DVec3, DVec3),
    ) {
        let going = level(goes);
        let speed = going.length();

        if walker.runs_on_walls <= 0.0
            || self.on_a_wall.is_some()
            || self.is_vaulting()
            || speed < LEAST_METRES_A_SECOND_ALONG_A_WALL
            || goes.y < FASTEST_FALL_CAUGHT_BY_A_WALL
            || wanted.dot(going) <= 0.0
        {
            return;
        }

        let toward = going / speed;
        let aside = toward.cross(DVec3::Y);

        let face = [aside, -aside]
            .into_iter()
            .filter(|into| -wanted.dot(*into) <= wanted.length() * MOST_OF_A_WISH_AWAY)
            .filter(|into| walk.wall_beside(at, *into).is_some())
            .filter_map(|into| walk.wall_ahead(at, into, toward))
            .filter(|face| self.is_another_wall(face.facing))
            .min_by(|one, other| one.far.total_cmp(&other.far));

        let Some((face, into)) = face.and_then(|face| Some((face, straight_into(face.facing)?)))
        else {
            return;
        };

        let along = going.reject_from_normalized(into);
        let is_off_the_ground = goes.y >= LEAST_RISE_OF_A_LEAP
            || walk
                .cast(at, DVec3::NEG_Y * LEAST_AIR_UNDER_A_RUN)
                .is_none();

        if is_off_the_ground && along.length() >= speed * LEAST_OF_THE_WAY_ALONG {
            self.on_a_wall = Some(OnAWall {
                face,
                along: along.normalize(),
                ran: 0.0,
            });
        }
    }

    pub fn takes_to_the_wall(&self, goes: DVec3) -> DVec3 {
        self.on_a_wall
            .filter(|on| on.ran == 0.0)
            .map_or(goes, |on| {
                on.along * level(goes).length() + DVec3::Y * goes.y
            })
    }

    pub fn kicks_off(
        &mut self,
        walk: &Walk<'_>,
        walker: &Walker,
        at: DVec3,
        (goes, wanted): (DVec3, DVec3),
    ) -> Option<DVec3> {
        let away = f64::from(walker.kicks_off);
        let speed = self.waits.filter(|_| away > 0.0)?.speed;

        let just_left = self
            .left_a_wall
            .filter(|left| !left.was_kicked && left.ago <= f64::from(walker.leaps_late))
            .map(|left| left.facing);
        let run_on = self.on_a_wall.map(|on| on.face.facing);

        let facing = run_on.or(just_left).or_else(|| {
            let into = level(wanted).try_normalize()?;

            walk.met
                .iter()
                .copied()
                .find(|hit| {
                    hit.facing.y.abs() <= STEEPEST_LEAN_OF_A_WALL && !walk.is_loose(hit.solid)
                })
                .or_else(|| walk.wall_beside(at, into))
                .or_else(|| walk.wall_beside(at, -into))
                .map(|hit| hit.facing)
                .filter(|facing| self.is_another_wall(*facing))
        })?;

        let away_from_it = level(facing).try_normalize()?;
        let along = level(goes).reject_from_normalized(away_from_it);

        *self = Self::kicked_off_what_faces(away_from_it);

        Some(along + away_from_it * away + DVec3::Y * speed)
    }

    fn kicked_off_what_faces(facing: DVec3) -> Self {
        Self {
            left_a_wall: Some(LeftWall {
                facing,
                ago: 0.0,
                was_kicked: true,
            }),
            ..Self::default()
        }
    }

    pub fn kicked_off_an_edge(&mut self, hold: &Hold, walker: &Walker) -> Option<DVec3> {
        let away = f64::from(walker.kicks_off);
        let speed = self
            .waits
            .filter(|_| away > 0.0 && hold.above_the_feet().is_some())?
            .speed;

        *self = Self::kicked_off_what_faces(-hold.into);

        Some(-hold.into * away + DVec3::Y * speed)
    }
}

impl Walk<'_> {
    fn wall_ahead(&self, at: DVec3, into: DVec3, along: DVec3) -> Option<Meeting> {
        let ahead = at + along * METRES_A_WALL_IS_FELT_AHEAD;
        let past_a_corner = ahead + along * (self.round + STARTED_BEHIND);

        let near = self.wall_beside(ahead, into)?;
        let further = self.wall_beside(past_a_corner, into)?;
        let bends = |face: &Meeting| face.facing.dot(along).abs();

        let face = if bends(&further) < bends(&near) {
            further
        } else {
            near
        };

        straight_into(face.facing)
            .is_some_and(|into_it| into_it.dot(into) >= LEAST_ALIKE_AHEAD)
            .then_some(Meeting {
                far: near.far,
                ..face
            })
    }

    pub fn wall_beside(&self, at: DVec3, into: DVec3) -> Option<Meeting> {
        self.cast(at, into * FURTHEST_WALL_RUN_ON).filter(|face| {
            face.facing.y.abs() <= STEEPEST_LEAN_OF_A_WALL && !self.is_loose(face.solid)
        })
    }
}

pub fn furthest_felt(walker: &Walker, goes: DVec3) -> [f64; 2] {
    let speed = level(goes).length();
    let vaulted = f64::from(walker.vaults);

    let ahead = if vaulted > 0.0 && speed >= LEAST_METRES_A_SECOND_TO_VAULT {
        speed * (vaulted + CLEARED_BY) / METRES_A_SECOND_A_VAULT_RISES
    } else {
        0.0
    };
    let beside = if walker.runs_on_walls > 0.0 || walker.kicks_off > 0.0 {
        FURTHEST_WALL_RUN_ON + METRES_A_WALL_IS_FELT_AHEAD + f64::from(walker.width)
    } else {
        0.0
    };

    [ahead.max(beside), vaulted.max(f64::from(walker.reaches))]
}
