use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

use laurus_core::{Doing, OfAThread};
use laurus_render::Timed;
use serde_json::{Value, json};

use super::{Frame, name_of};

const PROCESS: u32 = 1;
const OF_THE_FRAMES: u32 = 1;
const OF_THE_CARD: u32 = 2;
const OF_THE_MAIN_THREAD: u32 = 3;
const OF_THE_FIRST_OTHER_THREAD: u32 = 4;
const PROGRAM: &str = "laurus";
const FRAMES: &str = "Frames";
const CARD: &str = "Graphics card";
const CARD_TIMED_FROM_EACH_FRAME: &str = "Graphics card (from the start of each frame)";

type Once = BTreeSet<(u32, Instant, &'static str, u16)>;

struct Trace {
    origin: Instant,
    events: Vec<Value>,
    threads: BTreeMap<u32, String>,
}

impl Trace {
    fn microseconds(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.origin).as_secs_f64() * 1e6
    }

    fn lasting(&mut self, (name, category): (&str, &str), thread: u32, at: f64, lasting: f64) {
        self.events.push(json!({
            "ph": "X",
            "name": name,
            "cat": category,
            "pid": PROCESS,
            "tid": thread,
            "ts": at,
            "dur": lasting,
        }));
    }

    fn counted(&mut self, name: &str, at: f64, value: f64) {
        self.events.push(json!({
            "ph": "C",
            "name": name,
            "pid": PROCESS,
            "ts": at,
            "args": { "value": value },
        }));
    }

    fn of_a_thread(&mut self, thread: &OfAThread, frame: &Frame, once: &mut Once) {
        let number = if thread.took_them {
            OF_THE_MAIN_THREAD
        } else {
            OF_THE_FIRST_OTHER_THREAD.saturating_add(thread.thread)
        };

        self.threads
            .entry(number)
            .or_insert_with(|| name_of(thread));

        for span in &thread.spans {
            if once.insert((number, span.began, span.name, span.depth)) {
                let at = self.microseconds(span.began);

                self.lasting(
                    (span.name, category(span.doing)),
                    number,
                    at,
                    span.took.as_secs_f64() * 1e6,
                );
            }
        }

        for running in &thread.running {
            if once.insert((number, running.began, running.name, running.depth)) {
                let at = self.microseconds(running.began);
                let so_far = self.microseconds(frame.ended()) - at;

                self.lasting(
                    (running.name, category(running.doing)),
                    number,
                    at,
                    so_far.max(0.0),
                );
            }
        }
    }

    fn of_the_card(&mut self, frame: &Frame) {
        let Some(card) = &frame.card else {
            return;
        };

        let named = if card.began.is_some() {
            CARD
        } else {
            CARD_TIMED_FROM_EACH_FRAME
        };
        let mut at = self.microseconds(card.began.unwrap_or(frame.began));

        self.threads.insert(OF_THE_CARD, named.to_owned());

        for Timed { pass, took } in &card.passes {
            let lasting = took.as_secs_f64() * 1e6;

            self.lasting((pass, "card"), OF_THE_CARD, at, lasting);
            at += lasting;
        }
    }

    fn of_a_frame(&mut self, frame: &Frame, once: &mut Once) {
        let at = self.microseconds(frame.began);
        let took = frame.took.as_secs_f64();
        let missed: u32 = frame.threads.iter().map(|thread| thread.missed).sum();

        self.lasting(
            (&format!("Frame {}", frame.number), "frame"),
            OF_THE_FRAMES,
            at,
            took * 1e6,
        );
        self.counted("Frame, ms", at, took * 1e3);
        self.counted("Spans missed", at, f64::from(missed));

        if let Some(sound) = frame.sound {
            self.counted("Sound, % of its time", at, f64::from(sound) * 100.0);
        }

        self.of_the_card(frame);

        for thread in &frame.threads {
            self.of_a_thread(thread, frame, once);
        }
    }

    fn written(mut self) -> String {
        let named = |thread: u32, of: &str, name: &str| {
            json!({
                "ph": "M",
                "name": of,
                "pid": PROCESS,
                "tid": thread,
                "args": { "name": name },
            })
        };
        let mut events = vec![named(OF_THE_FRAMES, "process_name", PROGRAM)];

        for (&thread, name) in &self.threads {
            events.push(named(thread, "thread_name", name));
            events.push(json!({
                "ph": "M",
                "name": "thread_sort_index",
                "pid": PROCESS,
                "tid": thread,
                "args": { "sort_index": thread },
            }));
        }

        events.append(&mut self.events);

        json!({
            "displayTimeUnit": "ms",
            "traceEvents": events,
        })
        .to_string()
    }
}

const fn category(doing: Doing) -> &'static str {
    match doing {
        Doing::Working => "work",
        Doing::Waiting => "wait",
    }
}

fn earliest(frames: &[Frame]) -> Option<Instant> {
    frames
        .iter()
        .flat_map(|frame| {
            let spans = frame.threads.iter().flat_map(|thread| {
                let ended = thread.spans.iter().map(|span| span.began);

                ended.chain(thread.running.iter().map(|running| running.began))
            });
            let card = frame.card.as_ref().and_then(|card| card.began);

            spans.chain(card).chain([frame.began])
        })
        .min()
}

pub fn traced(frames: &[Frame]) -> String {
    let mut trace = Trace {
        origin: earliest(frames).unwrap_or_else(Instant::now),
        events: Vec::new(),
        threads: BTreeMap::from([(OF_THE_FRAMES, FRAMES.to_owned())]),
    };
    let mut once = Once::new();

    for frame in frames {
        trace.of_a_frame(frame, &mut once);
    }

    trace.written()
}

#[cfg(test)]
mod tests;
