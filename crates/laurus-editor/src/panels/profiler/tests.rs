use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};
use laurus_scene::Id;
use laurus_script::{Hook, MOST_OPERATIONS, OfAHook, OtherScripts, ScriptTally};

use super::{By, FRAMES_THE_CARD_IS_WAITED_FOR, Profiler, scripts};
use crate::{
    look::Named,
    profiling::tests::{measured, of_the_frame, told, worked},
};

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

fn sample_scripts() -> ScriptTally {
    ScriptTally {
        hooks: vec![
            OfAHook {
                file: Arc::from("light.rhai"),
                hook: Hook::Told,
                calls: 1,
                nanoseconds: 400_000,
                longest_nanoseconds: 400_000,
                operations: Some(1_200),
                most_operations: Some(1_200),
                worst_entity: Id::new("door"),
            },
            OfAHook {
                file: Arc::from("heavy.rhai"),
                hook: Hook::EachFrame,
                calls: 3,
                nanoseconds: 5_000_000,
                longest_nanoseconds: 2_500_000,
                operations: Some(180_000),
                most_operations: Some(120_000),
                worst_entity: Id::new("boss"),
            },
            OfAHook {
                file: Arc::from("runaway.rhai"),
                hook: Hook::EachStep,
                calls: 1,
                nanoseconds: 3_000_000,
                longest_nanoseconds: 3_000_000,
                operations: Some(MOST_OPERATIONS),
                most_operations: Some(MOST_OPERATIONS),
                worst_entity: Id::new("spinner"),
            },
        ],
        others: Some(OtherScripts {
            kinds: 2,
            calls: 4,
            nanoseconds: 200_000,
            longest_nanoseconds: 100_000,
            operations: Some(800),
            most_operations: Some(300),
        }),
    }
}

#[test]
fn script_rows_are_sorted_by_time_and_tell_budget_and_others() {
    let rows = scripts::rows_of(&sample_scripts());

    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].label(), "heavy.rhai each_frame × 3");
    assert_eq!(rows[0].budget_label().as_deref(), Some("60% near"));
    assert!(rows[0].detail(0.016).contains("worst entity: boss"));
    assert!(rows[0].detail(0.016).contains("near budget"));

    assert_eq!(rows[1].label(), "runaway.rhai each_step");
    assert_eq!(rows[1].budget_label().as_deref(), Some("100% over"));
    assert!(rows[1].detail(0.016).contains("ran out of budget"));

    assert_eq!(rows[2].label(), "light.rhai told");
    assert_eq!(rows[2].budget_label().as_deref(), Some("1% budget"));

    assert_eq!(rows[3].label(), "2 others together × 4");
}

#[test]
fn the_scripts_tab_renders_rows_in_time_order_reads_them_aloud_and_opens_a_clicked_script() {
    let began = Instant::now();
    let mut profiler = Profiler {
        is_shown: true,
        by: By::Scripts,
        ..Profiler::default()
    };
    let mut frame = told(
        began,
        FRAME,
        1,
        vec![of_the_frame(vec![worked(
            "scripts_each_frame",
            began,
            8,
            0,
        )])],
    );

    frame.scripts = sample_scripts();
    profiler.hears(Some(frame));

    let context = egui::Context::default();
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 400.0));

    let mut run = |events: Vec<Event>| {
        context.data_mut(|data| {
            data.insert_temp(egui::Id::NULL, Named(Vec::new()));
        });

        let mut output = context.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                ..RawInput::default()
            },
            |ui| {
                profiler.show(ui);
            },
        );

        output.textures_delta.clear();

        context.data(|data| data.get_temp::<Named>(egui::Id::NULL).unwrap_or_default().0)
    };

    let named = run(Vec::new());
    let find = |prefix: &str| {
        named
            .iter()
            .find(|(said, _)| said.starts_with(prefix))
            .unwrap_or_else(|| panic!("{prefix} not in {named:?}"))
            .1
    };

    let heavy = find("heavy.rhai each_frame × 3");
    let runaway = find("runaway.rhai each_step");
    let light = find("light.rhai told");
    let others = find("2 others together × 4");

    assert!(heavy.top() < runaway.top());
    assert!(runaway.top() < light.top());
    assert!(light.top() < others.top());

    let at = heavy.center();

    run(vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
    ]);
    run(vec![
        Event::PointerMoved(at),
        Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ]);

    assert_eq!(
        profiler.takes_the_script_to_open(),
        Some(("heavy.rhai".to_owned(), Hook::EachFrame))
    );
    assert_eq!(profiler.takes_the_script_to_open(), None);
}
