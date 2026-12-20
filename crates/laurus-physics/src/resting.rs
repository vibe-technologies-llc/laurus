use rapier3d_f64::{
    dynamics::RigidBodyActivation,
    prelude::{ImpulseJointHandle, RigidBodyHandle},
};

use crate::physics::Physics;

pub const METRES_A_SECOND_THAT_COUNT_AS_STILL: f64 = 1e-4;

impl Physics {
    pub(crate) fn lets_go_of(&mut self, joint: ImpulseJointHandle, bodies: [RigidBodyHandle; 2]) {
        self.world.remove_impulse_joint(joint);

        for body in bodies {
            self.rests_below(
                body,
                RigidBodyActivation::default_normalized_linear_threshold(),
            );
        }
    }

    pub(crate) fn sleeps_below(&mut self, body: RigidBodyHandle, metres_a_second: f64) {
        if self
            .rests_at_less_than(body)
            .is_some_and(|before| before > metres_a_second)
        {
            self.rests_below(body, metres_a_second);
        }
    }

    pub(crate) fn rests_at_less_than(&self, body: RigidBodyHandle) -> Option<f64> {
        let body = self.world.bodies.get(body)?;

        Some(body.activation().normalized_linear_threshold)
    }

    fn rests_below(&mut self, body: RigidBodyHandle, metres_a_second: f64) {
        if let Some(body) = self.world.bodies.get_mut(body) {
            body.activation_mut().normalized_linear_threshold = metres_a_second;
        }
    }
}
