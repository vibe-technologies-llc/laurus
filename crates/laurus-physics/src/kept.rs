use rapier3d_f64::prelude::{
    GenericJoint, JointAxesMask, LockedAxes, Pose, RigidBodyHandle, Vector,
};

use crate::{parts::Body, physics::Physics};

const ALONG: [JointAxesMask; 3] = [
    JointAxesMask::LIN_X,
    JointAxesMask::LIN_Y,
    JointAxesMask::LIN_Z,
];
const ABOUT: [LockedAxes; 3] = [
    LockedAxes::ROTATION_LOCKED_X,
    LockedAxes::ROTATION_LOCKED_Y,
    LockedAxes::ROTATION_LOCKED_Z,
];
const AXES: [char; 3] = ['x', 'y', 'z'];

fn named(axes: &str) -> [bool; 3] {
    AXES.map(|axis| axes.contains(axis))
}

impl Body {
    pub(crate) fn turns_kept(&self) -> LockedAxes {
        named(&self.kept_from_turning)
            .into_iter()
            .zip(ABOUT)
            .filter(|(is_kept, _)| *is_kept)
            .fold(LockedAxes::empty(), |kept, (_, axis)| kept | axis)
    }

    pub(crate) fn moves_kept(&self) -> [bool; 3] {
        named(&self.kept_from_moving)
    }
}

pub(crate) fn without_what_is_kept(spin: Vector, locked: LockedAxes) -> Vector {
    let [x, y, z] = ABOUT.map(|axis| if locked.contains(axis) { 0.0 } else { 1.0 });

    spin * Vector::new(x, y, z)
}

impl Physics {
    pub(crate) fn keeps(&mut self, body: RigidBodyHandle, moves: [bool; 3]) {
        if let Some(before) = self.kept.remove(&body) {
            self.world.impulse_joints.remove(before, false);
        }

        let is_in_a_plane = self.plane.is_some();
        let kept = moves
            .into_iter()
            .zip(ALONG)
            .filter(|(is_kept, axis)| *is_kept && !(is_in_a_plane && *axis == JointAxesMask::LIN_Z))
            .fold(JointAxesMask::empty(), |kept, (_, axis)| kept | axis);

        if kept.is_empty() {
            return;
        }

        let ground = self.ground();
        let Some(held) = self
            .world
            .bodies
            .get_mut(body)
            .filter(|body| body.is_dynamic())
        else {
            return;
        };

        held.recompute_mass_properties_from_colliders(&self.world.colliders);

        let mut joint = GenericJoint::new(kept);

        joint
            .set_local_frame1(Pose::from_translation(held.center_of_mass()))
            .set_local_frame2(Pose::from_translation(
                held.mass_properties().local_mprops.local_com,
            ));

        let joint = self.world.impulse_joints.insert(ground, body, joint, false);

        self.kept.insert(body, joint);
    }

    pub(crate) fn is_held_by_a_joint(&self, body: RigidBodyHandle) -> bool {
        let keeping = self.kept.get(&body);

        self.world
            .impulse_joints
            .attached_joints(body)
            .any(|(_, _, joint, _)| keeping != Some(&joint))
    }

    pub(crate) fn is_kept_from_falling(&self, body: RigidBodyHandle) -> bool {
        self.kept
            .get(&body)
            .and_then(|joint| self.world.impulse_joints.get(*joint))
            .is_some_and(|joint| joint.data.locked_axes.contains(JointAxesMask::LIN_Y))
    }
}
