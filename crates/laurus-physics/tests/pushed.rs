use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Fluid, Moving, Shove, Solid, shove};
use laurus_scene::{Flat, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const A_PUSH: Vec3 = Vec3::new(10.0, 0.0, 0.0);

fn weightless(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        gravity: 0.0,
        spin_drag: 0.0,
        ..Body::default()
    }
}

fn moving(yard: &Yard, entity: Entity) -> Moving {
    *yard.world.get::<Moving>(entity).expect("it moves")
}

fn floating(yard: &mut Yard, x: f64, kilograms: f32, size: [f64; 3]) -> Entity {
    let thing = yard.put((at([x, 0.0, 0.0]), slab(size), weightless(kilograms)));

    yard.steps(1);
    thing
}

#[test]
fn the_same_impulse_moves_a_heavy_body_less_by_the_ratio_of_the_masses() {
    let mut yard = Yard::empty();

    let light = floating(&mut yard, -10.0, 2.0, [1.0; 3]);
    let heavy = floating(&mut yard, 10.0, 10.0, [1.0; 3]);

    for thing in [light, heavy] {
        shove(&mut yard.world, thing, Shove::Push(A_PUSH));
    }

    yard.steps(1);

    let light = moving(&yard, light);
    let heavy = moving(&yard, heavy);

    assert!((light.velocity.x - 5.0).abs() < 1e-4, "{light:?}");
    assert!((heavy.velocity.x - 1.0).abs() < 1e-4, "{heavy:?}");
    assert!(light.spin.length() < 1e-6, "{light:?}");
}

#[test]
fn a_push_off_the_middle_turns_by_the_cross_product_and_the_inertia_of_a_box() {
    let mut yard = Yard::empty();

    let thing = floating(&mut yard, 0.0, 6.0, [1.0, 2.0, 3.0]);

    shove(
        &mut yard.world,
        thing,
        Shove::PushAt {
            impulse: Vec3::new(0.0, 0.0, -6.0),
            at: DVec3::new(0.5, 0.0, 0.0),
        },
    );
    yard.steps(1);

    let moves = moving(&yard, thing);

    assert!(
        (moves.velocity - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-4,
        "{moves:?}"
    );
    assert!(
        (moves.spin - Vec3::new(0.0, 0.6, 0.0)).length() < 1e-4,
        "{moves:?}"
    );
}

#[test]
fn a_twist_turns_a_box_by_its_inertia_about_that_axis() {
    let mut yard = Yard::empty();

    let thing = floating(&mut yard, 0.0, 6.0, [1.0, 2.0, 3.0]);

    shove(
        &mut yard.world,
        thing,
        Shove::Twist(Vec3::new(0.0, 10.0, 0.0)),
    );
    yard.steps(1);

    let moves = moving(&yard, thing);

    assert!((moves.spin.y - 2.0).abs() < 1e-4, "{moves:?}");
    assert!(moves.velocity.length() < 1e-6, "{moves:?}");
}

#[test]
fn two_pushes_in_one_step_add_up_and_build_on_a_velocity_set_before_them() {
    let mut yard = Yard::empty();

    let thing = floating(&mut yard, 0.0, 10.0, [1.0; 3]);

    yard.world
        .get_mut::<Moving>(thing)
        .expect("it moves")
        .velocity = Vec3::X * 3.0;

    for _ in 0..2 {
        shove(&mut yard.world, thing, Shove::Push(A_PUSH));
    }

    yard.steps(1);

    let moves = moving(&yard, thing);

    assert!((moves.velocity.x - 5.0).abs() < 1e-4, "{moves:?}");
}

#[test]
fn a_push_given_to_a_body_not_yet_made_is_taken_once_it_is() {
    let mut yard = Yard::empty();

    let thing = yard.put((at([0.0; 3]), slab([1.0; 3]), weightless(10.0)));

    shove(&mut yard.world, thing, Shove::Push(A_PUSH));
    yard.steps(1);

    let moves = moving(&yard, thing);

    assert!((moves.velocity.x - 1.0).abs() < 1e-4, "{moves:?}");
}

#[test]
fn a_sleeping_body_wakes_when_it_is_pushed() {
    let mut yard = Yard::with_ground();

    let thing = yard.put((
        at([0.0, 0.5, 0.0]),
        slab([1.0; 3]),
        Body {
            kilograms: Some(10.0),
            ..Body::default()
        },
    ));

    yard.steps(6 * A_SECOND);

    let lay = yard.at(thing);

    yard.steps(A_SECOND);

    assert_eq!(yard.at(thing), lay);

    shove(&mut yard.world, thing, Shove::Push(A_PUSH * 5.0));
    yard.steps(A_SECOND / 2);

    assert!(yard.at(thing).x > lay.x + 0.3, "{}", yard.at(thing));
}

#[test]
fn a_flat_scene_stays_flat_however_it_is_pushed() {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls: false,
            ..Flat::default()
        },
    ));

    let thing = floating(&mut yard, 0.0, 10.0, [1.0; 3]);

    shove(&mut yard.world, thing, Shove::Push(Vec3::Z * 50.0));
    yard.steps(1);

    let unmoved = moving(&yard, thing);

    shove(
        &mut yard.world,
        thing,
        Shove::Twist(Vec3::new(5.0, 5.0, 5.0)),
    );
    shove(
        &mut yard.world,
        thing,
        Shove::PushAt {
            impulse: Vec3::new(10.0, 0.0, 10.0),
            at: DVec3::new(0.0, 0.0, 30.0),
        },
    );
    yard.steps(1);

    let moves = moving(&yard, thing);

    assert_eq!(unmoved, Moving::default());
    assert!(moves.velocity.x > 0.5, "{moves:?}");
    assert_eq!(moves.velocity.z, 0.0);
    assert_eq!([moves.spin.x, moves.spin.y], [0.0; 2]);
    assert!(moves.spin.z > 0.5, "{moves:?}");
    assert_eq!(yard.at(thing).z, 0.0);
}

#[test]
fn a_body_pushed_every_step_still_floats_as_one_left_alone() {
    let mut yard = Yard::empty();

    let mut pool_and_thing = |x: f64| {
        yard.put((
            at([x, -5.0, 0.0]),
            Solid {
                size: [40.0, 10.0, 40.0],
                ..Solid::default()
            },
            Fluid::default(),
        ));
        yard.put((
            at([x, -2.0, 0.0]),
            slab([1.0; 3]),
            Body {
                kilograms: Some(400.0),
                ..Body::default()
            },
        ))
    };

    let pushed = pool_and_thing(0.0);
    let left = pool_and_thing(100.0);

    for _ in 0..A_SECOND {
        shove(&mut yard.world, pushed, Shove::Push(Vec3::X));
        yard.steps(1);
    }

    let (rose, floated) = (yard.at(pushed).y, yard.at(left).y);

    assert!(floated > -1.5, "{floated}");
    assert!((rose - floated).abs() < 1e-2, "{rose} {floated}");
}
