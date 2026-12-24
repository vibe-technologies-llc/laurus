use std::mem;

use rapier3d_f64::{
    dynamics::RigidBodyActivation,
    prelude::{RigidBody, RigidBodyHandle, Rotation, Vector},
};

use crate::physics::{Physics, is_a_piece};

const METRES_A_RESTING_PIECE_STAYS_WITHIN: f64 = 0.05;
const SECONDS_A_PIECE_STAYS_TILL_IT_RESTS: f64 = 1.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stays {
    at: Vector,
    turned: Rotation,
    seconds: f64,
}

impl Stays {
    fn put(body: &RigidBody) -> Self {
        Self {
            at: body.center_of_mass(),
            turned: *body.rotation(),
            seconds: 0.0,
        }
    }

    fn metres_left_by(&self, body: &RigidBody) -> f64 {
        let turned = self.turned.angle_between(*body.rotation());

        self.at.distance(body.center_of_mass()) + turned * body.mass_properties().max_extent()
    }

    fn a_step_later(self, body: &RigidBody, seconds: f64) -> Self {
        if self.metres_left_by(body) > METRES_A_RESTING_PIECE_STAYS_WITHIN {
            return Self::put(body);
        }

        Self {
            seconds: self.seconds + seconds,
            ..self
        }
    }

    fn till_it_may_sleep(&self) -> f64 {
        if self.seconds < SECONDS_A_PIECE_STAYS_TILL_IT_RESTS {
            RigidBodyActivation::default_time_until_sleep()
        } else {
            0.0
        }
    }
}

impl Physics {
    pub(crate) fn lets_pieces_that_only_rock_sleep(&mut self) {
        let seconds = self.world.integration_parameters.dt;
        let mut before = mem::take(&mut self.staying);

        for body in self.pieces_awake_out_of_the_water() {
            let is = &self.world.bodies[body];
            let stays = before
                .remove(&body)
                .map_or_else(|| Stays::put(is), |stays| stays.a_step_later(is, seconds));

            self.may_sleep_after(body, stays.till_it_may_sleep());
            self.staying.insert(body, stays);
        }

        let mut no_longer: Vec<RigidBodyHandle> = before.into_keys().collect();

        no_longer.sort_unstable_by_key(|body| body.into_raw_parts());

        for body in no_longer {
            self.may_sleep_after(body, RigidBodyActivation::default_time_until_sleep());
        }
    }

    fn pieces_awake_out_of_the_water(&self) -> Vec<RigidBodyHandle> {
        let world = &self.world;
        let is_of_a_piece = |body: &RigidBody| {
            body.colliders()
                .iter()
                .filter_map(|solid| world.colliders.get(*solid))
                .any(|solid| is_a_piece(solid.user_data))
        };

        world
            .islands
            .active_bodies()
            .filter(|body| !self.afloat.contains(body))
            .filter(|body| {
                world
                    .bodies
                    .get(*body)
                    .is_some_and(|body| body.is_dynamic() && is_of_a_piece(body))
            })
            .collect()
    }

    fn may_sleep_after(&mut self, body: RigidBodyHandle, seconds: f64) {
        if let Some(body) = self
            .world
            .bodies
            .get_mut(body)
            .filter(|body| body.activation().time_until_sleep != seconds)
        {
            body.activation_mut().time_until_sleep = seconds;
        }
    }
}

#[cfg(test)]
mod tests {
    use rapier3d_f64::prelude::{ColliderBuilder, RigidBodyBuilder, RigidBodyHandle, Vector};

    use crate::{
        apart::KeptApart,
        physics::{IS_A_PIECE, Physics},
    };

    const STEP: f64 = 1.0 / 60.0;
    const HALF_OF_WHAT_IS_WATCHED: f64 = 0.1;
    const A_SHAKE: f64 = 0.5;
    const A_CREEP: f64 = 0.2;
    const BARELY_LESS_THAN_ALL_IT_MAY: f64 = 0.95;

    fn one_with_nothing_under_it(is_a: u128, falls: bool) -> (Physics, RigidBodyHandle) {
        let mut physics = Physics::default();

        let world = &mut physics.world;

        world.integration_parameters.dt = STEP;

        if !falls {
            world.gravity = Vector::ZERO;
        }

        let body = world.insert_body(RigidBodyBuilder::dynamic());

        world.insert_collider(
            ColliderBuilder::ball(HALF_OF_WHAT_IS_WATCHED).user_data(is_a),
            Some(body),
        );

        (physics, body)
    }

    fn steps_till_it_sleeps(
        (mut physics, body): (Physics, RigidBodyHandle),
        goes: impl Fn(usize) -> Option<f64>,
    ) -> Option<usize> {
        let kept_apart = KeptApart::over_steps_of(STEP, None);

        (0..600).find(|step| {
            if let Some(speed) = goes(*step) {
                physics.world.bodies[body].set_linvel(Vector::Y * speed, true);
            }

            physics.goes_a_step(&kept_apart, &());
            physics.world.bodies[body].is_sleeping()
        })
    }

    fn to_and_fro(step: usize) -> Option<f64> {
        let turns = step.is_multiple_of(2);

        Some(if turns { A_SHAKE } else { -A_SHAKE })
    }

    #[test]
    fn a_piece_that_only_shakes_where_it_is_sleeps_within_two_seconds_and_nothing_else_does() {
        let [piece, anything_else] = [IS_A_PIECE, 0].map(|is_a| {
            let one = one_with_nothing_under_it(is_a, false);

            steps_till_it_sleeps(one, to_and_fro)
        });

        assert!(
            piece.is_some_and(|steps| (50..120).contains(&steps)),
            "{piece:?}"
        );
        assert_eq!(anything_else, None);
    }

    #[test]
    fn a_piece_that_goes_somewhere_however_slowly_never_sleeps() {
        let one = one_with_nothing_under_it(IS_A_PIECE, false);

        assert_eq!(steps_till_it_sleeps(one, |_| Some(A_CREEP)), None);
    }

    #[test]
    fn a_piece_thrown_up_is_not_caught_where_it_turns_to_fall() {
        let one = one_with_nothing_under_it(IS_A_PIECE, true);

        assert_eq!(
            steps_till_it_sleeps(one, |step| (step == 0).then_some(A_CREEP)),
            None
        );
    }

    #[test]
    fn a_piece_that_was_let_sleep_and_is_woken_is_judged_afresh() {
        let (mut physics, body) = one_with_nothing_under_it(IS_A_PIECE, false);
        let kept_apart = KeptApart::over_steps_of(STEP, None);

        let goes = |physics: &mut Physics, speed: f64| {
            physics.world.bodies[body].set_linvel(Vector::Y * speed, true);
            physics.goes_a_step(&kept_apart, &());
            physics.world.bodies[body].is_sleeping()
        };

        let shaken =
            (0..600).position(|step| goes(&mut physics, to_and_fro(step).unwrap_or_default()));
        let woken_for =
            (0..600).position(|step| goes(&mut physics, to_and_fro(step).unwrap_or_default()));

        let least = shaken.expect("it sleeps") as f64 * BARELY_LESS_THAN_ALL_IT_MAY;

        assert!(
            woken_for.is_some_and(|steps| steps as f64 > least),
            "{shaken:?} {woken_for:?}"
        );
    }
}
