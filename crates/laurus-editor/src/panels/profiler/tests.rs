use std::time::{Duration, Instant};

use super::{FRAMES_THE_CARD_IS_WAITED_FOR, Profiler};
use crate::profiling::tests::{measured, of_the_frame, told, worked};

const FRAME: Duration = Duration::from_millis(16);

fn heard(many: u64) -> (Profiler, Instant) {
    let began = Instant::now();
    let mut profiler = Profiler {
        is_shown: true,
        ..Profiler::default()
    };

    for run in 1..=many {
        hears(&mut profiler, began, run);
    }

    (profiler, began)
}

fn hears(profiler: &mut Profiler, began: Instant, run: u64) {
    let at = began + FRAME * run as u32;
    let mut frame = told(
        at,
        FRAME,
        run,
        vec![of_the_frame(vec![worked("advance the world", at, 4, 0)])],
    );

    if run > 2 {
        frame.measured = measured(run - 2, None);
    }

    profiler.hears(Some(frame));
}

#[test]
fn the_last_frames_are_told_what_the_card_took_once_it_is_stopped_and_no_more_are_kept() {
    let (mut profiler, began) = heard(10);

    profiler.stops();

    assert!(profiler.asks_for_spans());

    for run in 11..=12 {
        hears(&mut profiler, began, run);
    }

    assert_eq!(profiler.frames.len(), 10);
    assert!(profiler.frames.iter().all(|frame| frame.card.is_some()));
    assert!(!profiler.asks_for_spans());

    profiler.goes_on();
    hears(&mut profiler, began, 13);

    assert_eq!(profiler.frames.len(), 11);
}

#[test]
fn a_card_that_never_answers_is_not_waited_for_without_end() {
    let (mut profiler, began) = heard(10);

    profiler.stops();

    for _ in 0..FRAMES_THE_CARD_IS_WAITED_FOR {
        assert!(profiler.asks_for_spans());

        profiler.hears(Some(told(began, FRAME, 99, Vec::new())));
    }

    assert!(!profiler.asks_for_spans());
}

#[test]
fn nothing_is_asked_for_while_the_pane_is_not_seen() {
    let (mut profiler, _) = heard(3);

    profiler.is_shown = false;

    assert!(!profiler.asks_for_spans());
    assert_eq!(profiler.frames.len(), 3);
}

#[test]
fn a_frame_followed_is_shown_long_enough_to_be_read() {
    let (mut profiler, began) = heard(10);

    profiler.follows();

    assert_eq!(profiler.shown(), Some(8));

    for run in 11..=20 {
        hears(&mut profiler, began, run);
        profiler.follows();
    }

    assert_eq!(profiler.shown(), Some(8));

    for run in 21..=30 {
        hears(&mut profiler, began, run);
        profiler.follows();
    }

    assert_eq!(profiler.shown(), Some(24));
}

#[test]
fn stepping_goes_from_the_frame_shown_and_stays_among_those_kept() {
    let (mut profiler, _) = heard(5);

    profiler.follows();
    profiler.steps(-1);

    assert_eq!(profiler.shown(), Some(2));
    assert!(profiler.is_stopped);

    profiler.steps(-9);

    assert_eq!(profiler.shown(), Some(1));

    profiler.steps(99);

    assert_eq!(profiler.shown(), Some(5));
}

#[test]
fn choosing_a_late_frame_goes_to_it_while_it_is_held() {
    let (mut profiler, began) = heard(10);
    let held = profiler.frames.at(3).expect("a frame").began;

    profiler.goes_to(began);

    assert_eq!(profiler.shown(), None);
    assert!(!profiler.is_stopped);

    profiler.goes_to(held);

    assert_eq!(profiler.shown(), Some(4));
    assert!(profiler.is_stopped);
}
