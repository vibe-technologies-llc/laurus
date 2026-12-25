use std::f64::consts::FRAC_PI_2;

use rapier3d_f64::prelude::{
    ImpulseJointHandle, JointAxis, MotorModel, Pose, RigidBody, RigidBodyHandle, Vector,
};

use crate::{physics::Physics, resting::METRES_A_SECOND_THAT_COUNT_AS_STILL};

const METRES_AWAY_A_RAIL_IS_PULLED_AS_HARD_AS_WRITTEN: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Closer {
    axis: JointAxis,
    rests_at: f64,
    stiffness: f64,
    slowed: f64,
}

impl Closer {
    pub fn turning(rests_at: f64, at_a_quarter_turn: f64, slowed: f64) -> Option<Self> {
        Self::pulling(
            JointAxis::AngX,
            rests_at,
            (at_a_quarter_turn, FRAC_PI_2),
            slowed,
        )
    }

    pub fn sliding(rests_at: f64, at_a_metre: f64, slowed: f64) -> Option<Self> {
        Self::pulling(
            JointAxis::LinX,
            rests_at,
            (at_a_metre, METRES_AWAY_A_RAIL_IS_PULLED_AS_HARD_AS_WRITTEN),
            slowed,
        )
    }

    fn pulling(
        axis: JointAxis,
        rests_at: f64,
        (pull, at_that_far): (f64, f64),
        slowed: f64,
    ) -> Option<Self> {
        (pull > 0.0).then_some(Self {
            axis,
            rests_at,
            stiffness: pull / at_that_far,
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
            .find_map(|(body, held_at)| match closer.axis {
                JointAxis::LinX => self.mass_of(body),
                _ => self.inertia_about(body, held_at),
            })
            .unwrap_or(0.0);
        let damping = closer.damping_of(inertia);
        let is_pulled_so = held.data.motor(closer.axis).is_some_and(|motor| {
            motor.stiffness == closer.stiffness
                && motor.damping == damping
                && motor.target_pos == closer.rests_at
        });

        if !is_pulled_so && let Some(held) = self.world.impulse_joints.get_mut(joint, false) {
            held.data
                .set_motor_model(closer.axis, MotorModel::ForceBased)
                .set_motor_position(closer.axis, closer.rests_at, closer.stiffness, damping);
        }

        for body in bodies {
            self.sleeps_below(body, METRES_A_SECOND_THAT_COUNT_AS_STILL);
        }
    }

    fn mass_of(&self, body: RigidBodyHandle) -> Option<f64> {
        self.world
            .bodies
            .get(body)
            .filter(|body| body.is_dynamic())
            .map(RigidBody::mass)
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
        let closer = Closer::turning(0.0, 50.0, 1.0).expect("it pulls");
        let sleeps_below = |physics: &Physics| physics.rests_at_less_than(leaf).expect("a body");

        let before = sleeps_below(&physics);

        physics.pulls_to_rest(hinge, [post, leaf], &closer);

        let pulled = sleeps_below(&physics);

        physics.lets_go_of(hinge, [post, leaf]);

        assert!(pulled < before / 100.0, "{pulled} and {before}");
        assert_eq!(sleeps_below(&physics).to_bits(), before.to_bits());
    }
}
