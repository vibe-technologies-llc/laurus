use rapier3d_f64::prelude::{
    ColliderHandle, IntegrationParameters, RigidBody, RigidBodyHandle, SpringCoefficients,
};

use crate::{
    physics::Physics,
    plane::{WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE, contacts_felt_in},
};

const TIMES_AS_HEAVY_AS_WHAT_BEARS_IT: f64 = 40.0;
const TIMES_ITS_OWN_WEIGHT_IT_BEARS: f64 = 5.0;
const TURNS_WHILE_THE_LIGHT_BEAR_THE_HEAVY: usize = 24;
const TIMES_A_SECOND_A_CONTACT_SPRINGS_MEANWHILE: f64 = 120.0;

impl Physics {
    fn loose_body_of(&self, solid: ColliderHandle) -> Option<&RigidBody> {
        let body = self.world.colliders.get(solid)?.parent()?;

        self.world.bodies.get(body).filter(|body| body.is_dynamic())
    }

    fn bears_what_is_far_heavier(&self, body: RigidBodyHandle) -> bool {
        let world = &self.world;
        let Some(body) = world.bodies.get(body).filter(|body| body.is_dynamic()) else {
            return false;
        };

        let far_heavier = body.mass() * TIMES_AS_HEAVY_AS_WHAT_BEARS_IT;
        let weighs_in_a_step =
            body.mass() * WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE * world.integration_parameters.dt;
        let bears_much = weighs_in_a_step * TIMES_ITS_OWN_WEIGHT_IT_BEARS;

        body.colliders().iter().any(|solid| {
            world
                .narrow_phase
                .contact_pairs_with(*solid)
                .filter(|pair| pair.has_any_active_contact())
                .any(|pair| {
                    let other = if pair.collider1 == *solid {
                        pair.collider2
                    } else {
                        pair.collider1
                    };

                    self.loose_body_of(other)
                        .is_some_and(|other| other.mass() > far_heavier)
                        && pair.total_impulse().length() > bears_much
                })
        })
    }

    fn has_what_is_far_heavier_awake_beside_what_is_light(&self) -> bool {
        let (lightest, heaviest) = self
            .masses_awake()
            .fold((f64::INFINITY, 0.0_f64), |(lightest, heaviest), mass| {
                (lightest.min(mass), heaviest.max(mass))
            });

        heaviest > lightest * TIMES_AS_HEAVY_AS_WHAT_BEARS_IT
    }

    fn masses_awake(&self) -> impl Iterator<Item = f64> {
        let world = &self.world;

        world
            .islands
            .active_bodies()
            .filter_map(|body| world.bodies.get(body))
            .filter(|body| body.is_dynamic())
            .map(RigidBody::mass)
    }

    pub(crate) fn holds_what_is_heavy_on_what_is_light(&mut self) {
        let is_held_by_the_light = self.has_what_is_far_heavier_awake_beside_what_is_light()
            && self
                .world
                .islands
                .active_bodies()
                .any(|body| self.bears_what_is_far_heavier(body));

        let plainly = IntegrationParameters::default();
        let harder = SpringCoefficients {
            natural_frequency: TIMES_A_SECOND_A_CONTACT_SPRINGS_MEANWHILE,
            ..plainly.contact_softness
        };

        let (turns, between_the_loose, on_the_ground) = if is_held_by_the_light {
            (TURNS_WHILE_THE_LIGHT_BEAR_THE_HEAVY, harder, harder)
        } else {
            (
                plainly.num_solver_iterations,
                contacts_felt_in(self.plane),
                plainly.static_contact_softness,
            )
        };

        let solves = &mut self.world.integration_parameters;

        solves.num_solver_iterations = turns;
        solves.contact_softness = between_the_loose;
        solves.static_contact_softness = on_the_ground;
    }
}
