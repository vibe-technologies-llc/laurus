mod climbing;
mod steeped;

use std::mem;

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::{Has, With},
    resource::Resource,
    system::{Query, Res, ResMut},
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_scene::{Clock, Place, Standing, truly_standing};
use rapier3d_f64::prelude::{
    ColliderHandle, QueryFilter, QueryPipeline, Ray, RigidBody, RigidBodyHandle,
};

pub use self::steeped::Steeped;
use self::{climbing::Hold, steeped::Urge};
use crate::{
    around::{Around, Bar, Meeting},
    form::vector,
    limbs::Limp,
    parts::Walker,
    physics::{Embodied, Moving, Physics, wide},
    vehicles::Seating,
};

pub const KEPT_FROM_WHAT_IS_MET: f64 = 0.01;
const STARTED_BEHIND: f64 = 2.0 * KEPT_FROM_WHAT_IS_MET;
const SECONDS_TO_GATHER_PACE: f64 = 0.08;
const SECONDS_TO_GATHER_PACE_IN_THE_AIR: f64 = 0.6;
const SECONDS_TO_GATHER_PACE_IN_WATER: f64 = 0.25;
const LEAST_LIFT_TO_SWIM_ON: f64 = 0.5;
const LEAST_LIFT_TO_STAY_OFF_THE_GROUND: f64 = 0.97;
const METRES_A_SECOND_LETTING_GO: f64 = 1.5;
const MOST_SURFACES_SLID_ALONG: usize = 5;
const LEAST_MOVE: f64 = 1e-6;
const MOST_TIMES_PUSHED_OUT: usize = 4;
const LEAST_DEPTH_THAT_MATTERS: f64 = 1e-5;
const LEAST_SNAP: f64 = 0.05;
const LEAST_OF_AN_EDGE_LANDED_ON: f64 = 0.5;
const FELT_FOR_PAST_AN_EDGE: f64 = 0.02;
const FELT_FOR_FROM_ABOVE: f64 = 0.05;
const HOLD_OF_A_SOLE: f64 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    OnFoot,
    InTheAir,
    Climbing,
    Swimming,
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
    swims: bool,
    let_go_of: Option<DVec3>,
    seems: Option<Doing>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct WalkedApart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub struct WalksAlone(Entity);

struct Walk<'a> {
    queries: QueryPipeline<'a>,
    around: Around,
    round: f64,
    half_its_height: f64,
    step: f64,
    steepest: f64,
    is_low: bool,
    met: Vec<Meeting>,
}

struct Landed {
    at: DVec3,
    ground: Option<Meeting>,
}

impl Walk<'_> {
    fn looks_around(&mut self, feet: DVec3, goes_by: f64, highest_edge: Option<f64>) {
        let height = self.half_its_height * 2.0;
        let further = goes_by + self.round + STARTED_BEHIND;
        let over_the_edge = highest_edge.map_or(0.0, |edge| (edge - feet.y - self.step).max(0.0));

        let reach = DVec3::new(self.round, self.step, self.round) + further;
        let head = feet + DVec3::Y * (height + over_the_edge);

        self.around = Around::within(&self.queries, feet - reach, head + reach);
    }

    fn stands_as_tall_as(&mut self, walker: &Walker) {
        let height = walker.height(walker.is_low);

        self.half_its_height = height / 2.0;
        self.round = walker.round(height);
        self.is_low = walker.is_low;
    }

    fn cast(&self, from: DVec3, by: DVec3) -> Option<Meeting> {
        let length = by.length();

        if length < LEAST_MOVE {
            return None;
        }

        let bar = Bar::upright(from, self.half_its_height, self.round);

        self.around
            .met(
                &bar,
                by / length,
                -STARTED_BEHIND,
                length,
                KEPT_FROM_WHAT_IS_MET,
            )
            .map(|met| Meeting {
                far: met.far.max(-KEPT_FROM_WHAT_IS_MET),
                ..met
            })
    }

    fn freed(&self, at: DVec3) -> DVec3 {
        let mut at = at;

        for _ in 0..MOST_TIMES_PUSHED_OUT {
            let bar = Bar::upright(at, self.half_its_height, self.round);

            match self.around.deepest(&bar) {
                Some((facing, depth)) if depth > LEAST_DEPTH_THAT_MATTERS => {
                    at += facing * (depth + KEPT_FROM_WHAT_IS_MET / 2.0);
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

        let away = (hit.at - middle).with_y(0.0).normalize_or_zero();
        let above = hit.at + away * FELT_FOR_PAST_AN_EDGE + DVec3::Y * FELT_FOR_FROM_ABOVE;
        let down = Ray::new(vector(above), vector(DVec3::NEG_Y));

        self.queries
            .cast_ray_and_get_normal(&down, FELT_FOR_FROM_ABOVE * 2.0, false)
            .is_some_and(|(_, felt)| self.is_walkable(wide(felt.normal)))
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

            at += left.normalize_or_zero() * hit.far;
            left -= left.normalize_or_zero() * hit.far;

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

            along.push(facing);
            at += hit.facing * LEAST_MOVE;
        }

        (at, left)
    }

    fn landed(&self, from: DVec3, down: f64) -> Landed {
        let ground = self.cast(from, DVec3::NEG_Y * down);
        let at = from - DVec3::Y * ground.map_or(0.0, |hit| hit.far);

        Landed { at, ground }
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

        let landed = self.landed(low, self.step.max(LEAST_SNAP));

        if landed
            .ground
            .is_some_and(|hit| self.can_be_stood_on(&hit, landed.at))
        {
            landed
        } else {
            Landed {
                at: low,
                ground: None,
            }
        }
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

impl Walking {
    pub fn does(&self) -> Doing {
        if let Some(seems) = self.seems {
            seems
        } else if self.holds.is_some() {
            Doing::Climbing
        } else if self.stands {
            Doing::OnFoot
        } else if self.swims {
            Doing::Swimming
        } else {
            Doing::InTheAir
        }
    }

    pub fn goes(&self) -> DVec3 {
        self.goes
    }

    #[must_use]
    pub fn seeming(self, does: Doing, goes: DVec3) -> Self {
        Self {
            stands: does == Doing::OnFoot,
            seems: Some(does),
            goes,
            ..self
        }
    }

    #[must_use]
    pub fn put_right(self, does: Doing, goes: DVec3) -> Self {
        Self {
            stands: does == Doing::OnFoot,
            swims: does == Doing::Swimming,
            holds: self.holds.filter(|_| does == Doing::Climbing),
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

    pub(crate) fn faces(&self, walker: &Walker) -> DVec3 {
        let [width, height] = [walker.width, walker.height].map(f64::from);

        if self.swims {
            DVec3::splat(width * width)
        } else {
            DVec3::new(width * height, width * width, width * height)
        }
    }

    fn sits(&mut self) {
        *self = Self {
            stands: true,
            ..Self::default()
        };
    }

    fn lets_go(&mut self) {
        let wanted = self.wanted.as_dvec3();

        if self.stands || self.swims || self.let_go_of.is_some_and(|into| wanted.dot(into) <= 0.0) {
            self.let_go_of = None;
        }

        if let Some(hold) = self.holds
            && self.leaps > 0.0
        {
            self.holds = None;
            self.let_go_of = Some(hold.into);
            self.goes = -hold.into * METRES_A_SECOND_LETTING_GO;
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

    fn on_its_legs(&self, steeped: &Steeped, gravity: f64) -> Urge {
        let over = if self.stands {
            SECONDS_TO_GATHER_PACE
        } else {
            SECONDS_TO_GATHER_PACE_IN_THE_AIR
        };

        let effort = DVec3::new(1.0, 0.0, 1.0) / over;
        let wanted = self.wanted.as_dvec3().with_y(0.0);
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

    fn gathers(&mut self, steeped: &Steeped, seconds: f64, gravity: f64) {
        self.seems = None;
        self.lets_go();
        self.is_lifted_by(steeped);

        let leaps = f64::from(mem::take(&mut self.leaps)).max(0.0);

        if self.holds.is_some() {
            return;
        }

        let urge = if self.swims {
            self.swimming(steeped, gravity)
        } else {
            self.on_its_legs(steeped, gravity)
        };
        let goes = urge.moves(self.goes, seconds);
        let up = if self.stands { leaps } else { goes.y };

        self.stands &= up <= 0.0;
        self.goes = goes.with_y(up);
    }

    fn goes_on(
        &mut self,
        walk: &mut Walk<'_>,
        from: DVec3,
        by: DVec3,
        seconds: f64,
        steeped: &Steeped,
    ) -> Landed {
        if let Some(hold) = self.holds {
            let rises = hold.speed(self.wanted.as_dvec3()) * seconds;
            let (landed, holds) = walk.climbs(from, &hold, rises);

            self.holds = holds;
            self.goes = (landed.at - from) / seconds;

            landed
        } else if !self.stands {
            let comes_ashore = self.swims && steeped.lifts < LEAST_LIFT_TO_STAY_OFF_THE_GROUND;

            walk.off_the_ground(from, by, by.y <= 0.0 || comes_ashore)
        } else if walk.is_low {
            walk.on_foot_and_kept_from_edges(from, by)
        } else {
            walk.on_foot(from, by)
        }
    }

    fn finds_a_hold(
        &mut self,
        walk: &Walk<'_>,
        landed: &Landed,
        by: DVec3,
        highest_edge: Option<f64>,
        steeped: &Steeped,
    ) {
        let walked_off = self.stands && landed.ground.is_none();
        let is_kept_off = self.swims && steeped.lifts >= LEAST_LIFT_TO_STAY_OFF_THE_GROUND;

        self.ground = landed.ground.filter(|_| !is_kept_off).map(|hit| hit.solid);
        self.stands = self.ground.is_some();
        self.swims &= !self.stands;

        if self.holds.is_none() {
            let may_climb = self.let_go_of.is_none();
            let wanted = self.wanted.as_dvec3();

            self.holds = walk
                .held_ahead(landed.at, wanted, highest_edge, may_climb)
                .filter(|hold| !self.stands || hold.speed(wanted) > 0.0)
                .or_else(|| {
                    walked_off
                        .then(|| walk.held_behind(landed.at, by))
                        .flatten()
                });
        }

        if self.holds.is_some() {
            self.stands = false;
            self.swims = false;
        }
    }

    fn is_stopped_by(&mut self, met: &[Meeting]) {
        for hit in met {
            let into = self.goes.dot(hit.facing).min(0.0);

            if !self.stands {
                self.goes -= hit.facing * into;
            }
        }
    }
}

type BodyKind = fn(&RigidBody) -> bool;

impl Physics {
    fn others_than(&self, walker: RigidBodyHandle) -> QueryPipeline<'_> {
        self.world.query_pipeline_with_filter(
            QueryFilter::new()
                .exclude_sensors()
                .exclude_rigid_body(walker)
                .groups(self.meets(walker)),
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
        match (walking.holds, walking.ground) {
            (Some(hold), _) => self.velocity_of(hold.solid, at, |_| true),

            (None, Some(ground)) if walking.stands => {
                self.velocity_of(ground, at, RigidBody::is_kinematic)
            }

            _ => DVec3::ZERO,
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

type Walkers<'a> = (
    Entity,
    &'a mut Walker,
    &'a mut Walking,
    &'a mut Moving,
    &'a mut Embodied,
    Has<WalkedApart>,
);

pub fn walks_alone(world: &mut World, walker: Entity) {
    world.insert_resource(WalksAlone(walker));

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
    (clock, alone): (Res<'_, Clock>, Option<Res<'_, WalksAlone>>),
    mut walkers: Query<'_, '_, Walkers<'_>>,
    mut places: Query<'_, '_, &mut Place>,
    above: Query<'_, '_, &ChildOf>,
    seats: Query<'_, '_, (), With<Seating>>,
    limp: Query<'_, '_, (), With<Limp>>,
) {
    let seconds = clock.passed.as_secs_f64();
    let gravity = physics.world.gravity.y;

    if seconds == 0.0 {
        return;
    }

    for (entity, mut walker, mut walking, mut moving, mut embodied, is_apart) in &mut walkers {
        let waits = alone
            .as_ref()
            .map_or(is_apart, |alone| **alone != WalksAlone(entity));

        if waits {
            continue;
        }

        let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);
        let parent = above_it(entity).map_or_else(Standing::default, |parent| {
            truly_standing(parent, |entity| places.get(entity).ok().cloned(), above_it)
        });
        let Ok(mut place) = places.get_mut(entity) else {
            continue;
        };

        let steeped = mem::take(&mut walking.steeped);
        let stood = parent.with(&place).at;
        let kilograms = f64::from(walker.kilograms);
        let sits =
            above_it(entity).is_some_and(|seat| seats.contains(seat)) || limp.contains(entity);

        if let Some(body) = physics.world.bodies.get_mut(embodied.body)
            && body.is_enabled() == sits
        {
            body.set_translation(vector(stood), true);
            body.set_enabled(!sits);
        }

        if sits {
            walking.sits();
            *moving = Moving::default();
            embodied.moved = *moving;

            continue;
        }

        walking.gathers(&steeped, seconds, gravity);

        let upright = walker.height(false);
        let feet = stood + physics.carries(&walking, stood) * seconds;
        let by = walking.goes * seconds;
        let queries = physics.others_than(embodied.body);

        let mut walk = Walk {
            queries,
            around: Around::default(),
            round: walker.round(upright),
            half_its_height: upright / 2.0,
            step: f64::from(walker.step),
            steepest: f64::from(walker.slope).to_radians().cos(),
            is_low: false,
            met: Vec::new(),
        };

        let highest_edge = steeped
            .water
            .filter(|_| walking.swims && !steeped.is_under)
            .map(|surface| walk.highest_edge_out_of(surface));

        walk.looks_around(feet, by.length(), highest_edge);

        let is_low = walker.crouches && !walking.swims
            || walker.is_low && !walk.has_room(feet + DVec3::Y * walk.half_its_height);

        if walker.is_low != is_low {
            walker.is_low = is_low;
        }

        walk.stands_as_tall_as(&walker);

        let to_the_middle = DVec3::Y * walk.half_its_height;
        let from = walk.freed(feet + to_the_middle);
        let landed = walking.goes_on(&mut walk, from, by, seconds, &steeped);

        walking.finds_a_hold(&walk, &landed, by, highest_edge, &steeped);

        let met = walk.met;
        let now = landed.at - to_the_middle;

        if walking.holds.is_none() {
            walking.is_stopped_by(&met);
        }

        if walking.stands {
            walking.goes.y = 0.0;
        }

        for hit in met
            .iter()
            .filter(|hit| walking.holds.is_none() && !hit.facing.abs_diff_eq(DVec3::Y, 0.5))
        {
            physics.is_pushed(
                hit,
                kilograms * gravity.abs() * HOLD_OF_A_SOLE * seconds,
                walking.goes,
                kilograms,
            );
        }

        moving.velocity = ((now - stood) / seconds).as_vec3();
        embodied.moved = *moving;
        place.set_if_neq(Place {
            at: parent.place_of(&Standing { at: now, ..parent }).at,
            ..place.clone()
        });
        embodied.stood = place.clone();

        if let Some(body) = physics.world.bodies.get_mut(embodied.body) {
            body.set_next_kinematic_translation(vector(now));
        }
    }
}
