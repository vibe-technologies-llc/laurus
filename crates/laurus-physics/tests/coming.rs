use glam::{DVec3, Vec3};
use laurus_physics::{Body, Comes, Moving, Physics, Solid, Walker};
use laurus_scene::Place;

use crate::yard::{Yard, at, slab};

fn led() -> Body {
    Body {
        moves: "led".to_owned(),
        ..Body::default()
    }
}

fn comes(yard: &mut Yard) -> Vec<Comes> {
    let mut physics = yard.world.resource_mut::<Physics>();

    physics.notes_what_lies();
    physics.what_comes()
}

fn is_covered(rounds: &[Comes], at: DVec3) -> bool {
    rounds
        .iter()
        .any(|round| (round.middle - at).with_y(0.0).length() <= round.round + 1e-6)
}

#[test]
fn a_led_thing_comes_while_it_moves_and_is_covered_along_its_length_however_it_is_turned() {
    let mut yard = Yard::with_ground();

    let car = yard.put((
        Place {
            bearing: 30.0,
            ..at([0.0, 1.0, 0.0])
        },
        slab([1.8, 1.4, 4.5]),
        led(),
    ));

    yard.put((at([5.0, 0.0, 0.0]), Walker::default()));
    yard.steps(1);

    assert_eq!(comes(&mut yard), []);

    yard.world.get_mut::<Place>(car).expect("a place").at = [0.1, 1.0, 0.0];
    yard.steps(1);

    let rounds = comes(&mut yard);
    let turned = glam::DQuat::from_rotation_y(-30.0_f64.to_radians());

    assert_eq!(rounds.len(), 3);

    for [x, z] in [[0.9, 2.25], [-0.9, 2.25], [0.9, 0.0], [-0.9, -2.25]] {
        let corner = DVec3::new(0.1, 0.0, 0.0) + turned * DVec3::new(x, 0.0, z);

        assert!(is_covered(&rounds, corner), "{corner} of {rounds:?}");
    }

    for round in &rounds {
        assert_eq!(round.body, car);
        assert!((round.velocity.x - 6.0).abs() < 1e-6, "{round:?}");
        assert!(round.round < 1.3, "{round:?}");
        assert!((round.lowest - 0.3).abs() < 1e-6 && (round.highest - 1.7).abs() < 1e-6);
    }
}

#[test]
fn what_is_set_down_elsewhere_has_no_speed_and_what_stands_long_comes_no_more() {
    let mut yard = Yard::with_ground();

    let cart = yard.put((at([0.0, 1.0, 0.0]), slab([1.0, 1.0, 1.0]), led()));

    yard.steps(1);
    comes(&mut yard);
    yard.world.get_mut::<Place>(cart).expect("a place").at = [8.0, 1.0, 0.0];
    yard.steps(1);

    let set_down = comes(&mut yard);

    assert_eq!(set_down.len(), 1);
    assert_eq!(set_down[0].velocity, DVec3::ZERO);

    for _ in 0..90 {
        yard.steps(1);
        comes(&mut yard);
    }

    assert_eq!(comes(&mut yard), []);
}

#[test]
fn a_loose_thing_comes_until_it_has_lain_a_while_and_a_light_one_never() {
    let mut yard = Yard::with_ground();

    let ball = |kilograms: f32| {
        (
            Solid {
                shape: "ball".to_owned(),
                ..slab([0.6, 0.6, 0.6])
            },
            Body {
                kilograms: Some(kilograms),
                ..Body::default()
            },
            Moving {
                velocity: Vec3::new(2.0, 0.0, 0.0),
                ..Moving::default()
            },
        )
    };

    let heavy = yard.put((at([0.0, 0.31, 0.0]), ball(40.0)));

    yard.put((at([0.0, 0.31, 3.0]), ball(4.0)));
    yard.steps(10);

    let rounds = comes(&mut yard);

    assert_eq!(rounds.len(), 1);
    assert_eq!(rounds[0].body, heavy);
    assert!(rounds[0].is_loose && (rounds[0].round - 0.3).abs() < 0.01);
    assert!((1.0..2.1).contains(&rounds[0].velocity.x), "{rounds:?}");
}
