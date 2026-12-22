use std::f64::consts::FRAC_PI_2;

use glam::{DQuat, DVec3};
use laurus_scene::Standing;
use rapier3d_f64::prelude::Pose;

use crate::{
    form::{pose, vector},
    physics::{pose_of, turn_of, wide},
    plane::{Plane, within_the_plane},
};

const LEAST_OF_AN_AXIS_THROUGH_THE_PICTURE: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Craft {
    in_its_body: DQuat,
    made_as: DQuat,
    is_in_a_plane: bool,
}

fn turned_by(turned: DQuat) -> Pose {
    pose(DVec3::ZERO, turned)
}

pub fn made_to_head(plane: Option<Plane>) -> DQuat {
    match plane {
        None => DQuat::IDENTITY,
        Some(plane) if plane.is_seen_from_above() => DQuat::from_rotation_x(FRAC_PI_2),
        Some(_) => DQuat::from_rotation_y(-FRAC_PI_2),
    }
}

pub fn turned_as_seen(plane: Option<Plane>, about: DVec3, radians: f64) -> DQuat {
    let made_as = made_to_head(plane);
    let axis = made_as * about;

    let is_seen = plane.is_none() || axis.z.abs() > LEAST_OF_AN_AXIS_THROUGH_THE_PICTURE;

    if is_seen {
        DQuat::from_axis_angle(axis, radians)
    } else {
        DQuat::IDENTITY
    }
}

impl Craft {
    pub fn of(plane: Option<Plane>, standing: &Standing) -> Self {
        let made_as = made_to_head(plane);

        let in_its_body = if plane.is_some() {
            let body = turn_of(Plane::pose_in(plane, standing));

            body.inverse() * turn_of(pose_of(standing)) * made_as
        } else {
            DQuat::IDENTITY
        };

        Self {
            in_its_body,
            made_as,
            is_in_a_plane: plane.is_some(),
        }
    }

    pub fn borne_by(&self, body: Pose) -> Pose {
        body * turned_by(self.in_its_body)
    }

    pub fn standing(&self, standing: &Standing) -> Pose {
        let stands = pose_of(standing) * turned_by(self.made_as);

        if self.is_in_a_plane {
            pose(within_the_plane(wide(stands.translation)), turn_of(stands))
        } else {
            stands
        }
    }

    pub fn seen_from_its_body(&self, at: DVec3) -> DVec3 {
        self.in_its_body.inverse() * at
    }

    pub fn carries(&self, on_it: Pose) -> Pose {
        if !self.is_in_a_plane {
            return on_it;
        }

        let carried = turned_by(self.made_as.inverse()) * on_it * turned_by(self.made_as);
        let across_the_plane = self.in_its_body.inverse() * DVec3::Z;

        let at = wide(carried.translation).reject_from_normalized(across_the_plane);

        Pose::from_parts(vector(at), carried.rotation)
    }
}
