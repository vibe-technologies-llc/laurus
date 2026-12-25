use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;
use rtrb::{Producer, RingBuffer};

use super::{Packed, SAMPLES_OF_A_FRAME, lips::LiveLips, packing::Unpacker};
use crate::{RATE, error::Result, flow::Flow, mouth::Mouth};

const SAMPLES_AHEAD: usize = RATE as usize * 30 / 1000;
const ROOM_FOR_SAMPLES: usize = RATE as usize / 5;
const FRAMES_BEFORE_IT_BEGINS: usize = 4;
const MOST_FRAMES_BEFORE_IT_BEGINS: usize = 12;
const MOST_FRAMES_WAITING: usize = 50;
const FRAMES_BEHIND_THAT_BEGIN_ANEW: u32 = 500;
const FRAMES_TOO_MANY: usize = 8;
const FRAMES_TO_SPARE: usize = 2;
const FRAMES_LOOKED_BACK_OVER: u32 = 100;
const MOST_FRAMES_MADE_UP: u32 = 5;
const SAMPLES_TO_COME_BACK_OVER: usize = SAMPLES_OF_A_FRAME / 4;
const A_FRAME_LASTS: Duration = Duration::from_millis(20);

pub struct Live {
    pub(crate) flow: Box<Flow>,
}

struct Gain {
    now: f32,
}

pub struct Listening {
    unpacker: Unpacker,
    waiting: BTreeMap<u32, Packed>,
    waited: Duration,
    next: Option<u32>,
    said_until: u32,
    begins_after: usize,
    made_up: u32,
    waited_for: usize,
    least_waiting: usize,
    looked_back_over: u32,
    gain: Gain,
    frame: Vec<f32>,
    other: Vec<f32>,
    lips: LiveLips,
    mouth: Arc<Mutex<Mouth>>,
    into: Producer<f32>,
    has_ended: Arc<AtomicBool>,
}

impl Gain {
    fn goes_to(&mut self, wanted: f32, over: usize, frame: &mut [f32]) {
        let step = (wanted - self.now) / over as f32;

        for (at, sample) in frame.iter_mut().enumerate() {
            if at < over {
                self.now += step;
            }

            *sample *= self.now;
        }

        self.now = if over <= frame.len() {
            wanted
        } else {
            self.now
        };
    }
}

fn goes_over_into(frame: &mut [f32], other: &[f32]) {
    let whole = frame.len() as f32;

    for (at, (sample, other)) in frame.iter_mut().zip(other).enumerate() {
        *sample += (other - *sample) * (at as f32 / whole);
    }
}

impl Listening {
    pub fn new(mouth: Arc<Mutex<Mouth>>, shows_lips: Arc<AtomicBool>) -> Result<(Self, Live)> {
        let (into, samples) = RingBuffer::new(ROOM_FOR_SAMPLES);
        let has_ended = Arc::new(AtomicBool::new(false));

        let flow = Box::new(Flow::live(samples, has_ended.clone()));

        Ok((
            Self {
                unpacker: Unpacker::new()?,
                waiting: BTreeMap::new(),
                waited: Duration::ZERO,
                next: None,
                said_until: 0,
                begins_after: FRAMES_BEFORE_IT_BEGINS,
                made_up: 0,
                waited_for: 0,
                least_waiting: usize::MAX,
                looked_back_over: 0,
                gain: Gain { now: 0.0 },
                frame: Vec::with_capacity(SAMPLES_OF_A_FRAME),
                other: Vec::with_capacity(SAMPLES_OF_A_FRAME),
                lips: LiveLips::new(shows_lips),
                mouth,
                into,
                has_ended,
            },
            Live { flow },
        ))
    }

    pub fn is_let_go(&self) -> bool {
        self.into.is_abandoned()
    }

    pub fn hears(&mut self, packed: Packed) {
        let until = self.next.unwrap_or(self.said_until);
        let begins_anew = packed.number.saturating_add(FRAMES_BEHIND_THAT_BEGIN_ANEW) < until;

        if packed.number < until && !(begins_anew && self.next.is_none()) {
            return;
        }

        self.waiting.insert(packed.number, packed);

        if self.waiting.len() > MOST_FRAMES_WAITING {
            self.waiting.pop_first();
        }
    }

    fn ahead(&self) -> usize {
        ROOM_FOR_SAMPLES - self.into.slots()
    }

    pub fn turns(&mut self, passed: Duration) {
        if self.next.is_none() {
            self.begins_once_enough_waits(passed);
        }

        while self.next.is_some() && self.ahead() < SAMPLES_AHEAD {
            self.gives_a_frame();
        }

        *self.mouth.lock() = self.lips.at(self.ahead());
    }

    fn begins_once_enough_waits(&mut self, passed: Duration) {
        let Some((&first, _)) = self.waiting.first_key_value() else {
            self.waited = Duration::ZERO;

            return;
        };

        self.waited += passed;

        let is_enough = self.waiting.len() >= self.begins_after
            || self.waiting.values().any(|packed| packed.ends)
            || self.waited >= A_FRAME_LASTS * (self.begins_after as u32 + 1);

        if is_enough {
            self.next = Some(first);
            self.waited = Duration::ZERO;
            self.made_up = 0;
            self.waited_for = 0;
            self.looks_back_anew();
        }
    }

    const fn looks_back_anew(&mut self) {
        self.least_waiting = usize::MAX;
        self.looked_back_over = 0;
    }

    fn gives_a_frame(&mut self) {
        let Some(next) = self.next else {
            return;
        };

        let ends = match self.waiting.remove(&next) {
            Some(packed) => {
                self.begins_later_by_what_was_waited_for();
                self.next = Some(next.wrapping_add(1));
                self.unpacks(&packed)
            }

            None => {
                self.makes_one_up(next);

                self.made_up >= MOST_FRAMES_MADE_UP
            }
        };

        self.lips.hears(&self.frame);

        for sample in &self.frame {
            self.into.push(*sample).ok();
        }

        if ends {
            self.said_until = self.next.unwrap_or_default();
            self.next = None;
        } else if self.made_up == 0 {
            self.catches_up();
        }
    }

    fn begins_later_by_what_was_waited_for(&mut self) {
        if self.waited_for > 0 {
            self.begins_after =
                (self.begins_after + self.waited_for).min(MOST_FRAMES_BEFORE_IT_BEGINS);
            self.waited_for = 0;
            self.looks_back_anew();
        }
    }

    fn unpacks(&mut self, packed: &Packed) -> bool {
        if self.unpacker.unpacks(&packed.bytes, &mut self.frame) {
            self.made_up = 0;
            self.gain
                .goes_to(1.0, SAMPLES_TO_COME_BACK_OVER, &mut self.frame);
        } else {
            self.fades_what_is_made_up();
        }

        if packed.ends {
            self.gain.goes_to(0.0, SAMPLES_OF_A_FRAME, &mut self.frame);
        }

        packed.ends
    }

    fn makes_one_up(&mut self, next: u32) {
        match self.waiting.first_key_value() {
            Some((&first, _)) if first - next > MOST_FRAMES_MADE_UP => self.next = Some(first),
            Some(_) => self.next = Some(next.wrapping_add(1)),

            None => self.waited_for += 1,
        }

        self.fades_what_is_made_up();
    }

    fn fades_what_is_made_up(&mut self) {
        self.unpacker.makes_up_what_is_lost(&mut self.frame);
        self.made_up += 1;

        let left = MOST_FRAMES_MADE_UP.saturating_sub(self.made_up);

        self.gain.goes_to(
            left as f32 / MOST_FRAMES_MADE_UP as f32,
            SAMPLES_OF_A_FRAME,
            &mut self.frame,
        );
    }

    fn catches_up(&mut self) {
        self.least_waiting = self.least_waiting.min(self.waiting.len());
        self.looked_back_over += 1;

        let has_looked_back = self.looked_back_over >= FRAMES_LOOKED_BACK_OVER;
        let is_too_far_behind = self.waiting.len() > self.begins_after + FRAMES_TOO_MANY;

        if has_looked_back && self.least_waiting > FRAMES_TO_SPARE || is_too_far_behind {
            self.goes_over_one();
        }

        if has_looked_back {
            self.begins_after = (self.begins_after - 1).max(FRAMES_BEFORE_IT_BEGINS);
            self.looks_back_anew();
        }
    }

    fn goes_over_one(&mut self) {
        let Some(next) = self.next else {
            return;
        };
        let Some(following) = self
            .waiting
            .get(&next.wrapping_add(1))
            .filter(|following| !following.ends)
            .cloned()
        else {
            return;
        };
        let Some(skipped) = self.waiting.remove(&next) else {
            return;
        };

        if !self.unpacker.unpacks(&skipped.bytes, &mut self.frame)
            || !self.unpacker.unpacks(&following.bytes, &mut self.other)
        {
            self.next = Some(next.wrapping_add(1));

            return;
        }

        self.waiting.remove(&following.number);
        goes_over_into(&mut self.frame, &self.other);
        self.lips.hears(&self.frame);

        for sample in &self.frame {
            self.into.push(*sample).ok();
        }

        self.next = Some(next.wrapping_add(2));
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.has_ended.store(true, Ordering::Release);
    }
}
