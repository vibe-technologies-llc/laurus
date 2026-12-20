use std::f64::consts::PI;

use bevy_ecs::{component::Component, entity::Entity, world::World};
use glam::{DQuat, DVec3};

use crate::{
    hanging::{Hanging, would_be_a_body},
    joints::{AXIS_OF_A_HINGE, Held, Hinge, Holds, Meeting, Rail, Rope, Socket, Spring, Weld},
    physics::{pose_of, turn_of, wide},
};

const ARM_OF_WHAT_STANDS_ON_THE_AXIS: f64 = 0.5;
const ON_THE_AXIS: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    pub arm: DVec3,
    pub stands: f64,
    pub limits: Option<[f64; 2]>,
    pub rests_at: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sliding {
    pub beside: DVec3,
    pub stands: f64,
    pub limits: Option<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swinging {
    pub hangs: DVec3,
    pub up: DVec3,
    pub leans: Option<f64>,
    pub twists: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Allows {
    Turning(Turning),
    Sliding(Sliding),
    Swinging(Swinging),
    Nothing,
    Straying { as_far_as: f64 },
    Springing { rests_at: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub of: Entity,
    pub at: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub one: Option<End>,
    pub other: Option<End>,
    pub allows: Allows,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub at: DVec3,
    pub turned: DQuat,
    pub holds: Vec<Hold>,
    pub is_broken: bool,
}

impl Turning {
    pub(crate) fn of(meeting: &Meeting, limits: Option<[f64; 2]>, rests_at: Option<f64>) -> Self {
        let [joint, other] = meeting.about(AXIS_OF_A_HINGE);

        let turned = turn_of(joint.inv_mul(&(meeting.other_in_joint * other)));
        let twice = 2.0 * turned.x.atan2(turned.w);
        let stands = twice - 2.0 * PI * (twice / (2.0 * PI)).round();

        let from_the_axis =
            wide(meeting.other_in_joint.translation).reject_from_normalized(AXIS_OF_A_HINGE);
        let arm = if from_the_axis.length() > ON_THE_AXIS {
            DQuat::from_axis_angle(AXIS_OF_A_HINGE, -stands) * from_the_axis
        } else {
            DVec3::X * ARM_OF_WHAT_STANDS_ON_THE_AXIS
        };

        Self {
            arm,
            stands,
            limits,
            rests_at,
        }
    }

    pub fn arm_at(&self, bearing: f64) -> DVec3 {
        DQuat::from_axis_angle(AXIS_OF_A_HINGE, bearing) * self.arm
    }
}

impl Joint {
    pub fn point(&self, of_its_own: DVec3) -> DVec3 {
        self.at + self.turned * of_its_own
    }
}

fn joint_held_by(world: &World, entity: Entity) -> Option<&dyn Holds> {
    fn one<T: Holds + Component>(world: &World, entity: Entity) -> Option<&dyn Holds> {
        world.get::<T>(entity).map(|joint| joint as &dyn Holds)
    }

    one::<Hinge>(world, entity)
        .or_else(|| one::<Rail>(world, entity))
        .or_else(|| one::<Socket>(world, entity))
        .or_else(|| one::<Weld>(world, entity))
        .or_else(|| one::<Rope>(world, entity))
        .or_else(|| one::<Spring>(world, entity))
}

pub fn joint_of(world: &World, entity: Entity) -> Option<Joint> {
    let how = joint_held_by(world, entity)?;
    let stands = pose_of(&world.standing(entity));
    let held = Held::by(world, entity, |entity| would_be_a_body(world, entity));

    let between = |held: Held| {
        let pose = |of: Entity| pose_of(&world.standing(of));
        let end = |of: Entity| End {
            of,
            at: wide(pose(of).translation),
        };

        Hold {
            one: held.above.map(end),
            other: held.below.map(end),
            allows: how.allows(&Meeting::of(
                stands,
                held.above.map(pose),
                held.below.map(pose),
            )),
        }
    };
    let of_nothing = || between(Held::default());

    let mut holds: Vec<Hold> = held.into_iter().map(between).collect();

    if holds.is_empty() {
        holds.push(of_nothing());
    }

    Some(Joint {
        at: wide(stands.translation),
        turned: turn_of(stands),
        holds,
        is_broken: how.is_broken(),
    })
}

pub fn joints_that_hold(world: &World, body: Entity) -> Vec<Entity> {
    if !would_be_a_body(world, body) {
        return Vec::new();
    }

    let is_a_joint = |entity: &Entity| joint_held_by(world, *entity).is_some();
    let mut joints: Vec<Entity> = world
        .all_above(body)
        .take_while(|entity| !would_be_a_body(world, *entity))
        .filter(is_a_joint)
        .collect();

    world.each_below(body, |entity| {
        let is_another = entity != body && would_be_a_body(world, entity);

        joints.extend(Some(entity).filter(|entity| !is_another && is_a_joint(entity)));

        !is_another
    });

    joints
}
