use std::time::{Duration, Instant};

use laurus_core::{Doing, OfAThread, Span};
use laurus_render::{Measured, Timed};

const THREADS_OF_OURS: &str = "laurus-";
const THREADS_OF_SYSTEMS: &str = "TaskPool (";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanLane {
    Main,
    Card,
    Thread(u32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    pub name: &'static str,
    pub from: f64,
    pub to: f64,
    pub alone: f64,
    pub depth: u16,
    pub doing: Doing,
    pub is_running: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub lane: SpanLane,
    pub named: String,
    pub spans: Vec<Laid>,
    pub missed: u32,
    pub is_on_the_clock: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub lane: SpanLane,
    pub of: String,
    pub name: &'static str,
    pub doing: Doing,
    pub alone: f64,
    pub times: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Stretched<'a> {
    pub began: Instant,
    pub took: Duration,
    pub threads: &'a [OfAThread],
    pub card: Option<&'a Measured>,
}

impl Laid {
    pub fn took(&self) -> f64 {
        self.to - self.from
    }

    fn within(&self, frame: f64) -> f64 {
        (self.to.min(frame) - self.from.max(0.0)).max(0.0)
    }
}

impl Row {
    pub fn deep(&self) -> usize {
        self.spans
            .iter()
            .map(|span| usize::from(span.depth) + 1)
            .max()
            .unwrap_or(0)
    }
}

pub fn spoken(name: &str) -> String {
    let mut letters = name.replace(['_', '-'], " ").chars().collect::<Vec<_>>();

    if let Some(first) = letters.first_mut() {
        first.make_ascii_uppercase();
    }

    letters.into_iter().collect()
}

fn number_of_systems(named: &str) -> Option<&str> {
    named.strip_prefix(THREADS_OF_SYSTEMS)?.strip_suffix(')')
}

pub fn name_of(thread: &OfAThread) -> String {
    match &thread.named {
        _ if thread.took_them => "Main thread".to_owned(),
        Some(named) if let Some(number) = number_of_systems(named) => format!("Systems {number}"),
        Some(named) => spoken(named.strip_prefix(THREADS_OF_OURS).unwrap_or(named)),
        None => format!("Thread {}", thread.thread),
    }
}

pub const fn tells_something(thread: &OfAThread, depth: u16, doing: Doing) -> bool {
    thread.took_them || depth > 0 || matches!(doing, Doing::Working)
}

fn did_something(thread: &OfAThread) -> bool {
    thread.missed > 0
        || thread
            .spans
            .iter()
            .any(|span| tells_something(thread, span.depth, span.doing))
        || thread
            .running
            .iter()
            .any(|running| tells_something(thread, running.depth, running.doing))
}

pub fn lays_a_span_into(threads: &mut Vec<OfAThread>, from: &OfAThread, span: Span) {
    if let Some(thread) = threads
        .iter_mut()
        .find(|thread| thread.thread == from.thread)
    {
        thread
            .running
            .retain(|running| (running.began, running.name) != (span.began, span.name));
        thread.spans.push(span);
        return;
    }

    threads.push(OfAThread {
        thread: from.thread,
        named: from.named.clone(),
        took_them: from.took_them,
        spans: vec![span],
        running: Vec::new(),
        missed: 0,
    });
}

fn seconds_from(began: Instant, at: Instant) -> f64 {
    match at.checked_duration_since(began) {
        Some(after) => after.as_secs_f64(),
        None => -began.duration_since(at).as_secs_f64(),
    }
}

fn takes_from_those_around(spans: &mut [Laid], frame: f64) {
    let mut around: Vec<usize> = Vec::new();

    spans.sort_by(|one, other| {
        one.from
            .total_cmp(&other.from)
            .then(one.depth.cmp(&other.depth))
    });

    for at in 0..spans.len() {
        let span = spans[at];

        while let Some(last) = around.last()
            && (spans[*last].depth >= span.depth || spans[*last].to <= span.from)
        {
            around.pop();
        }

        if let Some(within) = around.last() {
            spans[*within].alone = (spans[*within].alone - span.within(frame)).max(0.0);
        }

        around.push(at);
    }
}

fn row_of_the_card(began: Instant, card: &Measured) -> Row {
    let mut from = card.began.map_or(0.0, |at| seconds_from(began, at));

    let spans = card
        .passes
        .iter()
        .map(|Timed { pass, took }| {
            let took = took.as_secs_f64();
            let laid = Laid {
                name: pass,
                from,
                to: from + took,
                alone: took,
                depth: 0,
                doing: Doing::Working,
                is_running: false,
            };

            from = laid.to;
            laid
        })
        .collect();

    Row {
        lane: SpanLane::Card,
        named: "Graphics card".to_owned(),
        spans,
        missed: 0,
        is_on_the_clock: card.began.is_some(),
    }
}

fn row_of(began: Instant, took: Duration, thread: &OfAThread) -> Row {
    let frame = took.as_secs_f64();
    let ended = thread.spans.iter().map(|span| {
        let from = seconds_from(began, span.began);

        Laid {
            name: span.name,
            from,
            to: from + span.took.as_secs_f64(),
            alone: 0.0,
            depth: span.depth,
            doing: span.doing,
            is_running: false,
        }
    });
    let running = thread.running.iter().map(|running| {
        let from = seconds_from(began, running.began);

        Laid {
            name: running.name,
            from,
            to: frame.max(from),
            alone: 0.0,
            depth: running.depth,
            doing: running.doing,
            is_running: true,
        }
    });

    let mut spans: Vec<Laid> = ended
        .chain(running)
        .map(|laid| Laid {
            alone: laid.within(frame),
            ..laid
        })
        .collect();

    takes_from_those_around(&mut spans, frame);

    Row {
        lane: if thread.took_them {
            SpanLane::Main
        } else {
            SpanLane::Thread(thread.thread)
        },
        named: name_of(thread),
        spans,
        missed: thread.missed,
        is_on_the_clock: true,
    }
}

pub fn rows_of(frame: Stretched<'_>) -> Vec<Row> {
    let mut rows: Vec<Row> = frame
        .card
        .iter()
        .map(|card| row_of_the_card(frame.began, card))
        .chain(
            frame
                .threads
                .iter()
                .filter(|thread| did_something(thread))
                .map(|thread| row_of(frame.began, frame.took, thread)),
        )
        .collect();

    rows.sort_by_key(|row| match row.lane {
        SpanLane::Main => (0, 0),
        SpanLane::Card => (1, 0),
        SpanLane::Thread(thread) => (2, thread),
    });

    rows
}

pub fn costliest(rows: &[Row]) -> Vec<Cost> {
    let mut costs: Vec<Cost> = Vec::new();

    for row in rows {
        for span in &row.spans {
            let known = costs.iter_mut().find(|cost| {
                (cost.lane, cost.name, cost.doing) == (row.lane, span.name, span.doing)
            });

            match known {
                Some(cost) => {
                    cost.alone += span.alone;
                    cost.times += 1;
                }

                None => costs.push(Cost {
                    lane: row.lane,
                    of: row.named.clone(),
                    name: span.name,
                    doing: span.doing,
                    alone: span.alone,
                    times: 1,
                }),
            }
        }
    }

    costs.sort_by(|one, other| {
        (one.doing == Doing::Waiting)
            .cmp(&(other.doing == Doing::Waiting))
            .then(other.alone.total_cmp(&one.alone))
    });
    costs
}
