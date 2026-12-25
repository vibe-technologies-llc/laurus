use bevy_ecs::{component::Component, entity::Entity, world::World};
use glam::{DVec3, Vec3};
use rapier3d_f64::prelude::RigidBody;

use crate::{
    form::vector,
    physics::wide,
    plane::{Plane, flat},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shove {
    Push(Vec3),
    PushAt { impulse: Vec3, at: DVec3 },
    Twist(Vec3),
}

#[derive(Debug, Default, Component)]
pub struct Shoved(pub(crate) Vec<Shove>);

pub fn shove(world: &mut World, entity: Entity, shove: Shove) {
    world
        .entity_mut(entity)
        .entry::<Shoved>()
        .or_default()
        .get_mut()
        .0
        .push(shove);
}

impl Shove {
    fn felt_in(self, plane: Option<Plane>, middle: DVec3) -> Self {
        if plane.is_none() {
            return self;
        }

        match self {
            Self::Push(impulse) => Self::Push(flat(impulse)),
            Self::PushAt { impulse, at } => Self::PushAt {
                impulse: flat(impulse),
                at: at.with_z(middle.z),
            },
            Self::Twist(impulse) => Self::Twist(impulse * Vec3::Z),
        }
    }

    pub(crate) fn is_taken_by(self, body: &mut RigidBody, plane: Option<Plane>) {
        match self.felt_in(plane, wide(body.center_of_mass())) {
            Self::Push(impulse) => body.apply_impulse(vector(impulse.as_dvec3()), true),

            Self::PushAt { impulse, at } => {
                body.apply_impulse_at_point(vector(impulse.as_dvec3()), vector(at), true);
            }

            Self::Twist(impulse) => body.apply_torque_impulse(vector(impulse.as_dvec3()), true),
        }
    }
}
