use laurus_scene::{Bend, Keyed, Keys};

use super::{Handle, added, bent, moved, smoothed, stretched};

fn keys(text: &str) -> Keys {
    Keys::read(text).expect("keys")
}

fn number(keys: &Keys, at: f64) -> f64 {
    match keys.at(at) {
        Some(Keyed::Number(number)) => number,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_key_is_moved_in_time_and_on_one_axis_alone_and_never_onto_another() {
    let was = keys("0 0 0 0\n1 1 2 3 bend 0.4 0 0.2 1\n2 4 4 4\n");

    let (up, at) = moved(&was, 1, 1.5, Some((1, 9.0))).expect("it moves");
    let (onto, stayed) = moved(&was, 1, 2.0, Some((0, -1.0))).expect("it moves");

    assert_eq!(at, 1.5);
    assert_eq!(
        up.written(),
        "0 0 0 0\n1.5 1 9 3 bend 0.4 0 0.2 1\n2 4 4 4\n"
    );
    assert_eq!(stayed, 1.0);
    assert_eq!(
        onto.written(),
        "0 0 0 0\n1 -1 2 3 bend 0.4 0 0.2 1\n2 4 4 4\n"
    );
}

#[test]
fn a_handle_dragged_makes_a_bend_of_the_stretch_and_a_level_one_moves_in_time_alone() {
    let was = keys("0 0 in\n2 10\n4 10\n");
    let rising = stretched(&was, 0, 0, false).expect("a stretch");
    let level = stretched(&was, 1, 0, false).expect("a stretch");

    let bend = rising.bent_to(Handle::First, [1.0, 5.0]);
    let flat = level.bent_to(Handle::Second, [2.5, 99.0]);

    assert_eq!(rising.spot(Handle::Second), [2.0 * 0.667, 0.0]);
    assert_eq!(bend.handles(), [0.5, 0.5, 0.667, 0.0]);
    assert_eq!(flat.handles(), [0.333, 0.333, 0.25, 0.667]);
    assert_eq!(
        bent(&was, 0, bend).expect("bent").written(),
        "0 0 bend 0.5 0.5 0.667 0\n2 10\n4 10\n"
    );
    assert_eq!(stretched(&keys("0 0 hold\n1 1"), 0, 0, false), None);
}

#[test]
fn a_key_added_on_a_bent_stretch_keeps_the_curve() {
    let was = keys("0 0 bend 0.25 0.1 0.25 1\n4 100\n");

    let (more, at) = added(&was, 1.5, [number(&was, 1.5); 3]).expect("added");

    assert_eq!(at, 1.5);
    assert_eq!(more.count(), 3);

    for step in 0..=400 {
        let at = f64::from(step) / 100.0;

        assert!((number(&more, at) - number(&was, at)).abs() < 0.2, "{at}");
    }

    assert_eq!(added(&was, 4.0, [0.0; 3]), None);
}

#[test]
fn smoothing_sends_a_value_through_a_key_at_one_speed() {
    let was = keys("0 0\n1 10\n3 14 bend 0.4 0 0.2 1\n4 0\n");

    let smooth = smoothed(&was, 1, false).expect("smoothed");

    let step = 1e-4;
    let into = (number(&smooth, 1.0) - number(&smooth, 1.0 - step)) / step;
    let out = (number(&smooth, 1.0 + step) - number(&smooth, 1.0)) / step;

    assert!((into - 14.0 / 3.0).abs() < 0.05, "{into}");
    assert!((out - 14.0 / 3.0).abs() < 0.05, "{out}");
    assert_eq!(smooth.get(2), was.get(2));
    assert_eq!(number(&smooth, 1.0), 10.0);
}

#[test]
fn a_key_of_three_is_smoothed_on_the_axis_that_changes_most() {
    let was = keys("0 0 0 0\n1 1 10 0\n2 1.5 30 0\n");

    let smooth = smoothed(&was, 1, false).expect("smoothed");

    let bend = |key: usize| smooth.get(key).map(|key| key.goes.bent().handles());
    let speed = 15.0;

    assert_eq!(
        bend(1),
        Some(Bend::held([0.333, speed * 0.333 / 20.0, 0.667, 0.667]).handles())
    );
    assert!(smoothed(&keys("0 true\n1 false"), 1, false).is_none());
    assert!(smoothed(&keys("0 1"), 0, false).is_none());
}
