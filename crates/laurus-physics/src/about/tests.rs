use bevy_ecs::entity::Entity;
use glam::DVec3;
use rapier3d_f64::prelude::{ColliderBuilder, Pose, RigidBodyBuilder, SharedShape, Vector};

use super::{Moves, Outlined};
use crate::{
    bulk::Contour,
    physics::{Physics, owned_by},
};

const A_HAIR: f64 = 1e-6;

fn entity(at: u32) -> Entity {
    Entity::from_raw_u32(at).expect("an entity")
}

fn stepped(physics: &mut Physics) {
    physics.world.step();
}

fn outlined_of(physics: &Physics, eye: DVec3, most_edges: usize) -> Vec<Outlined> {
    physics
        .solids_about(eye, 100.0)
        .iter()
        .map(|solid| solid.outlined(eye, 100.0, most_edges))
        .collect()
}

#[test]
fn every_solid_about_is_told_nearest_first_with_how_it_moves_and_who_it_is() {
    let mut physics = Physics::default();
    let still = ColliderBuilder::cuboid(1.0, 1.0, 1.0)
        .translation(Vector::new(10.0, 0.0, 0.0))
        .user_data(owned_by(entity(1)))
        .build();
    let led = physics.world.bodies.insert(
        RigidBodyBuilder::kinematic_position_based().translation(Vector::new(3.0, 0.0, 0.0)),
    );
    let loose = physics
        .world
        .bodies
        .insert(RigidBodyBuilder::dynamic().translation(Vector::new(5.0, 0.0, 0.0)));
    let asleep = physics.world.bodies.insert(
        RigidBodyBuilder::dynamic()
            .translation(Vector::new(7.0, 0.0, 0.0))
            .sleeping(true),
    );

    physics.world.colliders.insert(still);

    for (body, at, lets_through) in [(led, 2, false), (loose, 3, true), (asleep, 4, false)] {
        physics.world.colliders.insert_with_parent(
            ColliderBuilder::ball(0.5)
                .sensor(lets_through)
                .user_data(owned_by(entity(at))),
            body,
            &mut physics.world.bodies,
        );
    }

    stepped(&mut physics);

    let told: Vec<(Option<Entity>, Moves, bool)> = physics
        .solids_about(DVec3::ZERO, 100.0)
        .iter()
        .map(|solid| (solid.of, solid.moves, solid.lets_through))
        .collect();

    assert_eq!(
        told,
        vec![
            (Some(entity(2)), Moves::Led, false),
            (Some(entity(3)), Moves::Loose, true),
            (Some(entity(4)), Moves::Asleep, false),
            (Some(entity(1)), Moves::Never, false),
        ]
    );
    assert_eq!(physics.solids_about(DVec3::ZERO, 4.0).len(), 1);
}

#[test]
fn a_capsule_that_lies_is_told_along_its_spine_wherever_it_lies() {
    let mut physics = Physics::default();
    let [from, to] = [Vector::new(1.0, 2.0, 3.0), Vector::new(4.0, 2.0, 3.0)];

    physics
        .world
        .colliders
        .insert(ColliderBuilder::new(SharedShape::capsule(from, to, 0.5)));
    stepped(&mut physics);

    let told = outlined_of(&physics, DVec3::ZERO, 100);
    let bulk = &told[0].bulks[0];
    let ends = [-1.5, 1.5].map(|end| bulk.at + bulk.turned * DVec3::new(0.0, end, 0.0));

    assert_eq!(
        bulk.contour,
        Contour::Capsule {
            half: 1.5,
            round: 0.5
        }
    );
    assert!(
        ends[0].distance(DVec3::new(1.0, 2.0, 3.0)) < A_HAIR,
        "{ends:?}"
    );
    assert!(
        ends[1].distance(DVec3::new(4.0, 2.0, 3.0)) < A_HAIR,
        "{ends:?}"
    );
}

#[test]
fn a_mesh_is_told_by_each_of_its_edges_once_and_the_nearest_of_them_where_more_there_are() {
    let mut physics = Physics::default();
    let points = vec![
        Vector::new(0.0, 0.0, 0.0),
        Vector::new(1.0, 0.0, 0.0),
        Vector::new(1.0, 0.0, 1.0),
        Vector::new(0.0, 0.0, 1.0),
    ];
    let mesh = SharedShape::trimesh(points, vec![[0, 1, 2], [0, 2, 3]]).expect("a mesh");

    physics.world.colliders.insert(
        ColliderBuilder::new(mesh).position(Pose::from_translation(Vector::new(0.0, -1.0, 0.0))),
    );
    stepped(&mut physics);

    let whole = outlined_of(&physics, DVec3::ZERO, 100);
    let cut = outlined_of(&physics, DVec3::ZERO, 2);
    let edges_of = |outlined: &Outlined| match &outlined.bulks[0].contour {
        Contour::Edges(edges) => edges.len(),
        _ => 0,
    };

    assert_eq!(edges_of(&whole[0]), 5);
    assert!(!whole[0].leaves_some_out);
    assert_eq!(edges_of(&cut[0]), 2);
    assert!(cut[0].leaves_some_out);
}
