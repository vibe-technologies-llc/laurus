use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use laurus_core::{Doing, OfAThread, Running, Span};
use laurus_render::{Measured, Timed};
use laurus_runtime::FrameTold;

use crate::look;

pub const MOST_FRAMES: usize = 600;
pub const MOST_BYTES: usize = 32 << 20;
const THREADS_OF_OURS: &str = "laurus-";
const THREADS_OF_SYSTEMS: &str = "TaskPool (";
const LATE_FROM_THIS_MANY_TIMES_ITS_TIME: f64 = 1.25;
const MOST_FRAMES_THE_CARD_IS_BEHIND: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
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
    pub lane: Lane,
    pub named: String,
    pub spans: Vec<Laid>,
    pub missed: u32,
    pub is_on_the_clock: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub lane: Lane,
    pub of: String,
    pub name: &'static str,
    pub doing: Doing,
    pub alone: f64,
    pub times: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub number: u64,
    pub began: Instant,
    pub took: Duration,
    pub meant_to_take: Duration,
    pub sound: Option<f32>,
    pub card: Option<Measured>,
    run: Option<u64>,
    threads: Vec<OfAThread>,
}

#[derive(Debug, Default)]
pub struct Frames {
    kept: VecDeque<Frame>,
    bytes: usize,
    told: u64,
    revision: u64,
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

fn seconds_from(began: Instant, at: Instant) -> f64 {
    match at.checked_duration_since(began) {
        Some(after) => after.as_secs_f64(),
        None => -began.duration_since(at).as_secs_f64(),
    }
}

fn weight_of(thread: &OfAThread) -> usize {
    size_of::<OfAThread>()
        + thread.spans.capacity() * size_of::<Span>()
        + thread.running.capacity() * size_of::<Running>()
}

fn weight_of_the_card(card: &Measured) -> usize {
    card.passes.capacity() * size_of::<Timed>()
}

fn number_of_systems(named: &str) -> Option<&str> {
    named.strip_prefix(THREADS_OF_SYSTEMS)?.strip_suffix(')')
}

fn name_of(thread: &OfAThread) -> String {
    match &thread.named {
        _ if thread.took_them => "Main thread".to_owned(),
        Some(named) if let Some(number) = number_of_systems(named) => format!("Systems {number}"),
        Some(named) => look::spoken(named.strip_prefix(THREADS_OF_OURS).unwrap_or(named)),
        None => format!("Thread {}", thread.thread),
    }
}

const fn tells_something(thread: &OfAThread, depth: u16, doing: Doing) -> bool {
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

impl Frame {
    pub fn is_late(&self) -> bool {
        self.took.as_secs_f64()
            > self.meant_to_take.as_secs_f64() * LATE_FROM_THIS_MANY_TIMES_ITS_TIME
    }

    pub fn ended(&self) -> Instant {
        self.began + self.took
    }

    fn weight(&self) -> usize {
        size_of::<Self>()
            + self.threads.iter().map(weight_of).sum::<usize>()
            + self.card.as_ref().map_or(0, weight_of_the_card)
    }

    fn takes_in(&mut self, from: &OfAThread, span: Span) {
        if let Some(thread) = self
            .threads
            .iter_mut()
            .find(|thread| thread.thread == from.thread)
        {
            thread
                .running
                .retain(|running| (running.began, running.name) != (span.began, span.name));
            thread.spans.push(span);
            return;
        }

        self.threads.push(OfAThread {
            thread: from.thread,
            named: from.named.clone(),
            took_them: from.took_them,
            spans: vec![span],
            running: Vec::new(),
            missed: 0,
        });
    }

    fn row_of_the_card(&self, card: &Measured) -> Row {
        let mut from = card
            .began
            .map_or(0.0, |began| seconds_from(self.began, began));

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
            lane: Lane::Card,
            named: "Graphics card".to_owned(),
            spans,
            missed: 0,
            is_on_the_clock: card.began.is_some(),
        }
    }

    fn row_of(&self, thread: &OfAThread) -> Row {
        let frame = self.took.as_secs_f64();
        let ended = thread.spans.iter().map(|span| {
            let from = seconds_from(self.began, span.began);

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
            let from = seconds_from(self.began, running.began);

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
                Lane::Main
            } else {
                Lane::Thread(thread.thread)
            },
            named: name_of(thread),
            spans,
            missed: thread.missed,
            is_on_the_clock: true,
        }
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .card
            .iter()
            .map(|card| self.row_of_the_card(card))
            .chain(
                self.threads
                    .iter()
                    .filter(|thread| did_something(thread))
                    .map(|thread| self.row_of(thread)),
            )
            .collect();

        rows.sort_by_key(|row| match row.lane {
            Lane::Main => (0, 0),
            Lane::Card => (1, 0),
            Lane::Thread(thread) => (2, thread),
        });

        rows
    }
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

impl Frames {
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Frame> + ExactSizeIterator {
        self.kept.iter()
    }

    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn at(&self, at: usize) -> Option<&Frame> {
        self.kept.get(at)
    }

    pub fn place_of(&self, number: u64) -> Option<usize> {
        self.kept
            .binary_search_by_key(&number, |frame| frame.number)
            .ok()
    }

    pub fn number_begun_at(&self, began: Instant) -> Option<u64> {
        self.kept
            .iter()
            .rev()
            .find(|frame| frame.began == began)
            .map(|frame| frame.number)
    }

    pub fn copied(&self) -> Vec<Frame> {
        self.kept.iter().cloned().collect()
    }

    pub const fn bytes(&self) -> usize {
        self.bytes
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn newest(&self) -> Option<&Frame> {
        self.kept
            .iter()
            .rev()
            .take(MOST_FRAMES_THE_CARD_IS_BEHIND)
            .find(|frame| frame.card.is_some() || frame.run.is_none())
            .or_else(|| self.kept.back())
    }

    pub fn waits_for_the_card(&self) -> bool {
        self.kept
            .back()
            .is_some_and(|last| last.run.is_some() && last.card.is_none())
    }

    pub fn hears_of_the_card(&mut self, measured: &Measured) {
        if measured.passes.is_empty() {
            return;
        }

        let asked = self
            .kept
            .iter_mut()
            .rev()
            .find(|frame| frame.run == Some(measured.run));

        if let Some(frame) = asked
            && frame.card.is_none()
        {
            self.bytes += weight_of_the_card(measured);
            self.revision += 1;
            frame.card = Some(measured.clone());
        }
    }

    pub fn keeps(&mut self, told: FrameTold) {
        self.lays_back_what_began_before(&told);
        self.told += 1;
        self.revision += 1;

        let frame = Frame {
            number: self.told,
            began: told.began,
            took: told.took,
            meant_to_take: told.meant_to_take,
            sound: told.sound,
            card: None,
            run: told.run,
            threads: told.threads,
        };

        self.bytes += frame.weight();
        self.kept.push_back(frame);
        self.hears_of_the_card(&told.measured);
        self.lets_go_of_the_oldest();
    }

    fn lays_back_what_began_before(&mut self, told: &FrameTold) {
        for thread in &told.threads {
            let began_before = thread.spans.iter().filter(|span| {
                span.began < told.began && tells_something(thread, span.depth, span.doing)
            });

            for span in began_before {
                for frame in self
                    .kept
                    .iter_mut()
                    .rev()
                    .take_while(|frame| frame.ended() > span.began)
                {
                    let before = frame.weight();

                    frame.takes_in(thread, *span);
                    self.bytes += frame.weight() - before;
                }
            }
        }
    }

    fn lets_go_of_the_oldest(&mut self) {
        while (self.kept.len() > MOST_FRAMES || self.bytes > MOST_BYTES)
            && let Some(oldest) = self.kept.pop_front()
        {
            self.bytes -= oldest.weight();
        }
    }
}

pub mod recording;
mod trace;

#[cfg(test)]
pub mod tests;
