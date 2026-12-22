use std::{
    hint::black_box,
    thread,
    time::{Duration, Instant},
};

use super::{
    Doing, MOST_SPANS_OF_A_THREAD, OfAThread, Running, Span, THREADS, are_spans_recorded,
    records_spans, span, takes_spans, waiting,
};

const SPANS_MEASURED: u32 = 200_000;

fn told(of: &OfAThread) -> Vec<(&'static str, u16)> {
    of.spans
        .iter()
        .map(|span| (span.name, span.depth))
        .collect()
}

fn named<'a>(all: &'a [OfAThread], thread: &str) -> &'a OfAThread {
    all.iter()
        .find(|of| of.named.as_deref() == Some(thread))
        .unwrap_or_else(|| panic!("{thread} in {all:?}"))
}

fn span_of(of: &OfAThread, name: &str) -> Span {
    *of.spans
        .iter()
        .find(|span| span.name == name)
        .unwrap_or_else(|| panic!("{name} in {of:?}"))
}

fn on_a_thread(name: &str, work: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .name(name.to_owned())
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("a thread that ended well");
}

#[test]
fn nothing_is_recorded_while_nobody_looks() {
    drop(span("unseen"));

    assert!(!are_spans_recorded());
    assert_eq!(takes_spans(), []);
    assert!(THREADS.lock().known.is_empty());

    records_spans(true);
    drop(span("seen"));
    records_spans(false);
    drop(span("unseen again"));

    assert_eq!(takes_spans(), []);
    assert!(THREADS.lock().known.is_empty());
}

#[test]
fn a_span_within_another_is_told_as_deeper_and_lies_within_it() {
    records_spans(true);

    on_a_thread("nests", || {
        let _frame = span("frame");

        {
            let _step = span("step");
            let _wait = waiting("wait");
        }

        drop(span("draw"));
    });

    let all = takes_spans();
    let of = named(&all, "nests");

    assert_eq!(
        told(of),
        [("wait", 2), ("step", 1), ("draw", 1), ("frame", 0)]
    );

    let [frame, step, wait] = ["frame", "step", "wait"].map(|name| span_of(of, name));

    assert!(frame.began <= step.began && step.ended() <= frame.ended());
    assert!(step.began <= wait.began && wait.ended() <= step.ended());
    assert_eq!((step.doing, wait.doing), (Doing::Working, Doing::Waiting));
}

#[test]
fn each_thread_tells_its_own_spans_under_its_own_name() {
    records_spans(true);

    let threads: Vec<_> = ["loads", "cooks"]
        .into_iter()
        .map(|name| {
            thread::Builder::new()
                .name(name.to_owned())
                .spawn(move || {
                    let _outer = span(name);

                    drop(span("within"));
                })
                .expect("a thread")
        })
        .collect();

    for thread in threads {
        thread.join().expect("a thread that ended well");
    }

    let all = takes_spans();

    assert_eq!(told(named(&all, "loads")), [("within", 1), ("loads", 0)]);
    assert_eq!(told(named(&all, "cooks")), [("within", 1), ("cooks", 0)]);
    assert!(!all.iter().any(|of| of.took_them));
    assert_ne!(named(&all, "loads").thread, named(&all, "cooks").thread);
    assert_eq!(takes_spans(), []);
    assert!(THREADS.lock().known.is_empty());
}

#[test]
fn a_thread_that_records_more_than_it_may_keeps_the_first_and_counts_the_rest() {
    records_spans(true);

    on_a_thread("floods", || {
        for _ in 0..MOST_SPANS_OF_A_THREAD + 7 {
            drop(span("one"));
        }
    });

    let all = takes_spans();
    let of = named(&all, "floods");

    assert!(of.spans.len() >= MOST_SPANS_OF_A_THREAD);
    assert!(of.missed > 0);
    assert_eq!(
        of.spans.len() + of.missed as usize,
        MOST_SPANS_OF_A_THREAD + 7
    );
}

fn running(of: &OfAThread) -> Vec<(&'static str, u16)> {
    of.running
        .iter()
        .map(|running| (running.name, running.depth))
        .collect()
}

#[test]
fn a_step_still_running_is_told_each_time_until_it_ends() {
    records_spans(true);

    let load = span("load");
    let began = takes_spans();

    drop(span("read"));

    let cook = span("cook");
    let going_on = takes_spans();

    drop(cook);
    drop(load);

    let ended = takes_spans();

    let Running {
        began: since,
        doing,
        ..
    } = began[0].running[0];

    assert_eq!(running(&began[0]), [("load", 0)]);
    assert_eq!(told(&began[0]), []);
    assert_eq!(doing, Doing::Working);
    assert_eq!(running(&going_on[0]), [("load", 0), ("cook", 1)]);
    assert_eq!(told(&going_on[0]), [("read", 1)]);
    assert_eq!(running(&ended[0]), []);
    assert_eq!(told(&ended[0]), [("cook", 1), ("load", 0)]);
    assert_eq!(span_of(&ended[0], "load").began, since);
    assert_eq!(takes_spans(), []);
}

#[test]
fn a_thread_that_floods_its_ring_tells_nothing_as_running_that_has_ended() {
    records_spans(true);

    on_a_thread("floods", || {
        for _ in 0..2 * MOST_SPANS_OF_A_THREAD {
            let _outer = span("outer");
            let _inner = span("inner");
        }
    });

    assert_eq!(running(named(&takes_spans(), "floods")), []);

    let outer = span("outer");

    for _ in 0..2 * MOST_SPANS_OF_A_THREAD {
        drop(span("inner"));
    }

    drop(takes_spans());
    drop(outer);
    drop(span("after"));

    let all = takes_spans();

    assert_eq!(running(&all[0]), []);
    assert_eq!(told(&all[0]), [("outer", 0), ("after", 0)]);
}

#[test]
fn a_thread_is_heard_again_when_recording_goes_on() {
    records_spans(true);
    drop(span("before"));
    records_spans(false);
    records_spans(true);
    drop(span("after"));

    let all = takes_spans();

    assert_eq!(all.len(), 1);
    assert!(all[0].took_them);
    assert_eq!(told(&all[0]), [("after", 0)]);
}

#[test]
fn a_span_begun_before_anyone_looked_leaves_the_depth_of_those_after_as_it_was() {
    let unseen = span("unseen");

    records_spans(true);
    drop(span("seen"));
    drop(unseen);
    drop(span("seen too"));

    let all = takes_spans();

    assert_eq!(told(&all[0]), [("seen", 0), ("seen too", 0)]);
}

fn nanoseconds_of_a_span() -> f64 {
    let began = Instant::now();

    for round in 0..SPANS_MEASURED {
        drop(black_box(span("one")));

        if are_spans_recorded() && round % 1024 == 0 {
            black_box(takes_spans());
        }
    }

    Duration::as_secs_f64(&began.elapsed()) * 1e9 / f64::from(SPANS_MEASURED)
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_span_costs_while_nobody_looks_and_while_somebody_does() {
    let unseen = nanoseconds_of_a_span();

    records_spans(true);

    let seen = nanoseconds_of_a_span();

    println!("{unseen:.2} ns while nobody looks, {seen:.1} ns while somebody does");
}
