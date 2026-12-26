use std::time::{Duration, Instant};

use laurus_core::{Doing, OfAThread, Running, Span};
use laurus_render::{Measured, Timed};
use laurus_runtime::FrameTold;
use laurus_script::ScriptTally;

use super::{Frames, Lane, MOST_BYTES, MOST_FRAMES, costliest};

const FRAME: Duration = Duration::from_millis(16);

pub const fn milliseconds(many: u64) -> Duration {
    Duration::from_millis(many)
}

pub fn worked(name: &'static str, began: Instant, took: u64, depth: u16) -> Span {
    Span {
        name,
        began,
        took: milliseconds(took),
        depth,
        doing: Doing::Working,
    }
}

pub fn of_the_frame(spans: Vec<Span>) -> OfAThread {
    OfAThread {
        thread: 3,
        named: Some("main".into()),
        took_them: true,
        spans,
        running: Vec::new(),
        missed: 0,
    }
}

pub fn of_a_loader(spans: Vec<Span>) -> OfAThread {
    OfAThread {
        thread: 1,
        named: Some("laurus-soon-0".into()),
        took_them: false,
        spans,
        running: Vec::new(),
        missed: 0,
    }
}

pub fn told(began: Instant, took: Duration, run: u64, threads: Vec<OfAThread>) -> FrameTold {
    FrameTold {
        began,
        took,
        meant_to_take: FRAME,
        threads,
        scripts: ScriptTally::default(),
        sound: None,
        run: Some(run),
        measured: Measured::default(),
    }
}

pub fn measured(run: u64, began: Option<Instant>) -> Measured {
    Measured {
        run,
        began,
        passes: vec![
            Timed {
                pass: "geometry",
                took: milliseconds(2),
            },
            Timed {
                pass: "light",
                took: milliseconds(5),
            },
        ],
    }
}

#[test]
fn what_a_span_took_alone_leaves_out_what_ran_inside_it_and_what_waits_stands_last() {
    let began = Instant::now();
    let at = |after| began + milliseconds(after);
    let mut frames = Frames::default();

    frames.keeps(told(
        began,
        FRAME,
        1,
        vec![of_the_frame(vec![
            worked("read", at(1), 2, 2),
            worked("step", at(1), 5, 1),
            worked("step", at(7), 1, 1),
            worked("advance", at(0), 10, 0),
            Span {
                doing: Doing::Waiting,
                ..worked("wait", at(10), 6, 0)
            },
        ])],
    ));

    let rows = frames.at(0).expect("a frame").rows();
    let costs: Vec<(&str, u128, u32)> = costliest(&rows)
        .iter()
        .map(|cost| {
            (
                cost.name,
                Duration::from_secs_f64(cost.alone)
                    .as_micros()
                    .div_ceil(100)
                    * 100,
                cost.times,
            )
        })
        .collect();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].lane, Lane::Main);
    assert_eq!(rows[0].deep(), 3);
    assert_eq!(costs.len(), 4);
    assert_eq!(costs[3], ("wait", 6000, 1));
    assert!(costs.contains(&("step", 4000, 2)), "{costs:?}");
    assert!(costs.contains(&("advance", 4000, 1)), "{costs:?}");
    assert!(costs.contains(&("read", 2000, 1)), "{costs:?}");
}

#[test]
fn what_the_card_took_is_laid_in_the_frame_that_asked_for_it_on_the_clock_or_from_its_beginning() {
    let began = Instant::now();
    let mut frames = Frames::default();

    for run in 1..=3 {
        frames.keeps(told(
            began + FRAME * (run as u32 - 1),
            FRAME,
            run,
            Vec::new(),
        ));
    }

    assert!(frames.waits_for_the_card());

    frames.hears_of_the_card(&measured(1, Some(began + milliseconds(12))));
    frames.hears_of_the_card(&measured(2, None));
    frames.hears_of_the_card(&measured(9, None));

    let [first, second, third] = [0, 1, 2].map(|at| frames.at(at).expect("a frame").rows());

    assert_eq!(first[0].lane, Lane::Card);
    assert!(first[0].is_on_the_clock);
    assert_eq!(first[0].spans[1].name, "light");
    assert!((first[0].spans[1].from - 0.014).abs() < 1e-9);
    assert!((first[0].spans[1].to - 0.019).abs() < 1e-9);

    assert!(!second[0].is_on_the_clock);
    assert_eq!(second[0].spans[0].from, 0.0);

    assert!(third.is_empty());
    assert_eq!(frames.newest().map(|frame| frame.number), Some(2));

    frames.hears_of_the_card(&measured(3, None));

    assert!(!frames.waits_for_the_card());
    assert_eq!(frames.newest().map(|frame| frame.number), Some(3));
}

#[test]
fn work_that_outlasts_a_frame_is_laid_in_every_frame_it_ran_through() {
    let began = Instant::now();
    let mut frames = Frames::default();

    frames.keeps(told(began, FRAME, 1, Vec::new()));
    frames.keeps(told(began + FRAME, FRAME, 2, Vec::new()));
    frames.keeps(told(
        began + FRAME * 2,
        FRAME,
        3,
        vec![of_a_loader(vec![
            Span {
                doing: Doing::Waiting,
                ..worked("wait for the hands", began, 1, 0)
            },
            worked("bring a model", began + milliseconds(20), 20, 0),
        ])],
    ));

    let [first, second, third] = [0, 1, 2].map(|at| frames.at(at).expect("a frame").rows());

    assert!(first.is_empty());

    assert_eq!(second[0].lane, Lane::Thread(1));
    assert_eq!(second[0].named, "Soon 0");
    assert_eq!(second[0].spans.len(), 1);
    assert!((second[0].spans[0].from - 0.004).abs() < 1e-9);
    assert!((second[0].spans[0].alone - 0.012).abs() < 1e-9);

    assert_eq!(third[0].spans.len(), 2);
    assert!((third[0].spans[1].from + 0.012).abs() < 1e-9);
    assert!((third[0].spans[1].alone - 0.008).abs() < 1e-9);
}

#[test]
fn a_step_still_running_is_laid_to_the_end_of_each_frame_and_whole_once_it_ended() {
    let began = Instant::now();
    let at = |after| began + milliseconds(after);

    let still = |spans| OfAThread {
        running: vec![Running {
            name: "bring a model",
            began: at(10),
            depth: 0,
            doing: Doing::Working,
        }],
        ..of_a_loader(spans)
    };
    let mut frames = Frames::default();

    frames.keeps(told(began, FRAME, 1, vec![still(Vec::new())]));
    frames.keeps(told(
        began + FRAME,
        FRAME,
        2,
        vec![still(vec![worked("read", at(20), 4, 1)])],
    ));

    let laid = |frames: &Frames, at: usize| {
        let rows = frames.at(at).expect("a frame").rows();

        rows[0]
            .spans
            .iter()
            .map(|span| {
                let [from, to, alone] =
                    [span.from, span.to, span.alone].map(|seconds| (seconds * 1e3).round() as i64);

                (span.name, [from, to, alone], span.is_running)
            })
            .collect::<Vec<_>>()
    };

    assert_eq!(laid(&frames, 0), [("bring a model", [10, 16, 6], true)]);
    assert_eq!(
        laid(&frames, 1),
        [
            ("bring a model", [-6, 16, 12], true),
            ("read", [4, 8, 4], false),
        ]
    );

    frames.keeps(told(
        began + FRAME * 2,
        FRAME,
        3,
        vec![of_a_loader(vec![worked("bring a model", at(10), 30, 0)])],
    ));

    assert_eq!(laid(&frames, 0), [("bring a model", [10, 40, 6], false)]);
    assert_eq!(
        laid(&frames, 1),
        [
            ("bring a model", [-6, 24, 12], false),
            ("read", [4, 8, 4], false),
        ]
    );
    assert_eq!(laid(&frames, 2), [("bring a model", [-22, 8, 8], false)]);
}

#[test]
fn a_thread_that_only_waited_has_no_lane_and_the_frames_own_has_one_even_so() {
    let began = Instant::now();
    let waits = Span {
        doing: Doing::Waiting,
        ..worked("wait", began, 10, 0)
    };
    let mut frames = Frames::default();

    frames.keeps(told(
        began,
        FRAME,
        1,
        vec![of_a_loader(vec![waits]), of_the_frame(vec![waits])],
    ));

    let rows = frames.at(0).expect("a frame").rows();

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].lane, Lane::Main);
}

#[test]
fn a_lane_is_named_by_what_its_thread_is_for() {
    let named = |named: &str, took_them| {
        super::name_of(&OfAThread {
            named: Some(named.into()),
            took_them,
            ..of_a_loader(Vec::new())
        })
    };

    assert_eq!(named("main", true), "Main thread");
    assert_eq!(named("TaskPool (3)", false), "Systems 3");
    assert_eq!(named("laurus-in-its-time-0", false), "In its time 0");
}

#[test]
fn no_more_frames_are_kept_than_there_is_room_for_and_the_oldest_go_first() {
    let began = Instant::now();
    let mut frames = Frames::default();

    for run in 0..MOST_FRAMES as u64 + 50 {
        frames.keeps(told(began + FRAME * run as u32, FRAME, run, Vec::new()));
    }

    assert_eq!(frames.len(), MOST_FRAMES);
    assert_eq!(frames.at(0).map(|frame| frame.number), Some(51));
    assert_eq!(frames.place_of(50), None);
    assert_eq!(frames.place_of(51), Some(0));
}

#[test]
fn no_more_bytes_are_kept_than_there_is_room_for_and_they_are_counted_as_they_come_and_go() {
    let began = Instant::now();
    let mut frames = Frames::default();

    for run in 0..200_u64 {
        let at = began + FRAME * run as u32;

        frames.keeps(told(
            at,
            FRAME,
            run,
            vec![
                of_the_frame(vec![worked("step", at, 1, 0); 8000]),
                of_a_loader(vec![worked("bring a model", began, 16 * run, 0)]),
            ],
        ));
        frames.hears_of_the_card(&measured(run, None));
    }

    let weighed: usize = frames.iter().map(super::Frame::weight).sum();

    assert!(frames.len() < 100, "{}", frames.len());
    assert!(frames.bytes() <= MOST_BYTES);
    assert_eq!(frames.bytes(), weighed);
}

#[test]
fn a_frame_is_late_once_it_took_a_quarter_longer_than_it_was_meant_to() {
    let began = Instant::now();
    let mut frames = Frames::default();

    for (run, took) in [(1, 16), (2, 19), (3, 21)] {
        frames.keeps(told(began, milliseconds(took), run, Vec::new()));
    }

    let late: Vec<bool> = frames.iter().map(super::Frame::is_late).collect();

    assert_eq!(late, [false, false, true]);
}
