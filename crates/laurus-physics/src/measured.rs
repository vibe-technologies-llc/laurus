use std::f64::consts::TAU;

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use rapier3d_f64::prelude::RigidBody;

use crate::{
    hanging::{Hanging, would_be_a_body},
    joints::{Held, Hinge, Holds, Jointed, Made, Meeting, Rail},
    physics::{Embodied, Moving, Physics, turn_of, wide},
    plane::Plane,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub at: f64,
    pub speed: f64,
}

#[derive(Clone, Copy)]
enum Way {
    About,
    Along,
}

#[derive(Clone, Copy, Default)]
struct Going {
    velocity: DVec3,
    spin: DVec3,
    middle: DVec3,
}

fn going(world: &World, body: Entity) -> Going {
    let rigid = rigid_body(world, body);

    let middle = rigid.map_or_else(
        || world.standing(body).at,
        |rigid| wide(rigid.center_of_mass()),
    );

    if let Some(rigid) = rigid.filter(|rigid| rigid.is_kinematic()) {
        return Going {
            velocity: wide(rigid.linvel()),
            spin: wide(rigid.angvel()),
            middle,
        };
    }

    let moving = world.get::<Moving>(body).copied().unwrap_or_default();

    Going {
        velocity: moving.velocity.as_dvec3(),
        spin: moving.spin.as_dvec3(),
        middle,
    }
}

fn rigid_body(world: &World, entity: Entity) -> Option<&RigidBody> {
    let body = world.get::<Embodied>(entity)?.body;

    world.get_resource::<Physics>()?.world.bodies.get(body)
}

fn wrapped(radians: f64) -> f64 {
    radians - TAU * (radians / TAU).round()
}

fn as_made(world: &World, joint: Entity, held: Held, way: Way) -> Option<f64> {
    let Made {
        bodies: [one, other],
        joint,
    } = world.get::<Jointed>(joint)?.ends_of(held)?;
    let physics = world.get_resource::<Physics>()?;

    let made = physics.world.impulse_joints.get(joint)?;

    let first = physics.world.bodies.get(one)?.position() * made.data.local_frame1;
    let second = physics.world.bodies.get(other)?.position() * made.data.local_frame2;

    let apart = first.inv_mul(&second);

    Some(match way {
        Way::Along => apart.translation.x,
        Way::About => wrapped(2.0 * apart.rotation.x.atan2(apart.rotation.w)),
    })
}

pub fn measure_of(world: &World, joint: Entity) -> Option<Measure> {
    let (way, is_broken) = world
        .get::<Hinge>(joint)
        .map(|hinge| (Way::About, hinge.is_broken()))
        .or_else(|| {
            world
                .get::<Rail>(joint)
                .map(|rail| (Way::Along, rail.is_broken()))
        })?;

    if is_broken {
        return None;
    }

    let held = Held::by(world, joint, |entity| would_be_a_body(world, entity))
        .into_iter()
        .next()?;
    let plane = Plane::of_the_world(world);
    let pose = |entity| Plane::pose_in(plane, &world.standing(entity));
    let stands = pose(joint);

    let meeting = Meeting::of(
        stands,
        [held.above, held.below].map(|end| end.map(pose)),
        plane,
    );

    let at = match held.below {
        None => as_made(world, joint, held, way),
        Some(_) => None,
    };
    let at = at.unwrap_or_else(|| match way {
        Way::Along => wide(meeting.other_in_joint.translation).y,
        Way::About => meeting.turned_about(),
    });

    let [above, below] = [held.above, held.below].map(|end| end.map(|end| going(world, end)));
    let above = above.unwrap_or_default();

    let below = below.unwrap_or(Going {
        middle: above.middle,
        ..Going::default()
    });

    let speed = match way {
        Way::Along => {
            let along = turn_of(stands) * DVec3::Y;
            let carried = above.spin.cross(below.middle - above.middle);

            (below.velocity - above.velocity - carried).dot(along)
        }

        Way::About => (below.spin - above.spin).dot(turn_of(stands) * meeting.turns_about),
    };

    Some(match way {
        Way::Along => Measure { at, speed },
        Way::About => Measure {
            at: at.to_degrees(),
            speed: speed.to_degrees(),
        },
    })
}
