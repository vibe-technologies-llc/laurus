use rapier3d_f64::prelude::{ContactPair, RigidBody, RigidBodyHandle, Vector};

use crate::physics::{Physics, is_a_piece};

const METRES_A_ROLLING_PIECE_IS_HELD_BACK_BY: f64 = 0.004;

struct Rolling {
    turns: [Option<RigidBodyHandle>; 2],
    pressed: f64,
}

struct Turning {
    body: RigidBodyHandle,
    spin: f64,
    ease: f64,
}

fn pressed_together(pair: &ContactPair) -> f64 {
    pair.rigid()
        .into_iter()
        .flat_map(|rigid| rigid.solver_manifolds())
        .flat_map(|manifold| &manifold.points)
        .map(|point| point.data.impulse)
        .sum()
}

fn may_turn(body: &RigidBody) -> bool {
    body.is_dynamic() && body.is_enabled() && !body.is_sleeping()
}

impl Turning {
    fn of(body: RigidBodyHandle, turns: &RigidBody) -> Self {
        Self {
            body,
            spin: turns.angvel().z,
            ease: turns
                .mass_properties()
                .local_mprops
                .principal_inertia()
                .z
                .recip(),
        }
    }
}

impl Physics {
    fn rolling_pieces(&self) -> Vec<Rolling> {
        let world = &self.world;

        world
            .narrow_phase
            .contact_pairs()
            .filter_map(|pair| {
                let solids =
                    [pair.collider1, pair.collider2].map(|solid| world.colliders.get(solid));
                let is_of_a_piece = solids
                    .iter()
                    .flatten()
                    .any(|solid| is_a_piece(solid.user_data));

                if !is_of_a_piece {
                    return None;
                }

                let turns = solids.map(|solid| {
                    solid?
                        .parent()
                        .filter(|body| world.bodies.get(*body).is_some_and(may_turn))
                });
                let pressed = pressed_together(pair);

                (turns.iter().any(Option::is_some) && pressed > 0.0)
                    .then_some(Rolling { turns, pressed })
            })
            .collect()
    }

    pub(crate) fn holds_back_rolling_pieces(&mut self) {
        for Rolling { turns, pressed } in self.rolling_pieces() {
            let [one, other] = turns.map(|body| {
                let body = body?;

                Some(Turning::of(body, self.world.bodies.get(body)?))
            });

            let spin = |of: &Option<Turning>| of.as_ref().map_or(0.0, |of| of.spin);
            let ease = |of: &Option<Turning>| of.as_ref().map_or(0.0, |of| of.ease);

            let apart = spin(&one) - spin(&other);
            let ease = ease(&one) + ease(&other);

            if apart == 0.0 || !ease.is_normal() {
                continue;
            }

            let stops = apart.abs() / ease;
            let twist =
                stops.min(pressed * METRES_A_ROLLING_PIECE_IS_HELD_BACK_BY) * apart.signum();

            for (turning, twist) in [(one, -twist), (other, twist)] {
                if let Some(Turning { body, spin, ease }) = turning
                    && let Some(body) = self.world.bodies.get_mut(body)
                {
                    body.set_angvel(Vector::new(0.0, 0.0, spin + twist * ease), false);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rapier3d_f64::prelude::{ColliderBuilder, RigidBodyBuilder, Vector};

    use crate::{
        apart::KeptApart,
        physics::{IS_A_PIECE, Physics},
        plane::Plane,
    };

    const STEP: f64 = 1.0 / 60.0;
    const STEPS: usize = 600;
    const BALL: f64 = 0.18;
    const HALF_A_PLANK: [f64; 3] = [0.08, 0.043, 0.08];
    const NUDGED: f64 = 0.5;

    fn widest_swing_in_the_end_of_a_plank_on_a_ball(is_a: u128) -> f64 {
        let plane = Some(Plane { falls: true });
        let kept_apart = KeptApart::over_steps_of(STEP, plane);
        let mut physics = Physics::default();

        physics.is_laid_in(plane);

        let [wide, high, deep] = HALF_A_PLANK;
        let mut plank = RigidBodyBuilder::dynamic()
            .translation(Vector::new(0.0, BALL + high, 0.0))
            .angvel(Vector::new(0.0, 0.0, NUDGED))
            .build();

        Plane::holds(&mut plank);

        let world = &mut physics.world;
        let plank = world.insert_body(plank);

        world.integration_parameters.dt = STEP;
        world.insert_collider(ColliderBuilder::ball(BALL).friction(1.0), None);
        world.insert_collider(
            ColliderBuilder::cuboid(wide, high, deep)
                .friction(1.0)
                .user_data(is_a),
            Some(plank),
        );

        let spins: Vec<f64> = (0..STEPS)
            .map(|_| {
                physics.goes_a_step(&kept_apart, &());
                physics.world.bodies[plank].angvel().z.abs()
            })
            .collect();

        spins[STEPS / 2..].iter().copied().fold(0.0, f64::max)
    }

    #[test]
    fn a_piece_nudged_on_a_ball_rests_there_where_anything_else_swings_ever_wider() {
        let [of_a_piece, of_anything_else] =
            [IS_A_PIECE, 0].map(widest_swing_in_the_end_of_a_plank_on_a_ball);

        assert!(of_a_piece < NUDGED / 20.0, "{of_a_piece}");
        assert!(of_anything_else > NUDGED * 4.0, "{of_anything_else}");
    }
}
