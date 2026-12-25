use bevy_ecs::{
    entity::Entity,
    query::{Or, With},
    world::World,
};
use glam::DVec3;
use laurus_physics::{
    Hinge, Moves, Physics, Rail, Rope, Socket, Spring, Vehicle, Weld, joint_of, treads_of,
};

use crate::solid_lines::{Lines, Segment, lines_of_a_bulk, lines_of_a_joint, lines_of_a_tread};

pub const MOST_SOLID_LINES: usize = 16_384;
const FARTHEST_SOLID: f64 = 60.0;
const FARTHEST_OF_A_MESH: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Still,
    Led,
    Loose,
    Asleep,
    LetsThrough,
    Joint,
    FaintJoint,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SolidLines {
    pub lines: Vec<(Segment, Ink)>,
    pub leaves_some_out: bool,
}

type Jointed = Or<(
    With<Hinge>,
    With<Rail>,
    With<Socket>,
    With<Weld>,
    With<Rope>,
    With<Spring>,
)>;

impl SolidLines {
    fn takes(&mut self, lines: impl IntoIterator<Item = Segment>, ink: Ink) {
        for line in lines {
            if self.lines.len() >= MOST_SOLID_LINES {
                self.leaves_some_out = true;

                return;
            }

            self.lines.push((line, ink));
        }
    }

    fn takes_both(&mut self, lines: Lines) {
        self.takes(lines.faint, Ink::FaintJoint);
        self.takes(lines.plain, Ink::Joint);
    }
}

const fn ink_of(moves: Moves, lets_through: bool) -> Ink {
    if lets_through {
        return Ink::LetsThrough;
    }

    match moves {
        Moves::Never => Ink::Still,
        Moves::Led => Ink::Led,
        Moves::Loose => Ink::Loose,
        Moves::Asleep => Ink::Asleep,
    }
}

fn takes_the_solids(drawn: &mut SolidLines, world: &World, eye: DVec3) {
    let Some(physics) = world.get_resource::<Physics>() else {
        return;
    };

    for solid in physics.solids_about(eye, FARTHEST_SOLID) {
        let edges_left = MOST_SOLID_LINES.saturating_sub(drawn.lines.len());

        if edges_left == 0 {
            drawn.leaves_some_out = true;

            return;
        }

        let outlined = solid.outlined(eye, FARTHEST_OF_A_MESH, edges_left);
        let ink = ink_of(solid.moves, solid.lets_through);

        drawn.leaves_some_out |= outlined.leaves_some_out;
        drawn.takes(outlined.bulks.iter().flat_map(lines_of_a_bulk), ink);
    }
}

fn takes_the_joints(
    drawn: &mut SolidLines,
    world: &mut World,
    eye: DVec3,
    metres_a_point: &dyn Fn(DVec3) -> f64,
) {
    let mut jointed = world.query_filtered::<Entity, Jointed>();

    let mut joints: Vec<_> = jointed
        .iter(world)
        .filter_map(|entity| joint_of(world, entity))
        .filter(|joint| joint.at.distance(eye) <= FARTHEST_SOLID)
        .collect();

    joints.sort_by(|one, other| {
        one.at
            .distance_squared(eye)
            .total_cmp(&other.at.distance_squared(eye))
    });

    for joint in joints {
        drawn.takes_both(lines_of_a_joint(&joint, metres_a_point(joint.at)));
    }
}

fn takes_the_wheels(drawn: &mut SolidLines, world: &mut World, eye: DVec3) {
    let mut driven = world.query_filtered::<Entity, With<Vehicle>>();

    let treads: Vec<_> = driven
        .iter(world)
        .flat_map(|vehicle| treads_of(world, vehicle))
        .filter(|tread| tread.hub.distance(eye) <= FARTHEST_SOLID)
        .collect();

    for tread in &treads {
        drawn.takes_both(lines_of_a_tread(tread));
    }
}

pub fn solid_lines_of(
    world: &mut World,
    eye: DVec3,
    metres_a_point: &dyn Fn(DVec3) -> f64,
) -> SolidLines {
    let mut drawn = SolidLines::default();

    takes_the_joints(&mut drawn, world, eye, metres_a_point);
    takes_the_wheels(&mut drawn, world, eye);
    takes_the_solids(&mut drawn, world, eye);
    drawn
}
