use std::mem;

use glam::{DMat3, DQuat, DVec3};
use laurus_scene::{Place, Standing};
use rapier3d_f64::{
    math::Matrix,
    prelude::{ImpulseJointHandle, MassProperties, RigidBody, RigidBodyHandle, Vector},
};

use crate::{
    form::vector,
    physics::{Physics, turn_of, wide},
    plane::Plane,
    resting::METRES_A_SECOND_THAT_COUNT_AS_STILL,
};

const LEAST_THAT_TURNS: f64 = 1e-12;
const SHARE_OF_A_STEP_GONE_BEFORE_ITS_SPEED_IS_GAINED: f64 = 0.375;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub rests_turned: [f32; 3],
    pub stiffness: f64,
    pub slowed: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Swung {
    pub joint: ImpulseJointHandle,
    pub bodies: [RigidBodyHandle; 2],
    pub swing: Swing,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Drawn {
    bodies: [RigidBodyHandle; 2],
    torque: DVec3,
}

fn about_the_point(body: &RigidBody, point: DVec3) -> DMat3 {
    let weighs = body.mass_properties();

    let turned = DMat3::from_quat(turn_of(*body.position()));
    let inertia = weighs.local_mprops.reconstruct_inertia_matrix();
    let of_its_own = DMat3::from_cols(
        wide(inertia.x_axis),
        wide(inertia.y_axis),
        wide(inertia.z_axis),
    );

    let beside = wide(weighs.world_com) - point;
    let of_its_place = DMat3::from_diagonal(DVec3::splat(beside.length_squared()))
        - DMat3::from_cols(beside * beside.x, beside * beside.y, beside * beside.z);

    turned * of_its_own * turned.transpose() + of_its_place * body.mass()
}

fn principal(of: DMat3) -> [(DVec3, f64); 3] {
    let [x, y, z] = [of.x_axis, of.y_axis, of.z_axis].map(vector);

    let weighed =
        MassProperties::with_inertia_matrix(Vector::ZERO, 1.0, Matrix::from_cols(x, y, z));

    let frame = DQuat::from_array(weighed.principal_inertia_local_frame.to_array());
    let inertia = wide(weighed.principal_inertia());

    [
        (frame * DVec3::X, inertia.x),
        (frame * DVec3::Y, inertia.y),
        (frame * DVec3::Z, inertia.z),
    ]
}

impl Swing {
    fn rest(&self, plane: Option<Plane>) -> DQuat {
        let [bearing, pitch, roll] = self.rests_turned;

        let place = Place {
            bearing,
            pitch,
            roll,
            ..Place::default()
        };

        turn_of(Plane::pose_in(plane, &Standing::default().with(&place)))
    }

    fn torque(&self, turned: f64, turning: f64, inertia: f64, seconds: f64) -> f64 {
        let stiffness = self.stiffness.min(inertia / (seconds * seconds));
        let swings_a_step = (stiffness / inertia).sqrt() * seconds;

        let critically = 1.0 - (1.0 - swings_a_step).powf(2.0 * self.slowed);
        let of_the_substeps =
            SHARE_OF_A_STEP_GONE_BEFORE_ITS_SPEED_IS_GAINED * swings_a_step * swings_a_step;

        let taken_of_its_speed = (critically + of_the_substeps * self.slowed.min(1.0)).min(1.0);

        -stiffness * turned - turning * taken_of_its_speed * inertia / seconds
    }
}

impl Physics {
    pub(crate) fn is_to_swing(&mut self, swung: Swung) {
        for body in swung.bodies {
            self.sleeps_below(body, METRES_A_SECOND_THAT_COUNT_AS_STILL);
        }

        self.swung.push(swung);
    }

    pub(crate) fn draws_what_swings(&mut self, seconds: f64) -> Vec<Drawn> {
        let swung = mem::take(&mut self.swung);

        if seconds <= 0.0 {
            return Vec::new();
        }

        let drawn: Vec<Drawn> = swung
            .iter()
            .filter_map(|swung| self.drawn(swung, seconds))
            .collect();

        for one in &drawn {
            self.twists(one.bodies, one.torque);
        }

        drawn
    }

    pub(crate) fn draws_no_longer(&mut self, drawn: Vec<Drawn>) {
        for one in drawn {
            self.twists(one.bodies, -one.torque);
        }
    }

    fn twists(&mut self, [one, other]: [RigidBodyHandle; 2], torque: DVec3) {
        for (body, torque) in [(one, -torque), (other, torque)] {
            if let Some(body) = self
                .world
                .bodies
                .get_mut(body)
                .filter(|body| body.is_dynamic())
            {
                body.add_torque(vector(torque), false);
            }
        }
    }

    fn drawn(&self, swung: &Swung, seconds: f64) -> Option<Drawn> {
        let held = self.world.impulse_joints.get(swung.joint)?;
        let [one, other] = swung.bodies.map(|body| self.world.bodies.get(body));

        let [one, other] = [one?, other?];

        if [one, other]
            .into_iter()
            .all(|body| !body.is_dynamic() || body.is_sleeping())
        {
            return None;
        }

        let first = *one.position() * held.data.local_frame1;
        let second = *other.position() * held.data.local_frame2;

        let wanted = turn_of(first) * swung.swing.rest(self.plane);
        let off = turn_of(second) * wanted.inverse();
        let turned = if off.w < 0.0 { -off } else { off }.to_scaled_axis();
        let turning = wide(other.angvel()) - wide(one.angvel());

        let point = wide(second.translation);
        let gives = [one, other]
            .into_iter()
            .filter(|body| body.is_dynamic())
            .map(|body| about_the_point(body, point))
            .filter(|inertia| inertia.determinant() > LEAST_THAT_TURNS)
            .fold(DMat3::ZERO, |sum, inertia| sum + inertia.inverse());

        let axes = if self.plane.is_some() {
            vec![(DVec3::Z, gives.z_axis.z.recip())]
        } else if gives.determinant() > 0.0 {
            principal(gives.inverse()).to_vec()
        } else {
            Vec::new()
        };
        let torque = axes
            .into_iter()
            .filter(|(_, inertia)| inertia.is_finite() && *inertia > LEAST_THAT_TURNS)
            .map(|(axis, inertia)| {
                let (turned, turning) = (turned.dot(axis), turning.dot(axis));

                axis * swung.swing.torque(turned, turning, inertia, seconds)
            })
            .sum();

        Some(Drawn {
            bodies: swung.bodies,
            torque,
        })
    }
}
