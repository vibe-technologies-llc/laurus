use bevy_ecs::{hierarchy::ChildOf, schedule::Schedule, world::World};
use glam::{DVec3, Vec3};

use super::{Between, Standing, everything_stands, remembers_where_it_was, truly_standing};
use crate::{clock::Clock, parts::Place};

const A_HAIR: f32 = 1e-4;

fn set_up() -> (World, Schedule) {
    let mut schedule = Schedule::default();
    let mut world = World::new();

    schedule.add_systems(everything_stands);
    world.init_resource::<Clock>();

    (world, schedule)
}

fn at(at: [f64; 3]) -> Place {
    Place {
        at,
        ..Place::default()
    }
}

fn near(found: DVec3, wanted: [f64; 3]) -> bool {
    (found - DVec3::from(wanted)).length() < f64::from(A_HAIR)
}

#[test]
fn a_place_faces_north_turns_clockwise_and_looks_up() {
    let facing = |bearing, pitch| {
        let place = Place {
            bearing,
            pitch,
            ..Place::default()
        };

        place.turned() * Vec3::NEG_Z
    };

    assert!((facing(0.0, 0.0) - Vec3::NEG_Z).length() < A_HAIR);
    assert!((facing(90.0, 0.0) - Vec3::X).length() < A_HAIR);
    assert!((facing(180.0, 0.0) - Vec3::Z).length() < A_HAIR);
    assert!((facing(45.0, 90.0) - Vec3::Y).length() < A_HAIR);

    let leaning = Place {
        roll: 90.0,
        ..Place::default()
    };

    assert!((leaning.turned() * Vec3::Y - Vec3::X).length() < A_HAIR);
}

#[test]
fn a_place_turned_to_what_it_is_turned_by_is_where_it_was() {
    let place = Place {
        bearing: 130.0,
        pitch: -35.0,
        roll: 20.0,
        ..Place::default()
    };

    let again = Place::default().turned_to(place.turned());

    assert!((again.bearing - 130.0).abs() < 0.01, "{again:?}");
    assert!((again.pitch + 35.0).abs() < 0.01, "{again:?}");
    assert!((again.roll - 20.0).abs() < 0.01, "{again:?}");
}

#[test]
fn what_belongs_to_another_stands_where_that_one_carries_it() {
    let (mut world, mut schedule) = set_up();

    let cart = world
        .spawn((
            Standing::default(),
            Place {
                bearing: 90.0,
                scale: 2.0,
                ..at([1e6, 0.0, 0.0])
            },
        ))
        .id();
    let wheel = world
        .spawn((Standing::default(), at([0.0, 1.0, -3.0]), ChildOf(cart)))
        .id();
    let bolt = world
        .spawn((Standing::default(), at([0.0, 0.5, 0.0]), ChildOf(wheel)))
        .id();

    schedule.run(&mut world);

    let stands = |world: &World, entity| *world.get::<Standing>(entity).expect("it stands");

    assert!(near(stands(&world, wheel).at, [1e6 + 6.0, 2.0, 0.0]));
    assert!(near(stands(&world, bolt).at, [1e6 + 6.0, 3.0, 0.0]));
    assert!((stands(&world, bolt).scale() - 2.0).abs() < A_HAIR);

    world.get_mut::<Place>(cart).expect("a place").at = [0.0; 3];
    world.get_mut::<Place>(wheel).expect("a place").at = [0.0, 0.0, -1.0];
    schedule.run(&mut world);

    assert!(near(stands(&world, bolt).at, [2.0, 1.0, 0.0]));

    world.entity_mut(wheel).remove::<ChildOf>();
    schedule.run(&mut world);

    assert!(near(stands(&world, bolt).at, [0.0, 0.5, -1.0]));
}

#[test]
fn what_has_not_moved_is_not_said_to_have() {
    let (mut world, mut schedule) = set_up();

    let still = world.spawn((Standing::default(), at([1.0, 2.0, 3.0]))).id();

    schedule.run(&mut world);

    let since = world.change_tick();

    world.increment_change_tick();
    schedule.run(&mut world);

    let stood = world
        .entity(still)
        .get_change_ticks::<Standing>()
        .expect("it stands")
        .changed;

    assert!(!stood.is_newer_than(since, world.change_tick()));
}

#[test]
fn what_moves_by_steps_stands_between_the_last_two_of_them() {
    let (mut world, mut schedule) = set_up();
    let mut step = Schedule::default();

    step.add_systems(remembers_where_it_was);

    let cart = world
        .spawn((at([0.0; 3]), Between::default(), Standing::default()))
        .id();
    let lamp = world
        .spawn((at([0.0, 1.0, 0.0]), Standing::default(), ChildOf(cart)))
        .id();

    let stood = |world: &mut World, schedule: &mut Schedule, share| {
        world.resource_mut::<Clock>().share_of_a_step = share;
        schedule.run(world);

        (
            world.get::<Standing>(cart).expect("it stands").at,
            world.get::<Standing>(lamp).expect("it stands").at,
        )
    };

    step.run(&mut world);
    world.get_mut::<Place>(cart).expect("it has a place").at = [4.0, 0.0, 0.0];

    let quarter = stood(&mut world, &mut schedule, 0.25);
    let half = stood(&mut world, &mut schedule, 0.5);

    assert!(near(quarter.0, [1.0, 0.0, 0.0]), "{quarter:?}");
    assert!(near(half.1, [2.0, 1.0, 0.0]), "{half:?}");

    step.run(&mut world);

    let rested = stood(&mut world, &mut schedule, 0.0);

    assert!(near(rested.0, [4.0, 0.0, 0.0]), "{rested:?}");
}

#[test]
fn a_place_is_found_back_from_where_a_thing_stands() {
    let mut world = World::new();

    let parent = Place {
        at: [3.0, 2.0, -1.0],
        bearing: 40.0,
        pitch: 20.0,
        scale: 2.0,
        ..Place::default()
    };
    let child = Place {
        at: [1.0, 0.5, 2.0],
        bearing: -70.0,
        roll: 15.0,
        scale: 0.5,
        ..Place::default()
    };

    let above = world.spawn(parent.clone()).id();
    let below = world.spawn((child.clone(), ChildOf(above))).id();

    let standing = truly_standing(
        below,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    );
    let found = Standing::default().with(&parent).place_of(&standing);

    assert!(near(DVec3::from(found.at), child.at), "{found:?}");
    assert!((found.bearing - child.bearing).abs() < 1e-3, "{found:?}");
    assert!((found.pitch - child.pitch).abs() < 1e-3, "{found:?}");
    assert!((found.roll - child.roll).abs() < 1e-3, "{found:?}");
    assert!((found.scale - child.scale).abs() < A_HAIR, "{found:?}");
}
