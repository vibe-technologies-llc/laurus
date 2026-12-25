use std::f64::consts::PI;

use bevy_ecs::{component::Component, entity::Entity, world::World};
use glam::{DQuat, DVec3};

use crate::{
    hanging::{Hanging, would_be_a_body},
    joints::{Held, Hinge, Holds, Meeting, Rail, Rope, Socket, Spring, Weld},
    physics::{turn_of, wide},
    plane::Plane,
};

const ARM_OF_WHAT_STANDS_ON_THE_AXIS: f64 = 0.5;
const ON_THE_AXIS: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    pub about: DVec3,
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
    pub rests_at: Option<f64>,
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

impl Meeting {
    pub(crate) fn turned_about(&self) -> f64 {
        let [joint, other] = self.about(self.turns_about);

        let turned = turn_of(joint.inv_mul(&(self.other_in_joint * other)));
        let twice = 2.0 * turned.x.atan2(turned.w);

        twice - 2.0 * PI * (twice / (2.0 * PI)).round()
    }
}

impl Turning {
    pub(crate) fn of(meeting: &Meeting, limits: Option<[f64; 2]>, rests_at: Option<f64>) -> Self {
        let about = meeting.turns_about;
        let stands = meeting.turned_about();

        let from_the_axis = wide(meeting.other_in_joint.translation).reject_from_normalized(about);
        let arm = if from_the_axis.length() > ON_THE_AXIS {
            DQuat::from_axis_angle(about, -stands) * from_the_axis
        } else {
            DVec3::X * ARM_OF_WHAT_STANDS_ON_THE_AXIS
        };

        Self {
            about,
            arm,
            stands,
            limits,
            rests_at,
        }
    }

    pub fn arm_at(&self, bearing: f64) -> DVec3 {
        DQuat::from_axis_angle(self.about, bearing) * self.arm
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
    let plane = Plane::of_the_world(world);
    let at = world.standing(entity).at;
    let stands = Plane::pose_in(plane, &world.standing(entity));
    let held = Held::by(world, entity, |entity| would_be_a_body(world, entity));

    let between = |held: Held| {
        let pose = |of: Entity| Plane::pose_in(plane, &world.standing(of));
        let end = |of: Entity| End {
            of,
            at: world.standing(of).at,
        };

        Hold {
            one: held.above.map(end),
            other: held.below.map(end),
            allows: how.allows(&Meeting::of(
                stands,
                [held.above, held.below].map(|end| end.map(pose)),
                plane,
            )),
        }
    };
    let of_nothing = || between(Held::default());

    let mut holds: Vec<Hold> = held.into_iter().map(between).collect();

    if holds.is_empty() {
        holds.push(of_nothing());
    }

    Some(Joint {
        at,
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
