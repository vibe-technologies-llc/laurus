use egui::{Rect, pos2, vec2};
use laurus_core::Doing;

use super::{LEAST_SECONDS_ACROSS, Timeline, tick};
use crate::{along::Scale, profiling::Laid};

const WHOLE: [f64; 2] = [0.0, 0.02];

fn near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-9
}

#[test]
fn what_is_under_the_pointer_stays_there_as_it_is_zoomed() {
    let lane = Rect::from_min_size(pos2(10.0, 0.0), vec2(400.0, 20.0));
    let before = Scale::of(WHOLE, lane);
    let about = before.seconds(110.0);
    let mut timeline = Timeline::default();

    timeline.zoomed(WHOLE, WHOLE, (about, 4.0));

    let across = timeline.across.expect("it is zoomed");
    let after = Scale::of(across, lane);

    assert!(near(across[1] - across[0], 0.005));
    assert!((after.at(about) - 110.0).abs() < 1e-3);
}

#[test]
fn it_is_neither_zoomed_past_what_can_be_told_nor_moved_out_of_sight() {
    let mut timeline = Timeline::default();

    timeline.zoomed(WHOLE, WHOLE, (0.01, 1e12));

    assert_eq!(timeline.across, None);

    timeline.zoomed(WHOLE, WHOLE, (0.01, 1e-12));

    let widest = timeline.across.expect("it is zoomed");

    timeline.moved(WHOLE, WHOLE, 1e3);

    let furthest = timeline.across.expect("it is moved");

    assert!(widest[1] - widest[0] <= 0.02 * 8.0 + 1e-9);
    assert!(widest[0] < WHOLE[1] && widest[1] > WHOLE[0]);
    assert!(furthest[0] < WHOLE[1] && furthest[1] > WHOLE[0]);
}

#[test]
fn a_span_fills_the_view_once_it_is_asked_for() {
    let span = Laid {
        name: "step",
        from: 0.004,
        to: 0.006,
        alone: 0.002,
        depth: 0,
        doing: Doing::Working,
        is_running: false,
    };
    let mut timeline = Timeline::default();

    timeline.spans(&span, WHOLE);

    let across = timeline.across.expect("it is zoomed");

    assert!(across[0] < span.from && across[1] > span.to);
    assert!(across[1] - across[0] < span.took() * 1.2);
}

#[test]
fn ticks_stand_apart_by_one_two_or_five_and_say_as_much_as_tells_them_apart() {
    let lane = Rect::from_min_size(pos2(0.0, 0.0), vec2(720.0, 20.0));
    let between = |across| Scale::of([0.0, across], lane).seconds_between_ticks();

    assert!(near(between(0.016), 2e-3));
    assert!(near(between(0.045), 5e-3));
    assert!(near(between(1e-3), 1e-4));
    assert!(between(LEAST_SECONDS_ACROSS) > 0.0);

    assert_eq!(tick(0.004, 2e-3), "4 ms");
    assert_eq!(tick(0.0004, 1e-4), "0.4 ms");
    assert_eq!(tick(0.000_004, 1e-6), "4.0 µs");
}
