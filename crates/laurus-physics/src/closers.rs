use std::f64::consts::FRAC_PI_2;

use rapier3d_f64::{
    dynamics::RigidBodyActivation,
    prelude::{ImpulseJointHandle, JointAxis, MotorModel, Pose, RigidBodyHandle, Vector},
};

use crate::physics::Physics;

const METRES_A_SECOND_THAT_COUNT_AS_STILL: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Closer {
    rests_at: f64,
    stiffness: f64,
    slowed: f64,
}

impl Closer {
    pub fn pulling(rests_at: f64, at_a_quarter_turn: f64, slowed: f64) -> Option<Self> {
        (at_a_quarter_turn > 0.0).then_some(Self {
            rests_at,
            stiffness: at_a_quarter_turn / FRAC_PI_2,
            slowed,
        })
    }

    fn damping_of(&self, inertia: f64) -> f64 {
        2.0 * self.slowed * (self.stiffness * inertia).sqrt()
    }
}

impl Physics {
    pub(crate) fn pulls_to_rest(
        &mut self,
        joint: ImpulseJointHandle,
        bodies: [RigidBodyHandle; 2],
        closer: &Closer,
    ) {
        let Some(held) = self.world.impulse_joints.get(joint) else {
            return;
        };
        let frames = [held.data.local_frame1, held.data.local_frame2];

        let inertia = bodies
            .into_iter()
            .zip(frames)
            .rev()
            .find_map(|(body, hinge)| self.inertia_about(body, hinge))
            .unwrap_or(0.0);
        let damping = closer.damping_of(inertia);
        let is_pulled_so = held.data.motor(JointAxis::AngX).is_some_and(|motor| {
            motor.stiffness == closer.stiffness
                && motor.damping == damping
                && motor.target_pos == closer.rests_at
        });

        if !is_pulled_so && let Some(held) = self.world.impulse_joints.get_mut(joint, false) {
            held.data
                .set_motor_model(JointAxis::AngX, MotorModel::ForceBased)
                .set_motor_position(JointAxis::AngX, closer.rests_at, closer.stiffness, damping);
        }

        for body in bodies {
            self.sleeps_below(body, METRES_A_SECOND_THAT_COUNT_AS_STILL);
        }
    }

    pub(crate) fn lets_go_of(&mut self, joint: ImpulseJointHandle, bodies: [RigidBodyHandle; 2]) {
        self.world.remove_impulse_joint(joint);

        for body in bodies {
            self.sleeps_below(
                body,
                RigidBodyActivation::default_normalized_linear_threshold(),
            );
        }
    }

    fn sleeps_below(&mut self, body: RigidBodyHandle, metres_a_second: f64) {
        if let Some(body) = self.world.bodies.get_mut(body)
            && body.activation().normalized_linear_threshold != metres_a_second
        {
            body.activation_mut().normalized_linear_threshold = metres_a_second;
        }
    }

    fn inertia_about(&self, body: RigidBodyHandle, hinge: Pose) -> Option<f64> {
        let body = self
            .world
            .bodies
            .get(body)
            .filter(|body| body.is_dynamic())?;
        let weighs = &body.mass_properties().local_mprops;

        let axis = hinge.rotation * Vector::X;
        let within = weighs.principal_inertia_local_frame.inverse() * axis;
        let of_its_own = weighs.principal_inertia().dot(within * within);
        let beside = (weighs.local_com - hinge.translation).cross(axis);

        Some(of_its_own + weighs.mass() * beside.length_squared())
    }
}

#[cfg(test)]
mod tests {
    use rapier3d_f64::prelude::{ColliderBuilder, RevoluteJointBuilder, RigidBodyBuilder, Vector};

    use super::{Closer, Physics};

    #[test]
    fn what_a_closer_kept_awake_sleeps_as_anything_does_once_it_is_let_go_of() {
        let mut physics = Physics::default();

        let post = physics.world.insert_body(RigidBodyBuilder::fixed());
        let (leaf, _) = physics.world.insert(
            RigidBodyBuilder::dynamic(),
            ColliderBuilder::cuboid(0.5, 1.0, 0.05),
        );

        let hinge = physics.world.insert_impulse_joint(
            post,
            leaf,
            RevoluteJointBuilder::new(Vector::NEG_Y),
        );
        let closer = Closer::pulling(0.0, 50.0, 1.0).expect("it pulls");
        let sleeps_below = |physics: &Physics| {
            physics.world.bodies[leaf]
                .activation()
                .normalized_linear_threshold
        };

        let before = sleeps_below(&physics);

        physics.pulls_to_rest(hinge, [post, leaf], &closer);

        let pulled = sleeps_below(&physics);

        physics.lets_go_of(hinge, [post, leaf]);

        assert!(pulled < before / 100.0, "{pulled} and {before}");
        assert_eq!(sleeps_below(&physics).to_bits(), before.to_bits());
    }
}
