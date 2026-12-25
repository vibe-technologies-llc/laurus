use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Embodied, Hinge, Measure, Moving, Physics, Rail, Weld, measure_of};
use laurus_scene::Place;

use crate::yard::{A_SECOND, Yard, at, slab};

const A_HAIR: f64 = 0.01;

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        ..Body::default()
    }
}

fn weightless() -> Body {
    Body {
        gravity: 0.0,
        ..weighing(10.0)
    }
}

fn leaning(at: [f64; 3], roll: f32) -> Place {
    Place {
        at,
        roll,
        ..Place::default()
    }
}

fn drawer(yard: &mut Yard, rail: Rail, roll: f32, body: Body) -> (Entity, Entity) {
    let joint = yard.put((leaning([0.0, 5.0, 0.0], roll), rail));
    let drawer = yard.put_in(joint, (at([0.0; 3]), slab([0.3; 3]), body));

    (joint, drawer)
}

fn measured(yard: &Yard, joint: Entity) -> Measure {
    measure_of(&yard.world, joint).expect("it is measured")
}

fn resting_at(place: f32) -> Rail {
    Rail {
        rests_at: Some(place),
        pull: 2000.0,
        ..Rail::default()
    }
}

#[test]
fn a_drawer_goes_to_the_place_its_rail_rests_at_and_stays() {
    let mut yard = Yard::empty();

    let (rail, drawer) = drawer(&mut yard, resting_at(0.5), 90.0, weightless());

    yard.steps(A_SECOND * 3);

    let there = measured(&yard, rail);

    assert!((there.at - 0.5).abs() < A_HAIR, "{there:?}");
    assert!(there.speed.abs() < A_HAIR, "{there:?}");
    assert!((yard.at(drawer) - DVec3::new(0.0, 0.5, 0.0)).length() < A_HAIR);

    yard.steps(A_SECOND);

    assert!((measured(&yard, rail).at - there.at).abs() < 1e-3);
}

#[test]
fn a_rail_that_rests_somewhere_holds_there_against_a_load_it_gives_to_by_that_load_over_its_pull() {
    const KILOGRAMS: f32 = 20.0;
    const PULL: f32 = 2000.0;

    let mut yard = Yard::empty();

    let (rail, _) = drawer(&mut yard, resting_at(0.5), 0.0, weighing(KILOGRAMS));

    yard.steps(A_SECOND * 4);

    let there = measured(&yard, rail);
    let sags = f64::from(KILOGRAMS) * 9.81 / f64::from(PULL);

    assert!((there.at - (0.5 - sags)).abs() < A_HAIR, "{there:?}");
    assert!(there.speed.abs() < A_HAIR, "{there:?}");
}

#[test]
fn a_rest_past_an_end_presses_on_the_stop_and_a_motor_has_the_last_word() {
    let mut yard = Yard::empty();

    let (stopped, _) = drawer(
        &mut yard,
        Rail {
            most: Some(0.3),
            ..resting_at(2.0)
        },
        90.0,
        weightless(),
    );
    let driven = yard.put((
        leaning([0.0, 10.0, 0.0], 90.0),
        Rail {
            goes: -1.0,
            strength: 1000.0,
            least: Some(-0.2),
            ..resting_at(1.0)
        },
    ));

    yard.put_in(driven, (at([0.0; 3]), slab([0.3; 3]), weightless()));

    yard.steps(A_SECOND * 3);

    assert!((measured(&yard, stopped).at - 0.3).abs() < A_HAIR);
    assert!((measured(&yard, driven).at + 0.2).abs() < A_HAIR);
}

#[test]
fn a_rail_with_no_rest_leaves_what_is_on_it_where_it_is() {
    let mut yard = Yard::empty();

    let (rail, _) = drawer(&mut yard, Rail::default(), 90.0, weightless());

    yard.steps(A_SECOND);

    assert!(measured(&yard, rail).at.abs() < A_HAIR);
}

fn lever(yard: &mut Yard, hinge: Hinge, bearing: f32) -> (Entity, Entity) {
    let joint = yard.put((at([0.0; 3]), hinge));
    let stood = Place {
        at: [
            0.5 * f64::from(bearing.to_radians().cos()),
            0.0,
            0.5 * f64::from(bearing.to_radians().sin()),
        ],
        bearing,
        ..Place::default()
    };

    let lever = yard.put_in(joint, (stood, slab([1.0, 0.1, 0.1]), weightless()));

    (joint, lever)
}

#[test]
fn a_hinge_says_how_far_it_is_turned_before_the_first_step_and_while_it_turns() {
    let mut yard = Yard::empty();

    let (hinge, _) = lever(
        &mut yard,
        Hinge {
            turns: 30.0,
            strength: 500.0,
            ..Hinge::default()
        },
        20.0,
    );

    let before = measured(&yard, hinge);

    assert!((before.at - 20.0).abs() < 0.1, "{before:?}");
    assert_eq!(before.speed, 0.0);

    yard.steps(A_SECOND);

    let after = measured(&yard, hinge);

    assert!((after.at - 50.0).abs() < 2.0, "{after:?}");
    assert!((after.speed - 30.0).abs() < 1.0, "{after:?}");
}

#[test]
fn a_rail_says_how_fast_it_goes() {
    let mut yard = Yard::empty();

    let (rail, _) = drawer(
        &mut yard,
        Rail {
            goes: 0.5,
            strength: 1000.0,
            ..Rail::default()
        },
        90.0,
        weightless(),
    );

    yard.steps(A_SECOND);

    let there = measured(&yard, rail);

    assert!((there.at - 0.5).abs() < 0.02, "{there:?}");
    assert!((there.speed - 0.5).abs() < A_HAIR, "{there:?}");
}

#[test]
fn a_joint_that_is_broken_or_has_no_measure_says_nothing() {
    let mut yard = Yard::empty();

    let (broken, _) = lever(
        &mut yard,
        Hinge {
            is_broken: true,
            ..Hinge::default()
        },
        0.0,
    );
    let welded = yard.put((at([0.0, 3.0, 0.0]), Weld::default()));

    yard.put_in(welded, (at([0.0; 3]), slab([0.1; 3]), weightless()));

    let no_joint = yard.put(at([0.0; 3]));
    let holds_nothing = yard.put((at([0.0; 3]), Hinge::default()));

    yard.steps(1);

    for joint in [broken, welded, no_joint, holds_nothing] {
        assert_eq!(measure_of(&yard.world, joint), None);
    }
}

#[test]
fn a_hinge_whose_leaf_sleeps_is_measured_as_it_lies() {
    let mut yard = Yard::empty();

    let (hinge, door) = lever(&mut yard, Hinge::default(), 30.0);

    yard.steps(A_SECOND * 5);

    let embodied = yard.world.get::<Embodied>(door).expect("a body");

    assert!(yard.world.resource::<Physics>().is_asleep(embodied));

    let there = measured(&yard, hinge);

    assert!((there.at - 30.0).abs() < 0.1, "{there:?}");
    assert_eq!(there.speed, 0.0);
}

#[test]
fn a_hinge_with_nothing_below_is_measured_from_how_it_was_made() {
    let mut yard = Yard::empty();

    let plank = yard.put((at([0.0, 3.0, 0.0]), slab([1.0, 0.1, 1.0]), weightless()));
    let hinge = yard.put_in(plank, (at([0.0; 3]), Hinge::default()));

    yard.steps(1);

    assert!(measured(&yard, hinge).at.abs() < 0.1);

    yard.world.get_mut::<Moving>(plank).expect("moving").spin = Vec3::new(0.0, -1.0, 0.0);
    yard.steps(A_SECOND / 2);

    let turned = measured(&yard, hinge);

    assert!(turned.at.abs() > 20.0, "{turned:?}");
    assert!(turned.speed.abs() > 40.0, "{turned:?}");
    assert_eq!(turned.at.signum(), turned.speed.signum());
}
