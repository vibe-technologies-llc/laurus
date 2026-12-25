use std::ops::Neg;

use glam::{DVec3, Vec3};
use rapier3d_f64::{
    parry::query::{ShapeCastOptions, cast_shapes},
    prelude::{
        Collider, ColliderHandle, ColliderSet, CollisionEvent, ContactManifold, ContactPair,
        RigidBody, RigidBodySet, Vector,
    },
};

use crate::physics::{Physics, near, wide};

const METRES_A_STEP_THAT_ARE_NO_MOTION: f64 = 2.0;
const TIMES_A_PLACE_IS_LAID_INTO_BOTH: usize = 16;
const METRES_OUT_OF_BOTH_THAT_ARE_WITHIN: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knock {
    pub facing: Vec3,
    pub speed: f64,
    pushed: Option<f64>,
    left_to_stop: f64,
    gives_way: f64,
    arms: [DVec3; 2],
    deep: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Impact {
    pub at: Option<DVec3>,
    pub knock: Option<Knock>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Heeded {
    pub event: CollisionEvent,
    pub impact: Impact,
}

impl Neg for Impact {
    type Output = Self;

    fn neg(self) -> Self {
        Self {
            knock: self.knock.map(|knock| Knock {
                facing: -knock.facing,
                ..knock
            }),
            ..self
        }
    }
}

fn deepest_in(met: &ContactManifold) -> f64 {
    met.data
        .solver_contacts
        .iter()
        .map(|contact| -contact.dist)
        .fold(f64::NEG_INFINITY, f64::max)
}

fn middle_of(met: &ContactManifold, bodies: &RigidBodySet) -> Vector {
    let contacts = &met.data.solver_contacts;

    contacts
        .iter()
        .map(|contact| {
            let (one, other) = met.data.solver_contact_world_points(contact, bodies);

            (one + other) / 2.0
        })
        .sum::<Vector>()
        / contacts.len() as f64
}

fn body_of<'a>(solid: &Collider, bodies: &'a RigidBodySet) -> Option<&'a RigidBody> {
    bodies.get(solid.parent()?)
}

fn goes_at(body: Option<&RigidBody>, at: Vector, seconds: f64) -> Vector {
    body.filter(|body| {
        let is_set_down = body.is_kinematic()
            && body.linvel().length() * seconds > METRES_A_STEP_THAT_ARE_NO_MOTION;

        !is_set_down
    })
    .map_or(Vector::ZERO, |body| body.velocity_at_point(at))
}

fn within_both([one, other]: [&Collider; 2]) -> Option<DVec3> {
    let laid_into = |solid: &Collider, at: Vector| {
        solid
            .shape()
            .project_point(solid.position(), at, true)
            .point
    };
    let is_larger = |one: &Collider, other: &Collider| {
        one.compute_aabb().volume() > other.compute_aabb().volume()
    };

    let [smaller, larger] = if is_larger(one, other) {
        [other, one]
    } else {
        [one, other]
    };
    let mut at = smaller.compute_aabb().center();

    for _ in 0..TIMES_A_PLACE_IS_LAID_INTO_BOTH {
        at = laid_into(smaller, laid_into(larger, at));
    }

    let is_within = at.distance(laid_into(larger, at)) <= METRES_OUT_OF_BOTH_THAT_ARE_WITHIN;

    (is_within && at.is_finite()).then(|| wide(at))
}

fn crossed_at(solids: [&Collider; 2], bodies: &RigidBodySet) -> Option<DVec3> {
    let goes = solids.map(|solid| {
        body_of(solid, bodies)
            .zip(solid.position_wrt_parent())
            .map_or(Vector::ZERO, |(body, within)| {
                (*body.next_position() * *within).translation - solid.translation()
            })
    });
    let [one, other] = solids;

    let crossing = cast_shapes(
        one.position(),
        goes[0],
        one.shape(),
        other.position(),
        goes[1],
        other.shape(),
        ShapeCastOptions::with_max_time_of_impact(1.0),
    )
    .ok()??;

    Some(wide(
        *one.position() * crossing.witness1 + goes[0] * crossing.time_of_impact,
    ))
}

impl Impact {
    fn of_a_blow(
        pair: &ContactPair,
        solids: [&Collider; 2],
        bodies: &RigidBodySet,
        seconds: f64,
    ) -> Self {
        let deepest = pair
            .solver_manifolds()
            .iter()
            .filter(|met| met.data.num_active_contacts() > 0)
            .max_by(|one, other| deepest_in(one).total_cmp(&deepest_in(other)));

        let Some(side) = deepest else {
            return Self::default();
        };

        let at = middle_of(side, bodies);
        let met = solids.map(|solid| body_of(solid, bodies));

        let [one, other] = met.map(|body| goes_at(body, at, seconds));
        let out_of_the_other = -side.data.normal;

        let speed = (other - one).dot(out_of_the_other).max(0.0);

        if !at.is_finite() || !speed.is_finite() {
            return Self::default();
        }

        Self {
            at: Some(wide(at)),
            knock: Some(Knock {
                facing: near(out_of_the_other),
                speed,
                pushed: None,
                left_to_stop: 0.0,
                gives_way: met
                    .map(|body| gives_way(body, at, out_of_the_other))
                    .iter()
                    .sum(),
                arms: met
                    .map(|body| body.map_or(DVec3::ZERO, |body| wide(at - body.center_of_mass()))),
                deep: deepest_in(side),
            }),
        }
    }

    pub(crate) fn as_they_meet(
        event: CollisionEvent,
        pair: Option<&ContactPair>,
        (bodies, colliders): (&RigidBodySet, &ColliderSet),
        seconds: f64,
    ) -> Self {
        let [Some(one), Some(other)] =
            [event.collider1(), event.collider2()].map(|solid| colliders.get(solid))
        else {
            return Self::default();
        };

        pair.map_or_else(
            || Self {
                at: within_both([one, other]).or_else(|| crossed_at([one, other], bodies)),
                knock: None,
            },
            |pair| Self::of_a_blow(pair, [one, other], bodies, seconds),
        )
    }

    #[must_use]
    pub(crate) fn along_with(self, other: Self) -> Self {
        let (Some(knock), Some(beside)) = (self.knock, other.knock) else {
            return if self.at.is_some() { self } else { other };
        };

        let deeper = if beside.deep > knock.deep {
            other
        } else {
            self
        };
        let pushed = match (knock.pushed, beside.pushed) {
            (Some(pushed), Some(beside)) => Some(pushed + beside),
            (pushed, beside) => pushed.or(beside),
        };

        Self {
            knock: deeper.knock.map(|deeper| Knock {
                pushed,
                left_to_stop: knock.left_to_stop.max(beside.left_to_stop),
                ..deeper
            }),
            ..deeper
        }
    }
}

pub fn gives_way(body: Option<&RigidBody>, at: Vector, along: Vector) -> f64 {
    let Some(body) = body.filter(|body| body.is_dynamic()) else {
        return 0.0;
    };
    let weighs = body.mass_properties();
    let turns = (at - weighs.world_com).cross(along);

    along.dot(weighs.effective_inv_mass * along)
        + turns.dot(weighs.effective_world_inv_inertia * turns)
}

impl Knock {
    pub(crate) fn of_a_soft_one(facing: Vec3, speed: f64, pushed: f64) -> Self {
        Self {
            facing,
            speed,
            pushed: Some(pushed),
            left_to_stop: 0.0,
            gives_way: 0.0,
            arms: [DVec3::ZERO; 2],
            deep: 0.0,
        }
    }

    pub fn push(&self) -> Option<f64> {
        self.pushed.map(|pushed| pushed + self.left_to_stop)
    }

    fn solved(self, pushed: Option<f64>, bodies: [Option<&RigidBody>; 2]) -> Self {
        let goes = |of: usize| {
            bodies[of].map_or(DVec3::ZERO, |body| {
                wide(body.linvel()) + wide(body.angvel()).cross(self.arms[of])
            })
        };

        let still_closes = (goes(1) - goes(0)).dot(self.facing.as_dvec3());
        let left_to_stop = still_closes.clamp(0.0, self.speed) / self.gives_way;

        Self {
            pushed: pushed.filter(|pushed| pushed.is_finite()),
            left_to_stop: if left_to_stop.is_finite() {
                left_to_stop
            } else {
                0.0
            },
            ..self
        }
    }
}

impl Physics {
    pub(crate) fn as_it_was_solved(&self, impact: Impact, pieces: [ColliderHandle; 2]) -> Impact {
        let Some(knock) = impact.knock else {
            return impact;
        };
        let [one, other] = pieces;

        let pushed = self
            .world
            .narrow_phase
            .contact_pair(one, other)
            .map(|pair| pair.total_impulse().length());
        let bodies =
            pieces.map(|piece| body_of(self.world.colliders.get(piece)?, &self.world.bodies));

        Impact {
            knock: Some(knock.solved(pushed, bodies)),
            ..impact
        }
    }
}
