use bevy_ecs::entity::Entity;
use glam::{DVec3, Mat3};
use laurus_physics::{Body, Moving, Socket, Spring};
use laurus_scene::{Flat, Place, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const NEAR_ENOUGH: f32 = 0.6;
const HUB: [f64; 3] = [0.0, 3.0, 0.0];

fn weightless(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        gravity: 0.0,
        spin_drag: 0.0,
        ..Body::default()
    }
}

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        spin_drag: 0.0,
        ..Body::default()
    }
}

fn resting_at(rests_at: [f32; 3]) -> Socket {
    Socket {
        rests_at: Some(rests_at),
        ..Socket::default()
    }
}

fn turned_to([bearing, pitch, roll]: [f32; 3], offset: [f64; 3]) -> Place {
    let place = Place {
        bearing,
        pitch,
        roll,
        ..Place::default()
    };
    let moved = place.turned().as_dmat3() * DVec3::from(offset);

    Place {
        at: moved.to_array(),
        ..place
    }
}

fn hung(yard: &mut Yard, socket: Socket, place: Place, body: Body) -> (Entity, Entity) {
    let hub = yard.put((at(HUB), socket));
    let held = yard.put_in(hub, (place, slab([0.4, 0.4, 0.4]), body));

    (hub, held)
}

fn degrees_from(yard: &Yard, held: Entity, rest: [f32; 3]) -> f32 {
    let stands: Mat3 = yard.place(held).turned();
    let wanted = turned_to(rest, [0.0; 3]).turned();

    let between = wanted.transpose() * stands;
    let trace = between.x_axis.x + between.y_axis.y + between.z_axis.z;

    ((trace - 1.0) / 2.0).clamp(-1.0, 1.0).acos().to_degrees()
}

fn is_still(yard: &Yard, entity: Entity) -> bool {
    yard.world.get::<Moving>(entity) == Some(&Moving::default())
}

#[test]
fn a_socket_led_aside_returns_to_its_rest_about_every_axis_without_swinging_through() {
    for (axis, rest) in [
        (0, [0.0; 3]),
        (1, [0.0; 3]),
        (2, [0.0; 3]),
        (0, [30.0, 0.0, 0.0]),
        (1, [0.0, -20.0, 0.0]),
        (2, [0.0, 0.0, 40.0]),
    ] {
        let mut led = rest;

        led[axis] += 70.0;

        let mut yard = Yard::empty();

        let (_, held) = hung(
            &mut yard,
            resting_at(rest),
            turned_to(led, [0.0, -0.6, 0.0]),
            weightless(8.0),
        );
        let mut before = degrees_from(&yard, held, rest);

        for step in 0..A_SECOND * 10 {
            yard.steps(1);

            let off = degrees_from(&yard, held, rest);

            assert!(
                off < before + 0.05,
                "{axis} {rest:?} {step}: {off} {before}"
            );

            before = off;
        }

        assert!(before < NEAR_ENOUGH, "{axis} {rest:?}: {before}");
        assert!(is_still(&yard, held), "{axis} {rest:?}");
    }
}

#[test]
fn a_socket_tilted_every_way_at_once_comes_to_that_tilt() {
    let rest = [50.0, -35.0, 25.0];
    let mut yard = Yard::empty();

    let (_, held) = hung(
        &mut yard,
        resting_at(rest),
        turned_to([-60.0, 40.0, -30.0], [0.0; 3]),
        weightless(8.0),
    );

    yard.steps(A_SECOND * 12);

    assert!(
        degrees_from(&yard, held, rest) < NEAR_ENOUGH,
        "{:?}",
        yard.place(held)
    );
}

#[test]
fn a_weight_on_a_drawn_socket_sags_as_far_as_its_weight_over_the_pull() {
    let socket = Socket {
        pull: 200.0,
        ..resting_at([0.0; 3])
    };
    let mut yard = Yard::empty();

    let (_, held) = hung(&mut yard, socket, at([0.0, 0.0, 0.5]), weighing(5.0));

    yard.steps(A_SECOND * 15);

    let sags = f64::from(yard.place(held).pitch).to_radians().abs();
    let torque = 5.0 * 9.81 * 0.5 * sags.cos();
    let drawn = 200.0 / std::f64::consts::FRAC_PI_2 * sags;

    assert!(
        (drawn - torque).abs() < 0.05 * torque,
        "{sags} {drawn} {torque}"
    );
    assert!(
        is_still(&yard, held),
        "{:?}",
        yard.world.get::<Moving>(held)
    );
}

#[test]
fn a_socket_whose_rest_a_script_moves_follows_it_out_of_sleep() {
    let mut yard = Yard::empty();

    let (hub, held) = hung(
        &mut yard,
        resting_at([0.0; 3]),
        at([0.0; 3]),
        weightless(4.0),
    );

    yard.steps(A_SECOND * 5);

    assert!(is_still(&yard, held));

    yard.world
        .get_mut::<Socket>(hub)
        .expect("a socket")
        .rests_at = Some([0.0, 0.0, 50.0]);
    yard.steps(A_SECOND * 10);

    assert!(
        degrees_from(&yard, held, [0.0, 0.0, 50.0]) < NEAR_ENOUGH,
        "{:?}",
        yard.place(held)
    );
}

#[test]
fn a_socket_with_no_rest_stays_where_it_is_led() {
    let mut yard = Yard::empty();
    let socket = Socket {
        pull: 900.0,
        slowed: 3.0,
        ..Socket::default()
    };

    let (_, held) = hung(
        &mut yard,
        socket,
        turned_to([0.0, 0.0, 40.0], [0.0; 3]),
        weightless(4.0),
    );

    yard.steps(A_SECOND * 3);

    assert!(degrees_from(&yard, held, [0.0, 0.0, 40.0]) < NEAR_ENOUGH);
}

#[test]
fn a_rest_past_how_far_a_socket_leans_or_twists_is_held_at_the_limit() {
    for (rest, limited) in [
        ([0.0, 0.0, 80.0], [0.0, 0.0, 30.0]),
        ([0.0, 80.0, 0.0], [0.0, 30.0, 0.0]),
        ([80.0, 0.0, 0.0], [30.0, 0.0, 0.0]),
    ] {
        let socket = Socket {
            leans: Some(30.0),
            twists: Some(30.0),
            ..resting_at(rest)
        };
        let mut yard = Yard::empty();

        let (_, held) = hung(&mut yard, socket, at([0.0; 3]), weightless(4.0));

        yard.steps(A_SECOND * 10);

        let off = degrees_from(&yard, held, limited);

        assert!(off < 2.0, "{rest:?}: {off} {:?}", yard.place(held));
    }
}

fn sprung(spring: Spring, from: f64, body: Body) -> (Yard, Entity) {
    let mut yard = Yard::empty();

    let hub = yard.put((at(HUB), spring));
    let weight = yard.put_in(hub, (at([0.0, from, 0.0]), slab([0.2; 3]), body));

    (yard, weight)
}

fn pulled(shortest: Option<f32>, longest: Option<f32>) -> Spring {
    Spring {
        stiffness: 100.0,
        damping: 60.0,
        shortest,
        longest,
        ..Spring::default()
    }
}

fn long(yard: &Yard, weight: Entity) -> f64 {
    (yard.at(weight).y).abs()
}

#[test]
fn a_spring_stops_at_its_longest_under_a_load_and_stays() {
    for shortest in [None, Some(0.2)] {
        let (mut yard, weight) = sprung(pulled(shortest, Some(1.3)), -1.0, weighing(10.0));

        yard.steps(A_SECOND * 10);

        let far = long(&yard, weight);

        assert!((far - 1.3).abs() < 0.02, "{far}");
    }

    let (mut yard, weight) = sprung(pulled(None, None), -1.0, weighing(10.0));

    yard.steps(A_SECOND * 10);

    assert!(long(&yard, weight) > 1.9, "{}", long(&yard, weight));
}

#[test]
fn a_spring_stops_at_its_shortest_under_a_load_and_stays() {
    let upright = Body {
        kept_from_moving: "xz".to_owned(),
        ..weighing(10.0)
    };
    let (mut yard, weight) = sprung(pulled(Some(0.6), None), 1.0, upright.clone());

    yard.steps(A_SECOND * 10);

    let far = long(&yard, weight);

    assert!((far - 0.6).abs() < 0.02, "{far}");

    let (mut yard, weight) = sprung(pulled(None, None), 1.0, upright);

    yard.steps(A_SECOND * 10);

    assert!(yard.at(weight).y < 0.1, "{}", yard.at(weight));
}

#[test]
fn bounds_of_a_spring_that_cross_are_taken_the_other_way_round() {
    let (mut yard, weight) = sprung(pulled(Some(1.6), Some(1.3)), -1.4, weighing(10.0));

    yard.steps(A_SECOND * 10);

    let far = long(&yard, weight);

    assert!((far - 1.6).abs() < 0.02, "{far}");
}

#[test]
fn a_spring_against_its_stop_breaks_under_what_the_two_of_them_bear() {
    let spring = Spring {
        breaks_over: Some(80.0),
        ..pulled(None, Some(1.3))
    };
    let (mut yard, weight) = sprung(spring, -1.0, weighing(10.0));

    yard.steps(A_SECOND * 5);

    assert!(long(&yard, weight) > 2.0, "{}", long(&yard, weight));
}

#[test]
fn a_socket_that_says_no_rest_moves_to_the_bit_as_one_that_says_nothing() {
    let swung = |socket: Socket| {
        let mut yard = Yard::empty();

        let (_, held) = hung(&mut yard, socket, at([0.6, 0.0, 0.3]), weighing(5.0));

        yard.steps(A_SECOND * 3);

        let place = yard.place(held);

        (place.at.map(f64::to_bits), place.roll.to_bits())
    };

    let unsaid = swung(Socket::default());
    let said = swung(Socket {
        pull: 900.0,
        slowed: 3.0,
        ..Socket::default()
    });

    assert_eq!(unsaid, said);
}

fn flat() -> Yard {
    let mut yard = Yard::empty();

    yard.put((Whole, Flat::default()));
    yard
}

#[test]
fn a_socket_and_a_spring_of_a_flat_scene_keep_their_rest_and_their_ends() {
    let mut yard = flat();

    let hub = yard.put((at([0.0, 3.0, 0.0]), resting_at([0.0, 0.0, 30.0])));
    let arm = yard.put_in(
        hub,
        (
            turned_to([0.0, 0.0, -45.0], [0.0; 3]),
            slab([0.4, 0.4, 0.4]),
            weightless(4.0),
        ),
    );
    let spring = yard.put((at([5.0, 3.0, 0.0]), pulled(None, Some(1.3))));
    let weight = yard.put_in(
        spring,
        (at([0.0, -1.0, 0.0]), slab([0.2; 3]), weighing(10.0)),
    );

    yard.steps(A_SECOND * 10);

    let turned = yard.place(arm).roll;

    assert!((turned - 30.0).abs() < NEAR_ENOUGH, "{:?}", yard.place(arm));
    assert!(
        (yard.at(weight).y.abs() - 1.3).abs() < 0.02,
        "{}",
        yard.at(weight)
    );
}
