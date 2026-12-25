use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::DVec3;
use laurus_scene::Place;
use laurus_script::{Said, script_keeps_the};

use crate::stood::Stood;

const SUMS: &str = r#"
let right = ();
let up = ();
let from = ();
let into = ();
let back = ();
let east = ();
let bearing = ();
let pitch = ();
let turned = ();
let about_up = ();

fn begins() {
    right = right_of(me);
    up = up_of(me);
    from = from_within(me, vec(0, 0, -1));
    into = to_within(me, vec(14, 0, 0));
    back = to_within(me, from_within(me, vec(0.5, -2, 3)));
    east = from_within(me, vec(1, 0, 0));
    bearing = bearing_to(me, vec(12, 0, 5));
    pitch = vec(0, 1, -1).pitch();
    turned = vec(1, 2, 3).turned(vec(0, 0, 0), 90);
    about_up = vec(0, 0, -1).turned(vec(0, 2, 0), 90);
}
"#;

fn vector(stood: &Stood, of: Entity, variable: &str) -> DVec3 {
    let Some(Said::Vector(vector)) = script_keeps_the(&stood.world, of, variable) else {
        panic!("{variable} is a vector");
    };

    vector
}

fn number(stood: &Stood, of: Entity, variable: &str) -> f64 {
    let Some(Said::Number(number)) = script_keeps_the(&stood.world, of, variable) else {
        panic!("{variable} is a number");
    };

    number
}

fn under_a_parent(scale: f32) -> (Stood, Entity) {
    let mut stood = Stood::default();

    stood.write("sums.rhai", SUMS);

    let parent = stood
        .world
        .spawn(Place {
            at: [10.0, 0.0, 0.0],
            bearing: 90.0,
            scale,
            ..Place::default()
        })
        .id();
    let child = stood.put("child", "sums.rhai", &[]);

    stood.world.entity_mut(child).insert((
        ChildOf(parent),
        Place {
            at: [0.0, 0.0, -1.0],
            ..Place::default()
        },
    ));
    stood.frames(1);
    stood.nothing_went_wrong();

    (stood, child)
}

fn is_near(vector: DVec3, to: [f64; 3]) -> bool {
    vector.distance(DVec3::from(to)) < 1e-5
}

#[test]
fn the_ways_and_places_of_an_entity_under_a_turned_and_scaled_parent_are_worked_out() {
    let (stood, child) = under_a_parent(2.0);

    assert!(is_near(vector(&stood, child, "right"), [0.0, 0.0, 1.0]));
    assert!(is_near(vector(&stood, child, "up"), [0.0, 1.0, 0.0]));
    assert!(is_near(vector(&stood, child, "from"), [14.0, 0.0, 0.0]));
    assert!(is_near(vector(&stood, child, "into"), [0.0, 0.0, -1.0]));
    assert!(is_near(vector(&stood, child, "back"), [0.5, -2.0, 3.0]));
    assert!(is_near(vector(&stood, child, "east"), [12.0, 0.0, 2.0]));
}

#[test]
fn the_bearing_to_a_place_is_the_one_the_entity_would_set() {
    let (stood, child) = under_a_parent(2.0);

    assert!((number(&stood, child, "bearing") - 90.0).abs() < 1e-4);
}

#[test]
fn a_vector_rises_and_turns_as_places_do() {
    let (stood, child) = under_a_parent(2.0);

    assert!((number(&stood, child, "pitch") - 45.0).abs() < 1e-9);
    assert!(is_near(vector(&stood, child, "turned"), [1.0, 2.0, 3.0]));
    assert!(is_near(vector(&stood, child, "about_up"), [1.0, 0.0, 0.0]));
}

#[test]
fn an_entity_of_no_size_gives_nothing_that_is_not_finite() {
    let (stood, child) = under_a_parent(0.0);

    for name in ["right", "up", "from", "into", "back", "east"] {
        assert!(vector(&stood, child, name).is_finite(), "{name}");
    }

    assert_eq!(vector(&stood, child, "into"), DVec3::ZERO);
    assert!(number(&stood, child, "bearing").is_finite());
}
