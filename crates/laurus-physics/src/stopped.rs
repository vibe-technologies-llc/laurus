use glam::{DQuat, DVec3};
use rapier3d_f64::prelude::{GenericJoint, ImpulseJointHandle, JointAxesMask, JointAxis};

use crate::{
    form::pose,
    physics::{Physics, turn_of, wide},
};

const METRES_APART_THAT_HAVE_A_WAY: f64 = 1e-9;

pub fn stopping([shortest, longest]: [f64; 2], spring: &GenericJoint) -> GenericJoint {
    let mut stop = GenericJoint::new(JointAxesMask::empty());

    stop.set_local_anchor1(spring.local_frame1.translation)
        .set_local_anchor2(spring.local_frame2.translation)
        .set_contacts_enabled(true)
        .set_limits(JointAxis::LinX, [shortest, longest]);

    stop
}

impl Physics {
    pub(crate) fn aims_the_stop(&mut self, stop: ImpulseJointHandle) {
        let Some(held) = self.world.impulse_joints.get(stop) else {
            return;
        };
        let [Some(one), Some(other)] =
            [held.body1(), held.body2()].map(|body| self.world.bodies.get(body))
        else {
            return;
        };
        let frames = [held.data.local_frame1, held.data.local_frame2];

        let from = *one.position() * frames[0];
        let to = *other.position() * frames[1];

        let apart = wide(to.translation) - wide(from.translation);

        let far = apart.length();
        let has_gone_through = apart.dot(turn_of(from) * DVec3::X) < 0.0
            && held
                .data
                .limits(JointAxis::LinX)
                .is_some_and(|limits| far < limits.min);

        if far < METRES_APART_THAT_HAVE_A_WAY || has_gone_through {
            return;
        }

        let toward = turn_of(*one.position()).inverse() * (apart / far);
        let aimed = pose(
            wide(frames[0].translation),
            DQuat::from_rotation_arc(DVec3::X, toward),
        );

        if frames[0] != aimed
            && let Some(held) = self.world.impulse_joints.get_mut(stop, false)
        {
            held.data.local_frame1 = aimed;
        }
    }
}
