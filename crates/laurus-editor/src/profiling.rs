use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use laurus_core::{OfAThread, Running, Span};
use laurus_render::{Measured, Timed};
pub use laurus_runtime::{Cost, Laid, Row, SpanLane as Lane, costliest, name_of};
use laurus_runtime::{FrameTold, Stretched, lays_a_span_into, rows_of, tells_something};
use laurus_script::ScriptTally;

pub const MOST_FRAMES: usize = 600;
pub const MOST_BYTES: usize = 32 << 20;
const LATE_FROM_THIS_MANY_TIMES_ITS_TIME: f64 = 1.25;
const MOST_FRAMES_THE_CARD_IS_BEHIND: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub number: u64,
    pub began: Instant,
    pub took: Duration,
    pub meant_to_take: Duration,
    pub sound: Option<f32>,
    pub card: Option<Measured>,
    pub scripts: ScriptTally,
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

fn weight_of(thread: &OfAThread) -> usize {
    size_of::<OfAThread>()
        + thread.spans.capacity() * size_of::<Span>()
        + thread.running.capacity() * size_of::<Running>()
}

fn weight_of_the_card(card: &Measured) -> usize {
    card.passes.capacity() * size_of::<Timed>()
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
            + self.scripts.weight()
    }

    pub fn rows(&self) -> Vec<Row> {
        rows_of(Stretched {
            began: self.began,
            took: self.took,
            threads: &self.threads,
            card: self.card.as_ref(),
        })
    }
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
            scripts: told.scripts,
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

                    lays_a_span_into(&mut frame.threads, thread, *span);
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
