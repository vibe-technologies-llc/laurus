use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use egui::{Pos2, Rect, accesskit::Action, pos2, vec2};
use laurus_core::{Doing, OfAThread, Span};
use laurus_platform::{Button, Event, Key, Press, Scroll, Size};
use laurus_render::{Measured, Timed};
use laurus_runtime::{FrameTold, HeldBesides};
use laurus_scene::Id;
use laurus_script::{Hook, OfAHook, ScriptTally};

use super::{Driven, SIZE, aloud::one_that_starts, button, looks::WINDOWS, moved};
use crate::{
    dock::Pane,
    look,
    panels::profiler::{FRAMES_KEPT, PITCH, RECORDS, STOPS_RECORDING},
};

const MEANT: Duration = Duration::from_millis(16);
const LATE: u64 = 20;
const TOOK_WHEN_LATE: Duration = Duration::from_millis(40);
const MANY: u64 = 30;
const NARROW: Size = Size {
    width: 720,
    height: 720,
};

fn a_frame(began: Instant, number: u64) -> FrameTold {
    let took = if number == LATE {
        TOOK_WHEN_LATE
    } else {
        MEANT
    };
    let after = |milliseconds| began + Duration::from_millis(milliseconds);
    let span = |name, from, took: Duration, depth| Span {
        name,
        began: after(from),
        took,
        depth,
        doing: Doing::Working,
    };
    let steps = took - Duration::from_millis(10);

    FrameTold {
        began,
        took,
        meant_to_take: MEANT,
        threads: vec![
            OfAThread {
                thread: 0,
                named: Some("main".into()),
                took_them: true,
                spans: vec![
                    span("take a fixed step", 1, steps, 1),
                    span("advance the world", 0, steps + Duration::from_millis(2), 0),
                    Span {
                        doing: Doing::Waiting,
                        ..span("wait until a frame is due", 14, Duration::from_millis(2), 0)
                    },
                ],
                running: Vec::new(),
                missed: 0,
            },
            OfAThread {
                thread: 4,
                named: Some("laurus-soon-1".into()),
                took_them: false,
                spans: vec![span("bring a model", 2, Duration::from_millis(3), 0)],
                running: Vec::new(),
                missed: 7,
            },
        ],
        scripts: ScriptTally {
            hooks: vec![OfAHook {
                file: Arc::from("cart.rhai"),
                hook: Hook::EachFrame,
                calls: 2,
                nanoseconds: 2_500_000,
                longest_nanoseconds: 1_500_000,
                operations: Some(110_000),
                most_operations: Some(110_000),
                worst_entity: Id::new("cart"),
            }],
            others: None,
        },
        sound: Some(0.12),
        run: Some(number),
        measured: number
            .checked_sub(2)
            .map_or_else(Measured::default, |run| Measured {
                run,
                began: None,
                passes: vec![Timed {
                    pass: "trace_light",
                    took: Duration::from_micros(5000 + run),
                }],
            }),
    }
}

impl Driven {
    fn profiling(named: &str) -> Option<Self> {
        let mut driven = Self::new(named)?;

        driven.editor.brings_up(Some(Pane::Profiler));
        driven.frame(&[]);
        driven.frame(&[]);

        Some(driven)
    }

    fn hears_frames(&mut self, many: u64) {
        let mut began = Instant::now();

        for number in 1..=many {
            let frame = a_frame(began, number);

            began = frame.began + frame.took;
            self.told = Some(frame);
            self.frame(&[]);
        }
    }

    fn strip(&self) -> Rect {
        self.editor
            .face
            .said
            .iter()
            .rfind(|(said, _)| said == FRAMES_KEPT)
            .map(|(_, within)| *within)
            .expect("the frames kept are shown")
    }

    fn bar_of(&self, number: u64) -> Pos2 {
        let strip = self.strip();

        pos2(
            strip.left() + (number as f32 - 0.5) * PITCH,
            strip.center().y,
        )
    }

    fn mentions(&self, part: &str) -> bool {
        self.said().iter().any(|said| said.contains(part))
    }

    fn turns_the_wheel_over(&mut self, at: Pos2, clicks: f64) {
        self.frame(&[moved(at)]);
        self.frame(&[Event::Scrolled(Scroll {
            notches_down: -clicks,
            ..Scroll::default()
        })]);

        for _ in 0..30 {
            self.frame(&[]);
        }
    }
}

#[test]
fn spans_are_asked_for_only_while_the_pane_is_seen_and_goes_on_recording() {
    let Some(mut driven) = Driven::new("profiler-asked") else {
        return;
    };

    assert!(!driven.frame(&[]).asks_for_spans);

    driven.editor.brings_up(Some(Pane::Profiler));
    driven.frame(&[]);

    assert!(driven.frame(&[]).asks_for_spans);

    driven.hears_frames(5);
    driven.editor.brings_up(Some(Pane::Files));
    driven.frame(&[]);

    assert!(!driven.frame(&[]).asks_for_spans);

    driven.editor.brings_up(Some(Pane::Profiler));
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.mentions("Frame 1"), "{:?}", driven.said());
}

#[test]
fn a_late_frame_is_chosen_by_a_click_and_the_ones_beside_it_by_the_arrows() {
    let Some(mut driven) = Driven::profiling("profiler-chosen") else {
        return;
    };

    driven.hears_frames(MANY);

    assert!(driven.finds(STOPS_RECORDING).is_some());

    driven.click(driven.bar_of(LATE));
    driven.frame(&[]);

    assert!(driven.finds("Frame 20").is_some(), "{:?}", driven.said());
    assert!(driven.finds("40.00 ms").is_some());
    assert!(driven.finds("24.00 ms late").is_some());
    assert!(driven.finds(RECORDS).is_some());

    driven.press(Key::ArrowLeft);
    driven.frame(&[]);

    assert!(driven.finds("Frame 19").is_some(), "{:?}", driven.said());
    assert!(!driven.mentions("late"));

    driven.press(Key::ArrowRight);
    driven.press(Key::ArrowRight);
    driven.frame(&[]);

    assert!(driven.finds("Frame 21").is_some(), "{:?}", driven.said());
}

#[test]
fn a_recording_stopped_keeps_what_it_has_until_it_goes_on() {
    let Some(mut driven) = Driven::profiling("profiler-stopped") else {
        return;
    };

    driven.hears_frames(10);
    driven.click_on(STOPS_RECORDING);

    for number in 11..=14 {
        driven.told = Some(a_frame(Instant::now(), number));
        driven.frame(&[]);
    }

    let kept = driven.strip().width();

    assert!(!driven.frame(&[]).asks_for_spans);
    assert!(driven.finds("Frame 10").is_some(), "{:?}", driven.said());

    driven.click_on(RECORDS);

    assert!(driven.frame(&[]).asks_for_spans);
    assert_eq!(driven.strip().width(), kept);
}

#[test]
fn a_frame_is_laid_out_thread_by_thread_and_the_card_says_when_it_told_no_time() {
    let Some(mut driven) = Driven::profiling("profiler-lanes") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click(driven.bar_of(LATE));
    driven.frame_at(&[], WINDOWS[4].0, 1.0);

    let main = driven.finds("Main thread").expect("a lane");
    let card = driven
        .finds("Graphics card, laid from where the frame began, since the card tells no time")
        .expect("a lane");
    let loader = driven
        .finds("Soon 1, 7 more than could be kept")
        .unwrap_or_else(|| panic!("a lane among {:?}", driven.said()));

    assert!(main.y < card.y && card.y < loader.y);

    for said in ["Advance the world", "Take a fixed step", "Trace light"] {
        assert!(driven.finds(said).is_some(), "{said}: {:?}", driven.said());
    }
}

#[test]
fn the_lanes_are_zoomed_about_the_pointer_dragged_and_shown_whole_again() {
    let Some(mut driven) = Driven::profiling("profiler-zoom") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click(driven.bar_of(LATE));
    driven.frame(&[]);

    let step = |driven: &Driven| driven.finds("Take a fixed step").expect("a span");
    let before = step(&driven);

    driven.turns_the_wheel_over(before, 1.0);

    let across = |driven: &Driven| driven.editor.panels.profiler.across();
    let zoomed = across(&driven).expect("it is zoomed");
    let after = step(&driven);

    assert!(zoomed[1] - zoomed[0] < 0.04);

    driven.drag(after, after + vec2(-60.0, 0.0));

    let dragged = across(&driven).expect("it is zoomed still");

    assert!(dragged[0] > zoomed[0], "{dragged:?} {zoomed:?}");
    assert!((dragged[1] - dragged[0] - (zoomed[1] - zoomed[0])).abs() < 1e-9);

    let below = pos2(before.x, SIZE.height as f32 - look::STATUS - 6.0);

    driven.double_click(below);

    assert_eq!(across(&driven), None);
}

#[test]
fn a_span_pointed_at_says_its_name_how_long_it_took_and_what_of_it_was_its_own() {
    let Some(mut driven) = Driven::profiling("profiler-hint") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click(driven.bar_of(LATE));
    driven.frame(&[]);

    let world = driven.finds("Advance the world").expect("a span");

    driven.frame(&[moved(world)]);

    for _ in 0..60 {
        driven.frame(&[]);
    }

    assert!(
        driven.mentions("32.00 ms, 2.00 ms of it its own"),
        "{:?}",
        driven.said()
    );
}

#[test]
fn the_costliest_of_a_frame_are_listed_by_what_they_took_alone() {
    let Some(mut driven) = Driven::profiling("profiler-costliest") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click(driven.bar_of(LATE));
    driven.click_on("Costliest");

    let of = |said: &str| {
        driven
            .finds(said)
            .unwrap_or_else(|| panic!("{said} is not among {:?}", driven.said()))
            .y
    };

    assert!(of("Take a fixed step") < of("Trace light"));
    assert!(of("Trace light") < of("Bring a model"));
    assert!(driven.finds("30.00 ms").is_some());
}

#[test]
fn memory_is_counted_by_what_it_is_for_and_comes_to_what_the_system_says() {
    let Some(mut driven) = Driven::profiling("profiler-memory") else {
        return;
    };

    driven.hears_frames(3);
    driven.click_on("Memory");
    driven
        .editor
        .panels
        .profiler
        .counts(&driven.gpu, Some(&driven.stage), Duration::from_secs(1));

    let held = driven.editor.panels.profiler.held().expect("it is counted");
    let on_the_card: u64 = driven
        .gpu
        .memory_held()
        .iter()
        .map(|(_, bytes)| bytes)
        .sum();
    let besides: u64 = driven.stage.holds().iter().map(|(_, bytes)| bytes).sum();

    assert_eq!(on_the_card, driven.gpu.memory().used);
    assert_eq!(held.on_the_card(), driven.gpu.memory().reserved);
    assert_eq!(Some(held.on_the_processor()), held.resident());
    assert!(held.on_the_processor() > besides);
    assert_eq!(HeldBesides::ALL.len(), driven.stage.holds().len());

    for said in ["Graphics card", "Textures", "Free in what was reserved"] {
        assert!(driven.finds(said).is_some(), "{said}: {:?}", driven.said());
    }
}

#[test]
fn nothing_the_profiler_says_is_cut_short_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::profiling("profiler-cut-short") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click(driven.bar_of(LATE));

    for by in ["Timeline", "Costliest", "Scripts", "Memory"] {
        driven.click_on(by);

        for (size, scale) in WINDOWS.into_iter().chain([(NARROW, 1.0)]) {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} of {by} at {size:?} times {scale}"
            );
        }

        driven.frame(&[]);
    }
}

#[test]
fn a_drag_over_the_strip_goes_through_the_frames() {
    let Some(mut driven) = Driven::profiling("profiler-drag") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.frame(&[moved(driven.bar_of(5))]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[]);

    assert!(driven.finds("Frame 5").is_some(), "{:?}", driven.said());

    driven.frame(&[moved(driven.bar_of(12))]);
    driven.frame(&[]);
    driven.frame(&[button(Button::Left, Press::Released)]);
    driven.frame(&[]);

    assert!(driven.finds("Frame 12").is_some(), "{:?}", driven.said());
}

#[test]
fn steps_of_a_frame_are_said_and_gone_through_by_keys_and_one_is_looked_at_closer() {
    let Some(mut driven) = Driven::profiling("profiler-by-keys") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click_on(STOPS_RECORDING);
    driven.asks_of("Steps of the frame", Action::Focus);
    driven.press(Key::ArrowRight);

    assert!(
        driven.stands_on().starts_with("Advance the world, 8.00 ms"),
        "{}",
        driven.stands_on()
    );

    driven.press(Key::ArrowDown);

    assert!(
        driven.stands_on().starts_with("Take a fixed step, 6.00 ms"),
        "{}",
        driven.stands_on()
    );

    driven.press(Key::Enter);

    let [from, to] = driven
        .editor
        .panels
        .profiler
        .across()
        .expect("a part of it");

    assert!(
        (from - 0.0007).abs() < 1e-9 && (to - 0.0073).abs() < 1e-9,
        "{from} {to}"
    );

    driven.press(Key::ArrowUp);
    driven.press(Key::ArrowRight);

    assert!(driven.stands_on().starts_with("Wait until a frame is due"));

    driven.press(Key::ArrowDown);

    assert!(
        driven.stands_on().starts_with("Trace light"),
        "{}",
        driven.stands_on()
    );

    driven.press(Key::Backspace);

    assert_eq!(driven.editor.panels.profiler.across(), None);

    driven.asks_of(FRAMES_KEPT, Action::Focus);
    driven.press(Key::ArrowLeft);

    assert!(
        driven.stands_on().starts_with("Frames kept: Frame 2"),
        "{}",
        driven.stands_on()
    );

    driven.stops_only_at_what_has_a_name("the profiler");
}

#[test]
fn costliest_steps_and_what_memory_is_held_for_are_said_a_line_each() {
    let Some(mut driven) = Driven::profiling("profiler-lines") else {
        return;
    };

    driven.hears_frames(MANY);
    driven.click_on("Costliest");

    let told = driven.reads();

    one_that_starts(&told, "Take a fixed step, Main thread, ");

    driven.click_on("Memory");

    let told = driven.reads();

    one_that_starts(&told, "Graphics card, ");
    one_that_starts(&told, "Everything else, ");
}
