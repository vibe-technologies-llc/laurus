mod climbing;
mod fronts;
mod ledges;
mod midstride;
mod nimble;
mod roped;
mod steeped;
mod ushered;

use std::mem;

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    query::{Has, With, Without},
    resource::Resource,
    system::{Commands, Query, Res, ResMut},
    world::{Mut, World},
};
use glam::{DVec3, Vec3};
use laurus_scene::{Clock, Place, Standing, truly_standing};
use rapier3d_f64::prelude::{
    Aabb, Collider, ColliderHandle, QueryFilter, QueryPipeline, Ray, RigidBody, RigidBodyHandle,
};

pub use self::{
    climbing::Held,
    midstride::{Grip, Midstride},
    roped::{
        Dangle, Dangles, METRES_UNDER_ITS_END_ONE_STOPS, OffARope, OnARope, hands_on_a_rope,
        reach_to_a_rope,
    },
    steeped::Steeped,
    ushered::{Ushered, WentThrough},
};
use self::{
    climbing::Hold,
    fronts::{Front, Fronts},
    nimble::{Nimble, furthest_felt},
    roped::{Ropes, hardest_pull},
    steeped::Urge,
};
use crate::{
    around::{Around, Bar, Meeting, Treads},
    as_they_stood::with_bodies_met_where_they_stood,
    form::vector,
    limbs::Limp,
    parts::Walker,
    physics::{Embodied, Moving, Physics, are_legs, is_climbed, let_others_by, wide},
    plane::{Plane, WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE, flat, within_the_plane},
    vehicles::Seating,
};

pub const KEPT_FROM_WHAT_IS_MET: f64 = 0.01;
const STARTED_BEHIND: f64 = 2.0 * KEPT_FROM_WHAT_IS_MET;
const LEAST_SECONDS_TO_GATHER_PACE: f64 = 0.001;
const SECONDS_TO_GATHER_PACE_ON_A_WALL: f64 = 0.08;
pub const SECONDS_TO_GATHER_PACE_IN_THE_AIR: f64 = 0.6;
const SECONDS_TO_GATHER_PACE_IN_WATER: f64 = 0.25;
const LEAST_LIFT_TO_SWIM_ON: f64 = 0.5;
const LEAST_LIFT_TO_STAY_OFF_THE_GROUND: f64 = 0.97;
const METRES_A_SECOND_LETTING_GO: f64 = 1.5;
const MOST_SURFACES_SLID_ALONG: usize = 5;
const LEAST_MOVE: f64 = 1e-6;
const STOOD_OFF_WHAT_LEANS: f64 = 1e-5;
const MOST_SIDES_STOOD_OFF: usize = 3;
const TIMES_STOOD_OFF_EACH_SIDE: usize = 8;
const THE_SAME_SURFACE: f64 = 0.9999;
const LIFTED_OFF_A_SURFACE_MET_AGAIN: f64 = 1e-4;
const MOST_TIMES_PUSHED_OUT: usize = 4;
const LEAST_DEPTH_THAT_MATTERS: f64 = 1e-5;
const LEAST_SNAP: f64 = 0.05;
const LEAST_OF_AN_EDGE_LANDED_ON: f64 = 0.5;
const FELT_FOR_PAST_AN_EDGE: f64 = 0.02;
const FELT_FOR_FROM_ABOVE: f64 = 0.05;
const LEAST_METRES_A_SECOND_TO_RUN_OFF_AN_EDGE: f64 = 3.0;
const LEAST_FALLING_AWAY_OF_AN_EDGE: f64 = 0.02;
pub(crate) const HOLD_OF_A_SOLE: f64 = 0.8;
const LEAST_SPEED_LOOKED_AROUND_FOR: f64 = 6.0;
const SHARE_OF_THE_BODY_DRAWN_UP_OVER: f64 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    OnFoot,
    InTheAir,
    Climbing,
    Swimming,
    Sliding,
    Vaulting,
    Hanging,
    RunningOnAWall,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Walking {
    pub wanted: Vec3,
    pub leaps: f32,
    pub stands: bool,
    pub(crate) steeped: Steeped,
    goes: DVec3,
    ground: Option<ColliderHandle>,
    holds: Option<Hold>,
    rope: Option<OnARope>,
    off_a_rope: Option<OffARope>,
    lets_ropes_be: bool,
    goes_past_ropes: bool,
    swims: bool,
    let_go_of: Option<DVec3>,
    drops: bool,
    is_on_a_platform: bool,
    seems: Option<Seeming>,
    nimble: Nimble,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seeming {
    does: Doing,
    wall: Option<DVec3>,
    rope: Option<OnARope>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct WalkedApart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub struct WalksAlone {
    walker: Entity,
    pushes: bool,
}

struct Walk<'a> {
    queries: QueryPipeline<'a>,
    around: Around,
    fronts: Fronts,
    round: f64,
    half_its_height: f64,
    half_when_low: f64,
    keeps: f64,
    step: f64,
    steepest: f64,
    is_low: bool,
    is_in_a_plane: bool,
    least_gone_to_run_off_an_edge: f64,
    met: Vec<Meeting>,
}

struct Gone {
    now: DVec3,
    met: Vec<Meeting>,
    pushes_at: DVec3,
}

#[derive(Clone, Copy)]
struct Landed {
    at: DVec3,
    ground: Option<Meeting>,
}

struct Leaning {
    away: DVec3,
    falls_away_by: f64,
    furthest: f64,
}

impl Leaning {
    fn new(facing: DVec3, by: DVec3) -> Self {
        let level = facing.with_y(0.0);
        let away = level.normalize_or_zero();
        let came = -away.dot(by);

        Self {
            away,
            falls_away_by: facing.y / level.length(),
            furthest: came.max(KEPT_FROM_WHAT_IS_MET),
        }
    }

    fn stood_off_to_sink(&self, sinks: f64) -> f64 {
        (sinks.max(0.0) * self.falls_away_by + STOOD_OFF_WHAT_LEANS).min(self.furthest)
    }
}

fn off_all(sides: &[Leaning], as_far_as: impl Fn(&Leaning) -> f64) -> DVec3 {
    let mut off = DVec3::ZERO;

    for _ in 0..TIMES_STOOD_OFF_EACH_SIDE {
        for side in sides {
            off += side.away * (as_far_as(side) - side.away.dot(off)).max(0.0);
        }
    }

    off
}

impl Walk<'_> {
    fn looks_around(
        &mut self,
        feet: DVec3,
        goes_by: f64,
        highest_edge: Option<f64>,
        [ahead, highest_ledge]: [f64; 2],
    ) {
        let height = self.half_its_height * 2.0;
        let further = goes_by + self.round + STARTED_BEHIND + ahead;
        let over_the_edge = highest_edge.map_or(0.0, |edge| (edge - feet.y - self.step).max(0.0));
        let over_a_ledge = (highest_ledge + self.half_when_low * 2.0 - height).max(0.0);

        let reach = DVec3::new(self.round, self.step, self.round) + further;
        let head = feet + DVec3::Y * (height + over_the_edge.max(over_a_ledge));

        self.around = Around::within(
            &self.queries,
            [feet - reach, head + reach],
            self.is_in_a_plane,
        );
    }

    fn stands_as_tall_as(&mut self, walker: &Walker) {
        let height = walker.height(walker.is_low);

        self.half_its_height = height / 2.0;
        self.round = walker.round(height);
        self.is_low = walker.is_low;
    }

    fn bar_at(&self, middle: DVec3) -> Bar {
        Bar::upright(middle, self.half_its_height, self.round)
    }

    fn cast(&self, from: DVec3, by: DVec3) -> Option<Meeting> {
        self.cast_as(&self.bar_at(from), by)
    }

    fn cast_as(&self, bar: &Bar, by: DVec3) -> Option<Meeting> {
        let length = by.length();

        if length < LEAST_MOVE {
            return None;
        }

        self.around
            .met(bar, by / length, -STARTED_BEHIND, length, self.keeps)
            .map(|met| Meeting {
                far: met.far.max(-self.keeps),
                ..met
            })
    }

    fn freed(&self, at: DVec3) -> DVec3 {
        let mut at = at;

        for _ in 0..MOST_TIMES_PUSHED_OUT {
            match self.around.deepest(&self.bar_at(at)) {
                Some((facing, depth)) if depth > LEAST_DEPTH_THAT_MATTERS => {
                    at += facing * (depth + self.keeps / 2.0);
                }

                _ => break,
            }
        }

        at
    }

    fn is_walkable(&self, facing: DVec3) -> bool {
        facing.y >= self.steepest
    }

    fn can_be_stood_on(&self, hit: &Meeting, middle: DVec3) -> bool {
        if self.is_walkable(hit.facing) {
            return true;
        }

        if hit.facing.y <= 0.0 {
            return false;
        }

        self.is_walkable_just_past(hit, (hit.at - middle).with_y(0.0).normalize_or_zero())
    }

    fn is_walkable_just_past(&self, hit: &Meeting, away: DVec3) -> bool {
        let above = hit.at + away * FELT_FOR_PAST_AN_EDGE + DVec3::Y * FELT_FOR_FROM_ABOVE;
        let down = Ray::new(vector(above), vector(DVec3::NEG_Y));

        self.queries
            .cast_ray_and_get_normal(&down, FELT_FOR_FROM_ABOVE * 2.0, false)
            .is_some_and(|(_, felt)| self.is_walkable(wide(felt.normal)))
    }

    fn is_among_platforms(&self, middle: DVec3) -> bool {
        self.around
            .is_among_platforms(&Bar::upright(middle, self.half_its_height, self.round))
    }

    fn is_loose(&self, solid: ColliderHandle) -> bool {
        self.queries
            .colliders
            .get(solid)
            .and_then(|solid| self.queries.bodies.get(solid.parent()?))
            .is_some_and(|body| body.is_dynamic())
    }

    fn slid(&mut self, from: DVec3, by: DVec3, climbs: bool) -> (DVec3, DVec3) {
        let mut at = from;
        let mut left = by;
        let mut along: Vec<DVec3> = Vec::new();

        for _ in 0..MOST_SURFACES_SLID_ALONG {
            let Some(hit) = self.cast(at, left) else {
                return (at + left, left);
            };

            let toward = left.normalize_or_zero();
            let gone = (at - from).dot(toward).max(0.0);
            let far = hit.far.max(-gone);

            let is_nearer_by = (hit.far - far) * toward.dot(hit.facing);

            at += toward * far;
            left -= toward * far;

            if is_nearer_by > LEAST_MOVE {
                at = self.nudged(at, hit.facing * is_nearer_by);
            }

            let facing = if climbs || self.is_walkable(hit.facing) {
                hit.facing
            } else {
                hit.facing.with_y(0.0).normalize_or(hit.facing)
            };

            self.met.push(hit);
            left = left.reject_from_normalized(facing);

            for other in &along {
                if left.dot(*other) < 0.0 {
                    let between = facing.cross(*other).normalize_or_zero();

                    left = left.project_onto_normalized(between);
                }
            }

            if left.dot(by) <= 0.0 && !climbs {
                return (at, DVec3::ZERO);
            }

            let is_met_again = along
                .iter()
                .any(|other| facing.dot(*other) > THE_SAME_SURFACE);

            at = if is_met_again {
                self.nudged(at, hit.facing * LIFTED_OFF_A_SURFACE_MET_AGAIN)
            } else {
                at + hit.facing * LEAST_MOVE
            };
            along.push(facing);
        }

        (at, left)
    }

    fn nudged(&self, from: DVec3, by: DVec3) -> DVec3 {
        let far = self
            .cast(from, by)
            .map_or(by.length(), |hit| hit.far.clamp(0.0, by.length()));

        from + by.normalize_or_zero() * far
    }

    fn landed(&self, from: DVec3, down: f64) -> Landed {
        let ground = self.cast(from, DVec3::NEG_Y * down);
        let at = from - DVec3::Y * ground.map_or(0.0, |hit| hit.far);

        Landed { at, ground }
    }

    fn side_leant_on(&self, landed: &Landed) -> Option<DVec3> {
        landed
            .ground
            .filter(|hit| hit.facing.y > 0.0 && !self.can_be_stood_on(hit, landed.at))
            .map(|hit| hit.facing)
    }

    fn landed_beside_what_leans(&self, from: DVec3, by: DVec3, down: f64) -> Landed {
        let landed = self.landed(from, down);

        let mut beside = landed;
        let mut sides: Vec<Leaning> = Vec::new();

        while let Some(facing) = self.side_leant_on(&beside) {
            if sides.len() == MOST_SIDES_STOOD_OFF {
                return landed;
            }

            sides.push(Leaning::new(facing, by));
            beside = self.landed(
                self.nudged(from, off_all(&sides, |side| side.furthest)),
                down,
            );
        }

        let Some(ground) = beside.ground.filter(|_| !sides.is_empty()) else {
            return landed;
        };

        let sinks_off_it = from.y - beside.at.y;
        let falls_toward_it = ground.facing.dot((from - beside.at).with_y(0.0)) / ground.facing.y;

        let sinks = sinks_off_it + falls_toward_it.max(0.0);

        let hair = off_all(&sides, |side| side.stood_off_to_sink(sinks));
        let nearest = self.landed(self.nudged(from, hair), down);

        if self.side_leant_on(&nearest).is_none() {
            nearest
        } else {
            beside
        }
    }

    fn on_foot(&mut self, from: DVec3, by: DVec3) -> Landed {
        let before = self.met.len();
        let (low, _) = self.slid(from, by, false);
        let was_stopped = self.met.len() > before;

        if was_stopped && self.step > 0.0 {
            let up = self
                .cast(from, DVec3::Y * self.step)
                .map_or(self.step, |hit| hit.far);
            let met_below = self.met.len();
            let (high, _) = self.slid(from + DVec3::Y * up, by, false);

            self.met.truncate(met_below);

            let landed = self.landed(high, up + self.step);
            let gains = (high - low).dot(by) > LEAST_MOVE * by.length();
            let highest = from.y - self.half_its_height + self.step + STARTED_BEHIND;

            let holds = landed.ground.is_some_and(|hit| {
                hit.at.y <= highest
                    && self.can_be_stood_on(&hit, landed.at)
                    && !self.is_loose(hit.solid)
            });

            if gains && holds {
                self.met.truncate(before);

                return landed;
            }
        }

        let landed = self.landed_beside_what_leans(low, by, self.step.max(LEAST_SNAP));

        if landed.ground.is_some_and(|hit| {
            self.can_be_stood_on(&hit, landed.at) && !self.is_run_off(&hit, low, by)
        }) {
            landed
        } else {
            Landed {
                at: low,
                ground: None,
            }
        }
    }

    fn is_run_off(&self, hit: &Meeting, at: DVec3, by: DVec3) -> bool {
        let gone = by.with_y(0.0).length();
        let toward = by.with_y(0.0).normalize_or_zero();

        if gone < self.least_gone_to_run_off_an_edge
            || hit.facing.dot(toward) < LEAST_FALLING_AWAY_OF_AN_EDGE
        {
            return false;
        }

        if self.is_walkable_just_past(hit, toward) {
            return false;
        }

        let further = at + toward * (self.round + STARTED_BEHIND);
        let ahead = self.landed(further, self.step.max(self.round));

        !ahead
            .ground
            .is_some_and(|hit| self.can_be_stood_on(&hit, ahead.at))
    }

    fn off_the_ground(&mut self, from: DVec3, by: DVec3, lands: bool) -> Landed {
        let before = self.met.len();
        let (at, _) = self.slid(from, by, true);

        let ground = if lands {
            self.ground_among(before, at)
        } else {
            None
        };

        Landed { at, ground }
    }
}

fn is_on_the_ground(does: Doing) -> bool {
    matches!(does, Doing::OnFoot | Doing::Sliding)
}

fn seconds_to_gather_pace_on_foot(walker: &Walker) -> f64 {
    f64::from(walker.gathers).max(LEAST_SECONDS_TO_GATHER_PACE)
}

impl Walking {
    pub fn does(&self) -> Doing {
        if let Some(Seeming { does, .. }) = self.seems {
            does
        } else if self.nimble.is_vaulting() {
            Doing::Vaulting
        } else if self.nimble.wall().is_some() {
            Doing::RunningOnAWall
        } else if self
            .holds
            .is_some_and(|hold| hold.above_the_feet().is_some())
        {
            Doing::Hanging
        } else if self.holds.is_some() || self.rope.is_some() {
            Doing::Climbing
        } else if self.nimble.slides() {
            Doing::Sliding
        } else if self.stands {
            Doing::OnFoot
        } else if self.swims {
            Doing::Swimming
        } else {
            Doing::InTheAir
        }
    }

    pub(crate) fn stands_on(&self) -> Option<ColliderHandle> {
        self.ground.filter(|_| self.stands)
    }

    pub fn goes(&self) -> DVec3 {
        self.goes
    }

    #[must_use]
    pub fn seeming(self, does: Doing, goes: DVec3, wall: Option<DVec3>) -> Self {
        Self {
            stands: is_on_the_ground(does),
            seems: Some(Seeming {
                does,
                wall,
                rope: None,
            }),
            goes,
            ..self
        }
    }

    #[must_use]
    pub fn put_right(self, does: Doing, goes: DVec3) -> Self {
        let held = |hold: &Hold| match does {
            Doing::Climbing => hold.above_the_feet().is_none(),
            Doing::Hanging => hold.above_the_feet().is_some(),
            _ => false,
        };

        Self {
            stands: is_on_the_ground(does),
            swims: does == Doing::Swimming,
            holds: self.holds.filter(held),
            rope: self.rope.filter(|_| does == Doing::Climbing),
            nimble: self.nimble.put_right(does),
            seems: None,
            goes,
            ..self
        }
    }

    #[must_use]
    pub fn steeped_as(self, other: &Self) -> Self {
        Self {
            steeped: other.steeped,
            ..self
        }
    }

    pub fn wall(&self) -> Option<DVec3> {
        if let Some(Seeming { wall, .. }) = self.seems {
            return wall;
        }

        self.nimble
            .wall()
            .map(|wall| wall.facing)
            .or_else(|| self.holds.map(|hold| -hold.into))
            .or_else(|| self.rope.map(|on| -on.into))
    }

    pub(crate) fn bearer(&self) -> Option<ColliderHandle> {
        self.holds
            .map(|hold| hold.solid)
            .or_else(|| self.nimble.wall().map(|wall| wall.solid))
            .or(self.ground)
    }

    pub fn is_pulled_up(&self) -> bool {
        self.holds.is_some_and(|hold| {
            hold.above_the_feet().is_some() && hold.is_pulled_up_by(self.wanted.as_dvec3())
        })
    }

    fn is_shoved(&mut self, by: DVec3, is_seen_from_above: bool) {
        if self.holds.is_some() {
            return;
        }

        self.goes += if self.stands && !is_seen_from_above {
            by.with_y(0.0)
        } else {
            by
        };
    }

    fn stays_in_the_plane(&mut self) {
        self.wanted = flat(self.wanted);
        self.goes = within_the_plane(self.goes);
    }

    fn gathers_pace_over_the_plane(&mut self, walker: &Walker, seconds: f64) {
        let held = DVec3::new(1.0, 1.0, 0.0) / seconds_to_gather_pace_on_foot(walker);
        let urge = Urge {
            toward: self.wanted.as_dvec3() * held,
            held,
        };

        *self = Self {
            wanted: self.wanted,
            stands: true,
            goes: urge.moves(self.goes, seconds),
            ..Self::default()
        };
    }

    pub fn is_thrown(&mut self, velocity: Vec3) {
        *self = Self {
            wanted: self.wanted,
            goes: velocity.as_dvec3(),
            ..Self::default()
        };
    }

    pub(crate) fn faces(&self, walker: &Walker) -> DVec3 {
        let [width, height] = [walker.width, walker.height].map(f64::from);

        if self.swims {
            DVec3::splat(width * width)
        } else {
            DVec3::new(width * height, width * width, width * height)
        }
    }

    pub fn is_set_down(&mut self) {
        self.sits();
    }

    fn sits(&mut self) {
        *self = Self {
            stands: true,
            ..Self::default()
        };
    }

    fn lets_go(&mut self, walker: &Walker) {
        let wanted = self.wanted.as_dvec3();

        if self.stands || self.swims || self.let_go_of.is_some_and(|into| wanted.dot(into) <= 0.0) {
            self.let_go_of = None;
        }

        if let Some(hold) = self.holds.filter(|hold| hold.above_the_feet().is_some()) {
            self.nimble
                .is_asked_to_leap(f64::from(mem::take(&mut self.leaps)), walker);

            if walker.crouches {
                self.holds = None;
                self.let_go_of = Some(hold.into);
                self.goes = DVec3::ZERO;
            } else if !hold.is_pulled_up_by(wanted)
                && let Some(goes) = self.nimble.kicked_off_an_edge(&hold, walker)
            {
                self.holds = None;
                self.let_go_of = Some(hold.into);
                self.goes = goes;
            }
        } else if let Some(hold) = self.holds
            && self.leaps > 0.0
        {
            let up = f64::from(mem::take(&mut self.leaps));

            self.holds = None;
            self.let_go_of = Some(hold.is_let_go_of_until_away_from());
            self.goes = if !hold.is_in_front() {
                -hold.into * METRES_A_SECOND_LETTING_GO
            } else if wanted.y < 0.0 {
                DVec3::ZERO
            } else {
                wanted.with_y(up)
            };
        } else if self
            .holds
            .is_some_and(|hold| hold.lets_go_by_itself(wanted))
        {
            self.holds = None;
        }
    }

    fn is_lifted_by(&mut self, steeped: &Steeped) {
        let least = if self.swims {
            LEAST_LIFT_TO_SWIM_ON
        } else {
            1.0
        };

        self.swims = self.holds.is_none() && steeped.water.is_some() && steeped.lifts >= least;

        if self.swims {
            self.stands = false;
        }
    }

    fn swimming(&self, steeped: &Steeped, gravity: f64) -> Urge {
        let effort = 1.0 / SECONDS_TO_GATHER_PACE_IN_WATER;

        let mut wanted = self.wanted.as_dvec3();

        let keeps_its_depth = steeped.is_under && wanted != DVec3::ZERO;
        let weighs = if keeps_its_depth {
            0.0
        } else {
            gravity * (1.0 - steeped.lifts)
        };

        if !steeped.is_under {
            wanted.y = wanted.y.min(0.0);
        }

        Urge {
            toward: (steeped.flows() + wanted) * effort + steeped.carried + DVec3::Y * weighs,
            held: steeped.held + effort,
        }
    }

    fn seconds_to_gather_pace(&self, walker: &Walker) -> f64 {
        if self.stands {
            seconds_to_gather_pace_on_foot(walker)
        } else {
            SECONDS_TO_GATHER_PACE_IN_THE_AIR
        }
    }

    fn on_its_legs(&self, steeped: &Steeped, wanted: DVec3, over: f64, gravity: f64) -> Urge {
        let effort = DVec3::new(1.0, 0.0, 1.0) / over;
        let weighs = gravity * (1.0 - steeped.lifts);

        let soles_hold = self.stands
            && wanted == DVec3::ZERO
            && steeped.carried.with_y(0.0).length() <= -weighs * HOLD_OF_A_SOLE;
        let carried = if soles_hold {
            DVec3::ZERO
        } else {
            steeped.carried
        };

        Urge {
            toward: wanted * effort + carried + DVec3::Y * weighs,
            held: steeped.held + effort,
        }
    }

    fn is_asked_to_drop(&mut self, walker: &Walker) {
        let wants_down = self.wanted.y < 0.0 || walker.crouches;

        if self.stands && self.is_on_a_platform && wants_down && self.nimble.forgets_a_leap() {
            self.drops = true;
            self.stands = false;
        }
    }

    fn gathers(&mut self, walker: &Walker, steeped: &Steeped, seconds: f64, gravity: f64) {
        self.seems = None;
        self.lets_go(walker);
        self.turns_from_the_rope_it_left();
        self.is_lifted_by(steeped);
        self.nimble
            .is_asked_to_leap(f64::from(mem::take(&mut self.leaps)), walker);
        self.is_asked_to_drop(walker);

        if let Some(hold) = self.holds {
            if hold.above_the_feet().is_some() {
                self.goes.y += gravity * seconds;
            }

            return;
        }

        if self.swims {
            self.nimble = Nimble::default();
        }

        let wanted = self.wanted.as_dvec3().with_y(0.0);
        let falls = gravity * self.nimble.weight_on_a_wall(walker);

        let goes = if self.swims {
            self.swimming(steeped, gravity).moves(self.goes, seconds)
        } else if let Some(along) = self
            .nimble
            .along_the_wall(self.goes, wanted, walker, seconds)
        {
            let rises = self.nimble.rises_along_the_wall(self.goes.y, seconds);

            along.with_y(rises + falls * seconds)
        } else if self.stands && self.nimble.slides() {
            self.nimble
                .slid(self.goes, wanted, walker, -gravity, seconds)
        } else {
            let over = self.seconds_to_gather_pace(walker);
            let kept = self
                .keeps_the_speed_of_a_swing(wanted)
                .unwrap_or_else(|| self.nimble.kept(self.goes, wanted, walker, over, seconds));

            self.on_its_legs(steeped, kept, over, gravity)
                .moves(self.goes, seconds)
        };

        let leaps = if self.swims {
            None
        } else {
            self.nimble.leaps(self.stands, walker)
        };
        let stands_still = if self.stands { 0.0 } else { goes.y };

        let up = leaps.unwrap_or(stands_still);

        self.stands &= up <= 0.0;
        self.goes = goes.with_y(up);
    }

    fn goes_on(
        &mut self,
        walk: &mut Walk<'_>,
        walker: &Walker,
        from: DVec3,
        by: DVec3,
        seconds: f64,
        steeped: &Steeped,
    ) -> Landed {
        let wanted = self.wanted.as_dvec3().with_y(0.0);

        if let Some((landed, goes)) = self.nimble.vaults_on(walk, from, seconds) {
            self.goes = goes;

            landed
        } else if let Some(landed) =
            self.nimble
                .runs_on(walk, walker, from, (self.goes, wanted), seconds)
        {
            landed
        } else if let Some(hold) = self.holds
            && let Some(above_the_feet) = hold.above_the_feet()
        {
            let highest = f64::from(walker.reaches);
            let (landed, holds) = walk.hangs(
                from,
                &hold,
                above_the_feet,
                (wanted, self.goes.y, highest),
                seconds,
            );

            self.holds = holds;
            self.goes = (landed.at - from) / seconds;

            landed
        } else if let Some(hold) = self.holds.filter(Hold::is_in_front) {
            let (landed, holds) =
                walk.climbs_in_front(from, &hold, self.wanted.as_dvec3(), seconds);

            self.holds = holds;
            self.goes = (landed.at - from) / seconds;

            landed
        } else if let Some(hold) = self.holds {
            let rises = hold.speed(self.wanted.as_dvec3()) * seconds;
            let (landed, holds) = walk.climbs(from, &hold, rises);

            self.holds = holds;
            self.goes = (landed.at - from) / seconds;

            landed
        } else if !self.stands {
            let comes_ashore = self.swims && steeped.lifts < LEAST_LIFT_TO_STAY_OFF_THE_GROUND;

            walk.off_the_ground(from, by, by.y <= 0.0 || comes_ashore)
        } else if walk.is_low && !self.nimble.slides() {
            walk.on_foot_and_kept_from_edges(from, by)
        } else {
            walk.on_foot(from, by)
        }
    }

    fn finds_a_hold(
        &mut self,
        walk: &Walk<'_>,
        walker: &Walker,
        landed: &Landed,
        by: DVec3,
        highest_edge: Option<f64>,
        steeped: &Steeped,
    ) {
        let is_carried = self.nimble.is_vaulting() || self.nimble.wall().is_some();
        let walked_off = self.stands && landed.ground.is_none() && !is_carried;
        let is_kept_off = self.swims && steeped.lifts >= LEAST_LIFT_TO_STAY_OFF_THE_GROUND;

        self.ground = landed.ground.filter(|_| !is_kept_off).map(|hit| hit.solid);
        self.stands = self.ground.is_some();
        self.swims &= !self.stands;
        self.is_on_a_platform = self
            .ground
            .is_some_and(|ground| walk.is_passed_through(ground));
        self.drops &= !self.stands && walk.is_among_platforms(landed.at);

        if self.holds.is_none() && !is_carried {
            let may_climb = self.let_go_of.is_none();
            let wanted = self.wanted.as_dvec3();

            self.holds = walk
                .held_ahead(landed.at, wanted, highest_edge, may_climb)
                .filter(|hold| !self.stands || hold.speed(wanted) > 0.0)
                .or_else(|| {
                    may_climb
                        .then(|| walk.held_in_front(landed.at, wanted, self.ground))
                        .flatten()
                })
                .or_else(|| {
                    walked_off
                        .then(|| walk.held_behind(landed.at, by))
                        .flatten()
                })
                .or_else(|| {
                    let is_free = !self.stands && !self.swims && !walker.crouches && may_climb;

                    is_free
                        .then(|| walk.grasped(landed.at, wanted, f64::from(walker.reaches)))
                        .flatten()
                });
        }

        if self.holds.is_some() {
            self.stands = false;
            self.swims = false;
        }
    }

    fn goes_at_most(&self, walker: &Walker) -> f64 {
        let least = if walker.vaults > 0.0 || walker.reaches > 0.0 {
            LEAST_SPEED_LOOKED_AROUND_FOR
        } else {
            0.0
        };

        self.goes.length().max(least)
    }

    fn sets_about_a_vault(
        &mut self,
        walk: &Walk<'_>,
        walker: &Walker,
        from: DVec3,
        falls: f64,
        seconds: f64,
    ) {
        if walker.crouches || self.holds.is_some() || self.swims {
            return;
        }

        self.nimble.begins_to_vault(
            walk,
            walker,
            from,
            (self.goes, self.wanted.as_dvec3().with_y(0.0)),
            (self.stands, falls, seconds),
        );
    }

    fn is_drawn_up(&self, walk: &Walk<'_>) -> bool {
        self.nimble.is_vaulting()
            || self
                .holds
                .and_then(|hold| hold.above_the_feet())
                .is_some_and(|above_the_feet| {
                    above_the_feet <= walk.half_when_low * 2.0 * SHARE_OF_THE_BODY_DRAWN_UP_OVER
                })
    }

    fn is_led_by_a_hold(&self) -> bool {
        self.holds.is_some() || self.rope.is_some() || self.nimble.is_vaulting()
    }

    fn ends_the_step(&mut self, walker: &Walker, landed: &Landed, seconds: f64) {
        let is_held = self.holds.is_some() || self.rope.is_some() || self.swims;

        self.nimble
            .ends_the_step(walker, landed, self.goes, seconds, is_held);
    }

    fn is_stopped_by(&mut self, met: &[Meeting]) {
        for hit in met {
            let into = self.goes.dot(hit.facing).min(0.0);

            if !self.stands {
                self.goes -= hit.facing * into;
            }
        }
    }

    fn goes_as_far_as_it_went(&mut self, went: DVec3, seconds: f64) {
        self.goes = went.with_y(0.0) / seconds;
    }

    fn takes_to_a_wall(&mut self, walk: &Walk<'_>, walker: &Walker, at: DVec3) {
        if self.holds.is_some() || self.rope.is_some() || self.stands || self.swims {
            return;
        }

        let wanted = self.wanted.as_dvec3().with_y(0.0);

        self.nimble
            .finds_a_wall(walk, walker, at, (self.goes, wanted));
        self.goes = self.nimble.takes_to_the_wall(self.goes);

        if let Some(goes) = self.nimble.kicks_off(walk, walker, at, (self.goes, wanted)) {
            self.goes = goes;
        }
    }
}

type BodyKind = fn(&RigidBody) -> bool;
type IsMet = &'static dyn Fn(ColliderHandle, &Collider) -> bool;

fn is_no_walker(_: ColliderHandle, solid: &Collider) -> bool {
    !are_legs(solid.user_data)
}

fn is_no_walker_who_lets_by(_: ColliderHandle, solid: &Collider) -> bool {
    !let_others_by(solid.user_data)
}

impl Physics {
    fn others_than(&self, walker: RigidBodyHandle) -> QueryPipeline<'_> {
        self.world
            .query_pipeline_with_filter(self.what_stops(walker))
    }

    fn others_met_by(&self, walker: RigidBodyHandle, lets_by: bool) -> QueryPipeline<'_> {
        let is_met: IsMet = if lets_by {
            &is_no_walker
        } else {
            &is_no_walker_who_lets_by
        };

        self.world.query_pipeline_with_filter(QueryFilter {
            predicate: self.plane.map(|_| is_met),
            ..self.what_stops(walker)
        })
    }

    fn what_stops<'a>(&self, walker: RigidBodyHandle) -> QueryFilter<'a> {
        QueryFilter::new()
            .exclude_sensors()
            .exclude_rigid_body(walker)
            .groups(self.meets(walker))
    }

    fn climbed_in_front(&self, walker: RigidBodyHandle, [least, most]: [DVec3; 2]) -> Fronts {
        let is_one =
            |_: ColliderHandle, solid: &Collider| solid.is_sensor() && is_climbed(solid.user_data);
        let filter = QueryFilter::new()
            .exclude_rigid_body(walker)
            .groups(self.meets(walker))
            .predicate(&is_one);

        Fronts::of(
            self.world
                .query_pipeline_with_filter(filter)
                .intersect_aabb_conservative(Aabb::new(vector(least), vector(most)))
                .map(|(solid, front)| Front {
                    solid,
                    shape: front.shared_shape().clone(),
                    pose: *front.position(),
                }),
        )
    }

    fn velocity_of(&self, solid: ColliderHandle, at: DVec3, is_heeded: BodyKind) -> DVec3 {
        self.world
            .colliders
            .get(solid)
            .and_then(|solid| self.world.bodies.get(solid.parent()?))
            .filter(|body| is_heeded(body))
            .map_or(DVec3::ZERO, |body| wide(body.velocity_at_point(vector(at))))
    }

    fn carries(&self, walking: &Walking, at: DVec3) -> DVec3 {
        let held = walking
            .holds
            .map(|hold| hold.solid)
            .or_else(|| walking.nimble.wall().map(|wall| wall.solid));

        match (held, walking.ground) {
            (Some(solid), _) => self.velocity_of(solid, at, |_| true),

            (None, Some(ground)) if walking.stands => {
                self.velocity_of(ground, at, RigidBody::is_kinematic)
            }

            _ => DVec3::ZERO,
        }
    }

    fn treads(&self, walking: &Walking, walk: &mut Walk<'_>, middle: DVec3, seconds: f64) {
        if walking.holds.as_ref().is_some_and(Hold::is_in_front) {
            walk.around.passes_every_platform();

            return;
        }

        walk.around.treads(
            &Treads {
                from: Bar::upright(middle, walk.half_its_height, walk.round),
                stands_on: walking.ground.filter(|_| walking.stands),
                drops: walking.drops,
            },
            |solid| self.velocity_of(solid, middle, |_| true).y * seconds,
        );
    }

    fn walk_of(&self, walker: &Walker, body: RigidBodyHandle) -> Walk<'_> {
        let upright = walker.height(false);

        Walk {
            queries: self.others_met_by(body, walker.lets_by),
            around: Around::default(),
            fronts: Fronts::default(),
            round: walker.round(upright),
            half_its_height: upright / 2.0,
            half_when_low: walker.height(true) / 2.0,
            keeps: KEPT_FROM_WHAT_IS_MET,
            step: f64::from(walker.step),
            steepest: f64::from(walker.slope).to_radians().cos(),
            is_low: false,
            is_in_a_plane: self.plane.is_some(),
            least_gone_to_run_off_an_edge: f64::INFINITY,
            met: Vec::new(),
        }
    }

    fn gone_on_legs(
        &self,
        walking: &mut Walking,
        walker: &mut Mut<'_, Walker>,
        (body, ropes): (RigidBodyHandle, &Ropes<'_>),
        stood: DVec3,
        seconds: f64,
        steeped: &Steeped,
    ) -> Gone {
        let falls = self.world.gravity.y * f64::from(walker.gravity);

        walking.gathers(walker, steeped, seconds, falls);

        let upright = walker.height(false);
        let feet = stood + self.carries(walking, stood) * seconds;

        let mut walk = Walk {
            least_gone_to_run_off_an_edge: if walker.leaps_late > 0.0 {
                LEAST_METRES_A_SECOND_TO_RUN_OFF_AN_EDGE * seconds
            } else {
                f64::INFINITY
            },
            ..self.walk_of(walker, body)
        };

        let highest_edge = steeped
            .water
            .filter(|_| walking.swims && !steeped.is_under)
            .map(|surface| walk.highest_edge_out_of(surface));

        walk.looks_around(
            feet,
            walking.goes_at_most(walker) * seconds,
            highest_edge,
            furthest_felt(walker, walking.goes),
        );

        if self.plane.is_some() {
            let reach = DVec3::splat(upright + walking.goes_at_most(walker) * seconds);

            walk.fronts = self.climbed_in_front(body, [feet - reach, feet + reach]);
            walk.around.has_tops(walk.fronts.tops_under(feet));
        }

        if walker.vaults > 0.0 && !walker.is_low {
            let from = walk.freed(feet + DVec3::Y * walk.half_its_height);

            walking.sets_about_a_vault(&walk, walker, from, falls, seconds);
        }

        let is_low = walker.crouches && !walking.swims
            || walking.is_drawn_up(&walk)
            || walker.is_low && !walk.has_room(feet + DVec3::Y * walk.half_its_height);

        if walker.is_low != is_low {
            walker.is_low = is_low;
        }

        walk.stands_as_tall_as(walker);

        let to_the_middle = DVec3::Y * walk.half_its_height;

        self.treads(walking, &mut walk, feet + to_the_middle, seconds);

        let from = walk.freed(feet + to_the_middle);
        let by = walking.goes * seconds;

        let landed = walking.goes_on(&mut walk, walker, from, by, seconds, steeped);

        walking.finds_a_hold(&walk, walker, &landed, by, highest_edge, steeped);
        walking.finds_a_rope(
            ropes,
            walker,
            landed.at - to_the_middle,
            self.plane.is_some(),
        );

        let met = mem::take(&mut walk.met);
        let now = landed.at - to_the_middle;

        if !walking.is_led_by_a_hold() {
            walking.is_stopped_by(&met);
        }

        let pushes_at = if walking.stands {
            walking.goes.with_y(0.0)
        } else {
            walking.goes
        };

        if walking.stands && walker.keeps > 0.0 {
            walking.goes_as_far_as_it_went(landed.at - from, seconds);
        }

        walk.met = met;
        walking.takes_to_a_wall(&walk, walker, landed.at);
        walking.ends_the_step(walker, &landed, seconds);

        let met = walk.met;

        if walking.stands {
            walking.goes.y = 0.0;
        }

        Gone {
            now,
            met,
            pushes_at,
        }
    }

    fn gone_over_the_plane(
        &self,
        walking: &mut Walking,
        walker: &Walker,
        body: RigidBodyHandle,
        stood: DVec3,
        seconds: f64,
    ) -> Gone {
        let round = f64::from(walker.width) / 2.0;

        let mut walk = Walk {
            queries: self.others_than(body),
            around: Around::default(),
            fronts: Fronts::default(),
            round,
            half_its_height: round,
            half_when_low: round,
            keeps: KEPT_FROM_WHAT_IS_MET,
            step: 0.0,
            steepest: 1.0,
            is_low: false,
            is_in_a_plane: true,
            least_gone_to_run_off_an_edge: f64::INFINITY,
            met: Vec::new(),
        };

        walking.gathers_pace_over_the_plane(walker, seconds);
        walk.looks_around(stood, walking.goes.length() * seconds, None, [0.0; 2]);

        let pushes_at = walking.goes;
        let from = walk.freed(stood);
        let (now, _) = walk.slid(from, walking.goes * seconds, true);

        walking.goes = (now - from) / seconds;

        Gone {
            now,
            met: walk.met,
            pushes_at,
        }
    }

    fn is_pushed(&mut self, hit: &Meeting, most: f64, velocity: DVec3, kilograms: f64) {
        let Some(body) = self
            .world
            .colliders
            .get(hit.solid)
            .and_then(|solid| solid.parent())
            .and_then(|body| self.world.bodies.get_mut(body))
            .filter(|body| body.is_dynamic())
        else {
            return;
        };

        let into = -hit.facing;
        let closing = (velocity - wide(body.velocity_at_point(vector(hit.at)))).dot(into);
        let shared = kilograms * body.mass() / (kilograms + body.mass());

        if closing > 0.0 {
            body.apply_impulse_at_point(
                vector(into * (closing * shared).min(most)),
                vector(hit.at),
                true,
            );
        }
    }
}

fn is_stood_apart(body: &mut RigidBody, at: DVec3, is_seated: bool) {
    if body.is_enabled() == is_seated {
        body.set_translation(vector(at), true);
        body.set_enabled(!is_seated);
    }

    body.set_next_kinematic_translation(vector(at));
}

type Walkers<'a> = (
    Entity,
    &'a mut Walker,
    &'a mut Walking,
    &'a mut Moving,
    &'a mut Embodied,
    Has<WalkedApart>,
    Option<&'a Ushered>,
    Option<&'a mut WentThrough>,
);

type BodiesOfNoWalker<'w, 's> = Query<'w, 's, &'static Embodied, Without<Walker>>;

type SeatsLimpAndBodies<'w, 's> = (
    Query<'w, 's, (), With<Seating>>,
    Query<'w, 's, (), With<Limp>>,
    BodiesOfNoWalker<'w, 's>,
);

pub fn walks_alone(world: &mut World, walker: Entity) {
    is_walked(
        world,
        WalksAlone {
            walker,
            pushes: true,
        },
    );
}

pub fn walks_over_again(world: &mut World, walker: Entity, others_stood: &EntityHashMap<Place>) {
    with_bodies_met_where_they_stood(world, others_stood, |world| {
        is_walked(
            world,
            WalksAlone {
                walker,
                pushes: false,
            },
        );
    });
}

fn is_walked(world: &mut World, alone: WalksAlone) {
    world.insert_resource(alone);

    if let Err(error) = world.run_system_cached(walkers_walk) {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            "a walker could not be walked alone"
        );
    }

    world.remove_resource::<WalksAlone>();
}

pub fn walkers_walk(
    mut physics: ResMut<'_, Physics>,
    (clock, alone, dangles): (
        Res<'_, Clock>,
        Option<Res<'_, WalksAlone>>,
        Option<Res<'_, Dangles>>,
    ),
    mut walkers: Query<'_, '_, Walkers<'_>>,
    mut places: Query<'_, '_, &mut Place>,
    above: Query<'_, '_, &ChildOf>,
    (seats, limp, bodies): SeatsLimpAndBodies<'_, '_>,
    mut commands: Commands<'_, '_>,
) {
    let seconds = clock.passed.as_secs_f64();
    let is_seen_from_above = physics.plane.is_some_and(Plane::is_seen_from_above);
    let weighs = if is_seen_from_above {
        WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE
    } else {
        physics.world.gravity.y.abs()
    };
    let pushes = alone.as_ref().is_none_or(|alone| alone.pushes);
    let is_underfoot = |hit: &Meeting| !is_seen_from_above && hit.facing.abs_diff_eq(DVec3::Y, 0.5);

    if seconds == 0.0 {
        return;
    }

    let no_ropes = Dangles::default();
    let ropes = dangles.as_deref().unwrap_or(&no_ropes);
    let mut held_by = EntityHashMap::default();

    if !ropes.0.is_empty() {
        for (entity, _, walking, ..) in &walkers {
            if let Some(on) = walking.on_a_rope() {
                held_by.entry(on.rope).or_insert(entity);
            }
        }
    }

    for (
        entity,
        mut walker,
        mut walking,
        mut moving,
        mut embodied,
        is_apart,
        ushered,
        mut went_through,
    ) in &mut walkers
    {
        let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);
        let is_seated = above_it(entity).is_some_and(|seat| seats.contains(seat));
        let waits = alone
            .as_ref()
            .map_or(is_apart, |alone| alone.walker != entity);

        if waits && (!is_apart || limp.contains(entity)) {
            continue;
        }

        let parent = above_it(entity).map_or_else(Standing::default, |parent| {
            truly_standing(parent, |entity| places.get(entity).ok().cloned(), above_it)
        });
        let Ok(mut place) = places.get_mut(entity) else {
            continue;
        };

        let mut stood = physics.felt_at(parent.with(&place).at);

        if waits {
            if let Some(body) = physics.world.bodies.get_mut(embodied.body) {
                is_stood_apart(body, stood, is_seated);
            }

            continue;
        }

        let steeped = mem::take(&mut walking.steeped);
        let kilograms = f64::from(walker.kilograms);
        let sits = is_seated || limp.contains(entity);

        if let Some(body) = physics.world.bodies.get_mut(embodied.body)
            && body.is_enabled() == sits
        {
            body.set_translation(vector(stood), true);
            body.set_enabled(!sits);
        }

        let goes_through = !sits && ushered.is_some_and(|ushered| ushered.through);

        if goes_through || went_through.is_some() {
            physics.meets_nothing_while(embodied.body, goes_through);
        }

        if !goes_through && let Some(through) = went_through.take() {
            if !sits {
                stood = physics.where_there_is_room(&walker, embodied.body, stood, &through);
            }

            commands.entity(entity).remove::<WentThrough>();
        }

        if sits {
            walking.sits();
            *moving = Moving::default();
            embodied.moved = *moving;

            continue;
        }

        if ushered.is_none() {
            walking.is_shoved(steeped.shoved, is_seen_from_above);
        }

        if physics.plane.is_some() {
            walking.stays_in_the_plane();
        }

        let ropes = Ropes {
            all: ropes,
            held_by: &held_by,
            walker: entity,
        };
        let hung_from = walking.on_a_rope().map(|on| on.rope);

        let bearer = hung_from
            .and_then(|rope| ropes.all.0.get(&rope)?.borne_by)
            .and_then(|bearer| bodies.get(bearer).ok())
            .map(|bearer| bearer.body);

        let swung = if ushered.is_some() || is_seen_from_above {
            None
        } else {
            physics.gone_on_a_rope(
                &mut walking,
                (&mut walker, embodied.body),
                (&ropes, bearer),
                stood,
                seconds,
                &steeped,
            )
        };

        if let Some((_, pulled)) = swung.as_ref().filter(|_| pushes) {
            physics.is_pulled_down(bearer, pulled, hardest_pull(&walker, weighs, seconds));
        }

        let Gone {
            now,
            met,
            pushes_at,
        } = if let Some((gone, _)) = swung {
            gone
        } else if let Some(ushered) = ushered {
            physics.gone_where_ushered(
                &mut walking,
                (&walker, embodied.body),
                stood,
                ushered,
                seconds,
            )
        } else if is_seen_from_above {
            physics.gone_over_the_plane(&mut walking, &walker, embodied.body, stood, seconds)
        } else {
            physics.gone_on_legs(
                &mut walking,
                &mut walker,
                (embodied.body, &ropes),
                stood,
                seconds,
                &steeped,
            )
        };

        walking.lets_ropes_be = false;
        walking.goes_past_ropes = false;

        let hangs_from = walking.on_a_rope().map(|on| on.rope);

        if hung_from != hangs_from {
            if let Some(left) = hung_from.filter(|left| held_by.get(left) == Some(&entity)) {
                held_by.remove(&left);
            }

            if let Some(taken) = hangs_from {
                held_by.insert(taken, entity);
            }
        }

        if goes_through && physics.is_free_at(&walker, embodied.body, now) {
            match &mut went_through {
                Some(through) => through.stood_free = now,

                None => {
                    commands
                        .entity(entity)
                        .insert(WentThrough { stood_free: now });
                }
            }
        } else if goes_through && went_through.is_none() {
            commands
                .entity(entity)
                .insert(WentThrough { stood_free: stood });
        }

        for hit in met
            .iter()
            .filter(|hit| pushes && walking.holds.is_none() && !is_underfoot(hit))
        {
            physics.is_pushed(
                hit,
                kilograms * weighs * HOLD_OF_A_SOLE * seconds,
                pushes_at,
                kilograms,
            );
        }

        moving.velocity = ((now - stood) / seconds).as_vec3();
        embodied.moved = *moving;
        place.set_if_neq(if physics.plane.is_some() {
            Plane::moved(&parent, &place, now)
        } else {
            Place {
                at: parent.place_of(&Standing { at: now, ..parent }).at,
                ..place.clone()
            }
        });
        embodied.stood = place.clone();

        if let Some(body) = physics.world.bodies.get_mut(embodied.body) {
            body.set_next_kinematic_translation(vector(now));
        }
    }
}
