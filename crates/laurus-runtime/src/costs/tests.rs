use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread, Span, are_spans_recorded, records_spans, span, takes_spans};
use laurus_render::{Measured, Timed};

use super::{
    Build, Census, FramesOf, MOST_NAMES_TOLD, MeasuredOn, Metering, Reckoning, Report,
    reckoning::FRAMES_LEFT_OUT,
};

const A_FRAME: Duration = Duration::from_millis(20);

fn ms(of: u64) -> Duration {
    Duration::from_millis(of)
}

fn a_span(
    name: &'static str,
    began: Instant,
    (from, took): (u64, u64),
    depth: u16,
    doing: Doing,
) -> Span {
    Span {
        name,
        began: began + ms(from),
        took: ms(took),
        depth,
        doing,
    }
}

fn main_thread(spans: Vec<Span>) -> OfAThread {
    OfAThread {
        thread: 0,
        named: None,
        took_them: true,
        spans,
        running: Vec::new(),
        missed: 0,
    }
}

fn a_pool_thread(number: u32, spans: Vec<Span>) -> OfAThread {
    OfAThread {
        thread: number,
        named: Some(Arc::from(format!("TaskPool ({number})"))),
        took_them: false,
        ..main_thread(spans)
    }
}

fn warmed(reckoning: &mut Reckoning, began: Instant) {
    for frame in 0..FRAMES_LEFT_OUT {
        let at = began + A_FRAME * frame;
        let loads = a_span("load", at, (0, 19), 0, Doing::Working);

        reckoning.hears((at, A_FRAME), vec![main_thread(vec![loads])], None);
    }
}

fn after_the_left_out(began: Instant, frame: u32) -> Instant {
    began + A_FRAME * (FRAMES_LEFT_OUT + frame)
}

#[test]
fn what_each_name_took_alone_is_told_as_its_median_and_its_worst_over_the_frames_counted() {
    let began = Instant::now();
    let mut reckoning = Reckoning::default();

    warmed(&mut reckoning, began);

    for (frame, steps) in [4, 6, 12].into_iter().enumerate() {
        let at = after_the_left_out(began, frame as u32);
        let spans = vec![
            a_span("steps", at, (0, steps), 0, Doing::Working),
            a_span("moves", at, (1, 2), 1, Doing::Working),
            a_span("gpu", at, (14, 3), 0, Doing::Waiting),
        ];

        reckoning.hears((at, A_FRAME), vec![main_thread(spans)], None);
    }

    let costs = reckoning.reckoned();

    assert_eq!((costs.frames, costs.left_out), (3, FRAMES_LEFT_OUT));
    assert_eq!(costs.length.median, A_FRAME);

    let work: Vec<_> = costs
        .work
        .named
        .iter()
        .map(|one| (one.name, one.median, one.worst, one.frames))
        .collect();

    assert_eq!(
        work,
        [("steps", ms(4), ms(10), 3), ("moves", ms(2), ms(2), 3)]
    );
    assert_eq!(costs.waits.named[0].name, "gpu");
    assert_eq!(costs.work.rest, None);
}

#[test]
fn a_name_that_runs_on_whichever_thread_is_one_and_a_frame_without_it_counts_as_nothing() {
    let began = Instant::now();
    let mut reckoning = Reckoning::default();

    warmed(&mut reckoning, began);

    for (frame, (thread, took)) in [(1, 8), (2, 6), (3, 0)].into_iter().enumerate() {
        let at = after_the_left_out(began, frame as u32);
        let spans: Vec<Span> = (took > 0)
            .then(|| a_span("thinks", at, (0, took), 0, Doing::Working))
            .into_iter()
            .collect();

        reckoning.hears((at, A_FRAME), vec![a_pool_thread(thread, spans)], None);
    }

    let costs = reckoning.reckoned();
    let [thinks] = costs.work.named.as_slice() else {
        panic!("{costs:?}");
    };

    assert_eq!(thinks.of, "Systems");
    assert_eq!(
        (thinks.median, thinks.worst, thinks.frames),
        (ms(6), ms(8), 2)
    );
}

#[test]
fn a_span_over_two_frames_is_in_each_for_the_part_that_lay_in_it() {
    let began = Instant::now();
    let mut reckoning = Reckoning::default();

    warmed(&mut reckoning, began);

    let first = after_the_left_out(began, 0);
    let second = after_the_left_out(began, 1);
    let long = a_span("bakes", first, (10, 25), 0, Doing::Working);

    reckoning.hears((first, A_FRAME), vec![], None);
    reckoning.hears((second, A_FRAME), vec![a_pool_thread(1, vec![long])], None);

    let costs = reckoning.reckoned();
    let [bakes] = costs.work.named.as_slice() else {
        panic!("{costs:?}");
    };

    assert_eq!((bakes.worst, bakes.frames), (ms(15), 2));
}

#[test]
fn past_the_bound_the_names_are_summed_together() {
    const NAMES: [&str; 18] = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r",
    ];

    let began = Instant::now();
    let mut reckoning = Reckoning::default();

    warmed(&mut reckoning, began);

    let at = after_the_left_out(began, 0);
    let spans = NAMES
        .iter()
        .enumerate()
        .map(|(place, name)| a_span(name, at, (place as u64, 1), 0, Doing::Working))
        .collect();

    reckoning.hears((at, A_FRAME), vec![main_thread(spans)], None);

    let costs = reckoning.reckoned();
    let rest = costs.work.rest.expect("a rest");

    assert_eq!(costs.work.named.len(), MOST_NAMES_TOLD);
    assert_eq!(rest.names, 2);
    assert_eq!(rest.median, ms(2));
}

#[test]
fn a_pass_is_counted_once_however_often_its_measure_is_told_and_those_left_out_are_not() {
    let began = Instant::now();
    let mut reckoning = Reckoning::default();
    let measured = |run, took| Measured {
        run,
        began: None,
        passes: vec![Timed {
            pass: "traced",
            took: ms(took),
        }],
    };

    for frame in 0..FRAMES_LEFT_OUT {
        let at = began + A_FRAME * frame;

        reckoning.hears((at, A_FRAME), vec![], Some(&measured(u64::from(frame), 90)));
    }

    for (frame, (run, took)) in [(30, 4), (30, 4), (31, 8), (32, 6)].into_iter().enumerate() {
        let at = after_the_left_out(began, frame as u32);

        reckoning.hears((at, A_FRAME), vec![], Some(&measured(run, took)));
    }

    let costs = reckoning.reckoned();
    let [traced] = costs.passes.named.as_slice() else {
        panic!("{costs:?}");
    };

    assert_eq!(costs.frames_the_card_measured, 3);
    assert_eq!((traced.median, traced.worst), (ms(6), ms(8)));
}

#[test]
fn nothing_is_reckoned_of_nothing_and_of_no_more_than_what_is_left_out() {
    let mut reckoning = Reckoning::default();

    assert_eq!(reckoning.reckoned().frames, 0);

    warmed(&mut reckoning, Instant::now());

    let costs = reckoning.reckoned();

    assert_eq!((costs.frames, costs.left_out), (0, FRAMES_LEFT_OUT));
    assert!(costs.work.named.is_empty());
}

#[test]
fn spans_are_recorded_only_while_costs_are_being_metered() {
    assert!(!are_spans_recorded());

    drop(span("unheard"));

    assert!(takes_spans().is_empty());

    let mut metering = Metering::begins();

    metering.plays_a_frame_alone(|| drop(span("heard")));

    assert!(are_spans_recorded());

    drop(metering);

    assert!(!are_spans_recorded());

    records_spans(false);
}

#[test]
fn a_report_is_written_whole_and_reads_back_as_the_numbers_it_holds() {
    let began = Instant::now();
    let mut reckoning = Reckoning::default();

    warmed(&mut reckoning, began);

    let at = after_the_left_out(began, 0);
    let spans = vec![a_span("steps", at, (0, 5), 0, Doing::Working)];

    reckoning.hears((at, A_FRAME), vec![main_thread(spans)], None);

    let report = Report {
        on: MeasuredOn {
            build: Build::Debug,
            ..MeasuredOn::alone(FramesOf::Played)
        },
        costs: reckoning.reckoned(),
        census: Census {
            entities: 7,
            ..Census::default()
        },
    };
    let into = std::env::temp_dir().join(format!("laurus-costs-{}.json", std::process::id()));

    report.writes(&into).expect("writes");

    let read: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&into).expect("reads")).expect("json");

    std::fs::remove_file(&into).ok();

    assert_eq!(read, report.as_json());
    assert_eq!(read["there_is"]["entities"], 7);
    assert_eq!(read["milliseconds_by_thread"]["named"][0]["median"], 5.0);
    assert!(
        read["measured_on"]["build"]
            .as_str()
            .is_some_and(|said| said.contains("debug"))
    );
    assert!(read["no_card"].is_string());
    assert!(read.get("milliseconds_by_pass").is_none());

    let said = report.to_string();

    assert!(said.contains("Main thread: steps"), "{said}");
}
