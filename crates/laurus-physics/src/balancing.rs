use rapier3d_f64::prelude::{
    Collider, ContactData, ContactManifold, ContactPair, LockedAxes, RigidBody, RigidBodyHandle,
    Vector,
};

use crate::{physics::Physics, plane::as_hard_to_turn_in_the_picture};

const LEAST_COSINE_A_CONTACT_TURNS_BY_IN_A_STEP: f64 = 0.9;
const WITHIN_THE_PICTURE: Vector = Vector::new(1.0, 1.0, 0.0);

struct Pressed {
    impulse: Vector,
    arms: [Vector; 2],
}

struct Twisted {
    body: RigidBodyHandle,
    by: f64,
}

fn may_turn(body: &RigidBody) -> bool {
    body.is_dynamic()
        && body.is_enabled()
        && !body.is_sleeping()
        && !body.locked_axes().contains(LockedAxes::ROTATION_LOCKED_Z)
}

fn is_round(solid: &Collider) -> bool {
    let shape = solid.shape();

    shape.as_ball().is_some() || shape.as_capsule().is_some()
}

fn middle_of_its_round_side(solid: &Collider, met: Vector) -> Option<Vector> {
    let stands = solid.position();
    let Some(capsule) = solid.shape().as_capsule() else {
        return Some(stands.translation);
    };

    let [from, to] = [capsule.segment.a, capsule.segment.b].map(|end| *stands * end);

    let along = to - from;
    let share = (met - from).dot(along) / along.length_squared();

    if share <= 0.0 {
        Some(from)
    } else if share >= 1.0 {
        Some(to)
    } else {
        None
    }
}

impl Pressed {
    fn by(manifold: &ContactManifold) -> Option<Self> {
        let points = || manifold.points.iter().map(|point| &point.data);
        let pressed: f64 = points().map(|point| point.impulse).sum();

        let arm = |of: fn(&ContactData) -> Vector| {
            points().fold(Vector::ZERO, |arm, point| {
                arm + of(point) * (point.impulse / pressed)
            })
        };

        (pressed > 0.0).then(|| Self {
            impulse: manifold.data.normal * pressed,
            arms: [arm(|point| point.solver_dp1), arm(|point| point.solver_dp2)],
        })
    }

    fn is_met_at(
        &self,
        solids: [&Collider; 2],
        turning: [Option<&RigidBody>; 2],
        round: usize,
    ) -> Option<Vector> {
        let (side, body) = turning
            .into_iter()
            .enumerate()
            .find_map(|(side, body)| Some((side, body?)))?;

        let met = body.center_of_mass() + self.arms[side];

        let [round, other] = [solids[round], solids[1 - round]];
        let middle = middle_of_its_round_side(round, met)?;

        let meets = other
            .shape()
            .project_point(other.position(), middle, false)
            .point;

        let [faced, faces] =
            [met, meets].map(|at| ((at - middle) * WITHIN_THE_PICTURE).normalize_or_zero());

        (faced.dot(faces).abs() > LEAST_COSINE_A_CONTACT_TURNS_BY_IN_A_STEP).then_some(meets)
    }
}

impl Physics {
    fn twisted_by(&self, pair: &ContactPair) -> Option<[Option<Twisted>; 2]> {
        let world = &self.world;
        let solids = [
            world.colliders.get(pair.collider1)?,
            world.colliders.get(pair.collider2)?,
        ];

        let round = solids.iter().position(|solid| is_round(solid))?;
        let handles = solids.map(Collider::parent);
        let turning = handles.map(|body| world.bodies.get(body?).filter(|body| may_turn(body)));

        if turning.iter().all(Option::is_none) {
            return None;
        }

        let mut by = [0.0; 2];

        for pressed in pair
            .rigid()?
            .solver_manifolds()
            .iter()
            .filter_map(Pressed::by)
        {
            let Some(meets) = pressed.is_met_at(solids, turning, round) else {
                continue;
            };

            for (side, pushed) in [-pressed.impulse, pressed.impulse].into_iter().enumerate() {
                if let Some(body) = turning[side] {
                    let arm = meets - body.center_of_mass();

                    by[side] += (arm - pressed.arms[side]).cross(pushed).z;
                }
            }
        }

        Some([0, 1].map(|side| {
            turning[side]
                .and(handles[side])
                .map(|body| Twisted { body, by: by[side] })
        }))
    }

    pub(crate) fn takes_what_balances_where_it_is_met(&mut self) {
        let twisted: Vec<Twisted> = self
            .world
            .narrow_phase
            .contact_pairs()
            .filter_map(|pair| self.twisted_by(pair))
            .flatten()
            .flatten()
            .filter(|twisted| twisted.by != 0.0)
            .collect();

        for Twisted { body, by } in twisted {
            let Some(body) = self.world.bodies.get_mut(body) else {
                continue;
            };
            let holds_back = as_hard_to_turn_in_the_picture(body);

            let spin = body.angvel().z + by / holds_back;

            body.set_angvel(Vector::new(0.0, 0.0, spin), false);
        }
    }
}
