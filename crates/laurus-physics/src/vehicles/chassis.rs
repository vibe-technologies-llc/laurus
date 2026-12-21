use glam::{DMat3, DVec3};
use rapier3d_f64::prelude::RigidBody;

use crate::physics::wide;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chassis {
    pub middle: DVec3,
    pub velocity: DVec3,
    pub spin: DVec3,
    pub pushed: DVec3,
    pub twisted: DVec3,
    light: f64,
    hard_to_turn: DMat3,
}

impl Chassis {
    pub fn of(body: &RigidBody) -> Self {
        let held = body.mass_properties();
        let turning = held.effective_world_inv_inertia;

        Self {
            middle: wide(body.center_of_mass()),
            velocity: wide(body.linvel()),
            spin: wide(body.angvel()),
            pushed: DVec3::ZERO,
            twisted: DVec3::ZERO,
            light: 1.0 / body.mass().max(f64::EPSILON),
            hard_to_turn: DMat3::from_cols_array(&[
                turning.m11,
                turning.m12,
                turning.m13,
                turning.m12,
                turning.m22,
                turning.m23,
                turning.m13,
                turning.m23,
                turning.m33,
            ]),
        }
    }

    pub fn at(&self, point: DVec3) -> DVec3 {
        self.velocity + self.spin.cross(point - self.middle)
    }

    pub fn heavy_along(&self, point: DVec3, way: DVec3) -> f64 {
        let arm = (point - self.middle).cross(way);

        1.0 / (self.light + arm.dot(self.hard_to_turn * arm)).max(f64::EPSILON)
    }

    pub fn is_pushed(&mut self, impulse: DVec3, at: DVec3) {
        let twist = (at - self.middle).cross(impulse);

        self.velocity += impulse * self.light;
        self.spin += self.hard_to_turn * twist;
        self.pushed += impulse;
        self.twisted += twist;
    }

    pub fn falls(&mut self, by: DVec3) {
        self.velocity += by;
    }

    pub fn kilograms(&self) -> f64 {
        1.0 / self.light
    }
}
