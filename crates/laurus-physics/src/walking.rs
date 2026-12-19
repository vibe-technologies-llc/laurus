use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    system::{Query, Res, ResMut},
};
use glam::{DVec3, Vec3};
use laurus_scene::{Clock, Place, Standing, truly_standing};
use rapier3d_f64::prelude::{ColliderHandle, QueryFilter, QueryPipeline, Ray, RigidBodyHandle};

use crate::{
    around::{Around, Bar, Meeting},
    form::vector,
    parts::Walker,
    physics::{Embodied, Moving, Physics, wide},
};

const KEPT_FROM_WHAT_IS_MET: f64 = 0.01;
const STARTED_BEHIND: f64 = 2.0 * KEPT_FROM_WHAT_IS_MET;
const SECONDS_TO_GATHER_PACE: f64 = 0.08;
const SECONDS_TO_GATHER_PACE_IN_THE_AIR: f64 = 0.6;
const MOST_SURFACES_SLID_ALONG: usize = 5;
const LEAST_MOVE: f64 = 1e-6;
const MOST_TIMES_PUSHED_OUT: usize = 4;
const LEAST_DEPTH_THAT_MATTERS: f64 = 1e-5;
const LEAST_SNAP: f64 = 0.05;
const LEAST_OF_AN_EDGE_LANDED_ON: f64 = 0.5;
const FELT_FOR_PAST_AN_EDGE: f64 = 0.02;
const FELT_FOR_FROM_ABOVE: f64 = 0.05;
const HOLD_OF_A_SOLE: f64 = 0.8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Walking {
    pub wanted: Vec3,
    pub leaps: f32,
    pub stands: bool,
    goes: DVec3,
    ground: Option<ColliderHandle>,
}

struct Walk<'a> {
    queries: QueryPipeline<'a>,
    around: Around,
    round: f64,
    half_its_height: f64,
    step: f64,
    steepest: f64,
    met: Vec<Meeting>,
}

struct Landed {
    at: DVec3,
    ground: Option<Meeting>,
}

impl Walk<'_> {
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
                    left = left.project_onto(facing.cross(*other));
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

    fn in_the_air(&mut self, from: DVec3, by: DVec3) -> Landed {
        let before = self.met.len();
        let (at, _) = self.slid(from, by, true);

        let ground = self.met[before..]
            .iter()
            .find(|hit| {
                by.y <= 0.0
                    && hit.facing.y >= LEAST_OF_AN_EDGE_LANDED_ON
                    && self.can_be_stood_on(hit, at)
            })
            .copied();

        Landed { at, ground }
    }
}

impl Walking {
    fn gathers(&mut self, seconds: f64, gravity: f64) {
        let wanted = self.wanted.as_dvec3().with_y(0.0);
        let over = if self.stands {
            SECONDS_TO_GATHER_PACE
        } else {
            SECONDS_TO_GATHER_PACE_IN_THE_AIR
        };

        let along = wanted + (self.goes.with_y(0.0) - wanted) * (-seconds / over).exp();
        let leaps = f64::from(self.leaps);

        let up = if !self.stands {
            self.goes.y + gravity * seconds
        } else {
            leaps.max(0.0)
        };

        self.stands &= up <= 0.0;
        self.leaps = 0.0;
        self.goes = along.with_y(up);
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

impl Physics {
    fn others_than(&self, walker: RigidBodyHandle) -> QueryPipeline<'_> {
        self.world.query_pipeline_with_filter(
            QueryFilter::new()
                .exclude_sensors()
                .exclude_rigid_body(walker)
                .groups(self.meets(walker)),
        )
    }

    fn carries(&self, ground: ColliderHandle, at: DVec3) -> DVec3 {
        self.world
            .colliders
            .get(ground)
            .and_then(|solid| self.world.bodies.get(solid.parent()?))
            .filter(|body| body.is_kinematic())
            .map_or(DVec3::ZERO, |body| wide(body.velocity_at_point(vector(at))))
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
    &'a Walker,
    &'a mut Walking,
    &'a mut Moving,
    &'a mut Embodied,
);

pub fn walkers_walk(
    mut physics: ResMut<'_, Physics>,
    clock: Res<'_, Clock>,
    mut walkers: Query<'_, '_, Walkers<'_>>,
    mut places: Query<'_, '_, &mut Place>,
    above: Query<'_, '_, &ChildOf>,
) {
    let seconds = clock.passed.as_secs_f64();
    let gravity = physics.world.gravity.y;

    if seconds == 0.0 {
        return;
    }

    for (entity, walker, mut walking, mut moving, mut embodied) in &mut walkers {
        let above_it = |entity| above.get(entity).ok().map(ChildOf::parent);
        let parent = above_it(entity).map_or_else(Standing::default, |parent| {
            truly_standing(parent, |entity| places.get(entity).ok().cloned(), above_it)
        });
        let Ok(mut place) = places.get_mut(entity) else {
            continue;
        };

        let half_its_height = f64::from(walker.height) / 2.0;
        let to_the_middle = DVec3::Y * half_its_height;
        let stood = parent.with(&place).at;
        let kilograms = f64::from(walker.kilograms);

        walking.gathers(seconds, gravity);

        let carried = match walking.ground {
            Some(ground) if walking.stands => physics.carries(ground, stood) * seconds,
            _ => DVec3::ZERO,
        };
        let by = walking.goes * seconds;
        let round = walker.round();
        let queries = physics.others_than(embodied.body);
        let middle = stood + to_the_middle + carried;

        let reach = DVec3::new(round, half_its_height + f64::from(walker.step), round)
            + by.length()
            + round
            + STARTED_BEHIND;

        let mut walk = Walk {
            queries,
            around: Around::within(&queries, middle - reach, middle + reach),
            round,
            half_its_height,
            step: f64::from(walker.step),
            steepest: f64::from(walker.slope).to_radians().cos(),
            met: Vec::new(),
        };

        let from = walk.freed(middle);
        let landed = if walking.stands {
            walk.on_foot(from, by)
        } else {
            walk.in_the_air(from, by)
        };
        let met = walk.met;
        let now = landed.at - to_the_middle;

        walking.stands = landed.ground.is_some();
        walking.ground = landed.ground.map(|hit| hit.solid);
        walking.is_stopped_by(&met);

        if walking.stands {
            walking.goes.y = 0.0;
        }

        for hit in met
            .iter()
            .filter(|hit| !hit.facing.abs_diff_eq(DVec3::Y, 0.5))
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
