use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use rtrb::Consumer;

use crate::{
    RATE,
    clip::Clip,
    kernel::{BEFORE, Kernel, TAPS},
    mixer::{INAUDIBLE, SHARE_OF_A_FADE},
    place::{FlowingPiece, Place},
};

const AFTER: u64 = (TAPS - BEFORE) as u64;
const PARTS_OF_A_SECOND_IT_IS_LATE_WITHIN: u32 = 50;
const PARTS_OF_A_SECOND_IT_IS_READY_WITH: u32 = 10;
pub const LEAST_FADE_A_FRAME: f32 = SHARE_OF_A_FADE / crate::mixer::Block::FRAMES as f32;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sum {
    pub of_one: f32,
    pub of_two: [f32; 2],
}

pub struct Poured {
    samples: Consumer<f32>,
    has_ended: Arc<AtomicBool>,
    channels: usize,
    within: [[f32; 2]; TAPS],
    within_ends: u64,
    taken: u64,
}

pub enum Holds {
    Clip(Arc<Clip>),
    Poured(Poured),
}

pub struct Strand {
    holds: Holds,
    rate: u32,
    channels: usize,
    turns_at: u64,
    loops: bool,
    loop_from: u64,
    loop_to: u64,
    gain: f32,
    wanted: f32,
    by_a_frame: f32,
    there: f32,
    is_late: bool,
}

pub fn toward(was: f32, wanted: f32, by: f32) -> f32 {
    if was < wanted {
        (was + by).min(wanted)
    } else {
        (was - by).max(wanted)
    }
}

pub fn a_frame_of(seconds: f32) -> f32 {
    (1.0 / (seconds.max(0.0) * RATE as f32)).min(LEAST_FADE_A_FRAME)
}

impl Poured {
    pub const fn from_frame(
        from: u64,
        channels: usize,
        samples: Consumer<f32>,
        has_ended: Arc<AtomicBool>,
    ) -> Self {
        Self {
            samples,
            has_ended,
            channels,
            within: [[0.0; 2]; TAPS],
            within_ends: from,
            taken: from,
        }
    }

    fn read_until(&self) -> u64 {
        self.taken + (self.samples.slots() / self.channels) as u64
    }

    fn passes_over_what_is_before(&mut self, frame: u64) {
        let frames = frame.min(self.read_until()).saturating_sub(self.taken);

        if frames > 0
            && let Ok(passed) = self.samples.read_chunk(frames as usize * self.channels)
        {
            passed.commit_all();
            self.taken += frames;
        }
    }

    fn taken_at(&mut self, frame: u64) -> [f32; 2] {
        let mut taken = [0.0; 2];

        self.passes_over_what_is_before(frame);

        if self.taken == frame && self.read_until() > frame {
            for sample in taken.iter_mut().take(self.channels) {
                *sample = self.samples.pop().unwrap_or_default();
            }

            self.taken += 1;
        }

        taken
    }

    fn reaches(&mut self, frame: u64) {
        let ends = frame + AFTER;

        if ends > self.within_ends + TAPS as u64 {
            self.within_ends = ends - TAPS as u64;
        }

        while self.within_ends < ends {
            self.within.copy_within(1.., 0);
            self.within[TAPS - 1] = self.taken_at(self.within_ends);
            self.within_ends += 1;
        }
    }
}

fn summed(taps: &[f32; TAPS], frame: impl Fn(usize) -> [f32; 2]) -> [f32; 2] {
    let mut sum = [0.0; 2];

    for (tap, weight) in taps.iter().enumerate() {
        for (sample, sum) in frame(tap).iter().zip(&mut sum) {
            *sum += sample * weight;
        }
    }

    sum
}

impl Strand {
    pub const fn of(
        holds: Holds,
        (rate, channels): (u32, usize),
        flowing: FlowingPiece,
        gain: f32,
    ) -> Self {
        Self {
            holds,
            rate,
            channels,
            turns_at: flowing.turns_at,
            loops: flowing.loops,
            loop_from: flowing.loop_from,
            loop_to: flowing.loop_to,
            gain,
            wanted: gain,
            by_a_frame: LEAST_FADE_A_FRAME,
            there: 1.0,
            is_late: false,
        }
    }

    pub fn is_wanted(&mut self, wanted: f32, over: f32) {
        self.wanted = wanted;
        self.by_a_frame = (wanted - self.gain).abs() * a_frame_of(over);
    }

    pub const fn stands_at(&mut self, gain: f32) {
        self.gain = gain;
        self.wanted = gain;
    }

    pub fn is_heard(&self) -> bool {
        self.gain * self.there > INAUDIBLE
    }

    fn has_all_until(&self, place: Place, parts_of_a_second: u32) -> bool {
        let Holds::Poured(poured) = &self.holds else {
            return true;
        };
        let read_until = poured.read_until();
        let is_all = !self.loops && read_until >= self.turns_at;

        is_all || read_until >= place.whole + u64::from(self.rate / parts_of_a_second)
    }

    #[cfg(test)]
    pub fn is_a_second_ahead(&self, place: Place) -> bool {
        self.has_all_until(place, 1)
    }

    pub fn is_ready(&self, place: Place) -> bool {
        let is_heard = self.wanted > 0.0;

        let breaks_off = match &self.holds {
            Holds::Clip(_) => false,
            Holds::Poured(poured) => poured.has_ended.load(Ordering::Acquire),
        };

        !is_heard || breaks_off || self.has_all_until(place, PARTS_OF_A_SECOND_IT_IS_READY_WITH)
    }

    fn sample_of(&self, clip: &Clip, frame: i64) -> [f32; 2] {
        let Ok(frame) = u64::try_from(frame) else {
            return [0.0; 2];
        };
        let frame = if self.loops {
            if self.loop_to > self.loop_from && frame >= self.loop_to {
                self.loop_from + (frame - self.loop_to) % (self.loop_to - self.loop_from)
            } else {
                frame % self.turns_at
            }
        } else {
            frame
        };

        if frame >= clip.frames() as u64 {
            return [0.0; 2];
        }

        let mut sample = [0.0; 2];

        for (channel, sample) in sample.iter_mut().enumerate().take(self.channels) {
            *sample = clip.sample(frame as usize, channel);
        }

        sample
    }

    fn frame(&mut self, kernel: &Kernel, which: usize, place: Place) -> [f32; 2] {
        let is_as_it_is = place.is_on_a_frame() && self.rate <= RATE;
        let taps = (!is_as_it_is).then(|| kernel.taps(which, place.share()));

        if let Holds::Poured(poured) = &mut self.holds {
            poured.reaches(place.whole);

            return taps.map_or(poured.within[BEFORE], |taps| {
                summed(&taps, |tap| poured.within[tap])
            });
        }

        let Holds::Clip(clip) = &self.holds else {
            return [0.0; 2];
        };
        let at = place.whole as i64;

        taps.map_or_else(
            || self.sample_of(clip, at),
            |taps| {
                summed(&taps, |tap| {
                    self.sample_of(clip, at + tap as i64 - BEFORE as i64)
                })
            },
        )
    }

    fn passes_to(&mut self, place: Place) {
        if let Holds::Poured(poured) = &mut self.holds {
            poured.passes_over_what_is_before(place.whole.saturating_sub(BEFORE as u64));
        }
    }

    pub fn plays(&mut self, kernel: &Kernel, place: Place, into: &mut [Sum]) {
        self.is_late = !self.has_all_until(
            place,
            if self.is_late {
                PARTS_OF_A_SECOND_IT_IS_READY_WITH
            } else {
                PARTS_OF_A_SECOND_IT_IS_LATE_WITHIN
            },
        );

        let there = if self.is_late { 0.0 } else { 1.0 };
        let is_heard = self.gain.max(self.wanted) > 0.0 && self.there.max(there) > 0.0;

        if !is_heard {
            self.there = there;
            self.passes_to(place.after(into.len()));

            return;
        }

        let which = Kernel::which(place.step());
        let mut place = place;

        for sum in into {
            let sample = self.frame(kernel, which, place);

            self.gain = toward(self.gain, self.wanted, self.by_a_frame);
            self.there = toward(self.there, there, LEAST_FADE_A_FRAME);

            let loud = self.gain * self.there;

            if self.channels == 1 {
                sum.of_one += sample[0] * loud;
            } else {
                sum.of_two[0] += sample[0] * loud;
                sum.of_two[1] += sample[1] * loud;
            }

            place.goes_on();
        }
    }
}
