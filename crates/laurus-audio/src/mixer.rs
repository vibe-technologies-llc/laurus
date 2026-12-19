use std::{f32::consts::TAU, sync::Arc};

use rtrb::{Consumer, Producer};

use crate::{
    MOST_VOICES, RATE,
    clip::Clip,
    desk::{Finished, Order},
    heard::Heard,
    kernel::{BEFORE, Kernel, TAPS},
    limiter::Limiter,
    speakers::{Gains, MOST_SPEAKERS, Speakers},
};

const FADES_OVER: f32 = 0.012;
const INAUDIBLE: f32 = 1e-5;
const HIGHEST: f32 = RATE as f32 * 0.45;

#[derive(Clone, Copy)]
pub struct Block {
    pub frames: [[f32; MOST_SPEAKERS]; Self::FRAMES],
}

#[derive(Clone, Copy, Default)]
struct Dulled {
    once: f32,
    twice: f32,
}

struct Voice {
    turn: u32,
    clip: Arc<Clip>,
    at: f64,
    loops: bool,
    heard: Heard,
    gains: [Gains; 2],
    step: f64,
    follows: f32,
    dulled: [Dulled; 2],
    is_leaving: bool,
    is_done: bool,
}

pub struct Mixer {
    orders: Consumer<Order>,
    finished: Producer<Finished>,
    voices: [Option<Voice>; MOST_VOICES],
    kernel: Kernel,
    limiter: Limiter,
    speakers: Speakers,
    now: Block,
    given: usize,
}

impl Block {
    pub const FRAMES: usize = 64;
    pub const SILENT: Self = Self {
        frames: [[0.0; MOST_SPEAKERS]; Self::FRAMES],
    };
}

fn follows(highest: f32) -> f32 {
    1.0 - (-TAU * highest.clamp(20.0, HIGHEST) / RATE as f32).exp()
}

impl Dulled {
    fn pass(&mut self, sample: f32, follows: f32) -> f32 {
        self.once += (sample - self.once) * follows;
        self.twice += (self.once - self.twice) * follows;
        self.twice
    }
}

impl Voice {
    fn begun(turn: u32, clip: Arc<Clip>, from: f64, loops: bool, heard: Heard) -> Self {
        Self {
            turn,
            at: from.max(0.0),
            loops,
            heard,
            gains: [Gains::default(); 2],
            step: heard.step(clip.rate()),
            follows: follows(heard.highest),
            dulled: [Dulled::default(); 2],
            is_leaving: false,
            is_done: false,
            clip,
        }
    }

    fn wanted(&self, speakers: &Speakers) -> [Gains; 2] {
        if self.is_leaving {
            return [Gains::default(); 2];
        }

        let channels = self.clip.channels();

        let gains = if self.heard.is_everywhere {
            speakers.plain(channels)
        } else {
            let toward = speakers.toward(self.heard.toward, self.heard.spread);

            [toward.map(|gain| gain / channels as f32); 2]
        };

        gains.map(|gains| gains.map(|gain| gain * self.heard.gain))
    }

    fn frame(&self, kernel: &Kernel, which: usize) -> [f32; 2] {
        let whole = self.at.floor();
        let share = (self.at - whole) as f32;
        let frames = self.clip.frames();
        let first = whole as i64 - BEFORE as i64;
        let taps = kernel.taps(which, share);
        let mut sum = [0.0; 2];

        for (tap, weight) in taps.iter().enumerate().take(TAPS) {
            let frame = first + tap as i64;
            let frame = if self.loops {
                frame.rem_euclid(frames as i64) as usize
            } else if (0..frames as i64).contains(&frame) {
                frame as usize
            } else {
                continue;
            };

            for (channel, sum) in sum.iter_mut().enumerate().take(self.clip.channels()) {
                *sum += self.clip.sample(frame, channel) * weight;
            }
        }

        sum
    }

    fn mixed(&mut self, kernel: &Kernel, speakers: &Speakers, into: &mut Block) {
        let share = (Block::FRAMES as f32 / (FADES_OVER * RATE as f32)).min(1.0);
        let wanted = self.wanted(speakers);
        let channels = self.clip.channels();
        let frames = self.clip.frames() as f64;
        let mut steps = [Gains::default(); 2];
        let mut loudest = 0.0_f32;

        for channel in 0..channels {
            for speaker in 0..speakers.count() {
                let step = (wanted[channel][speaker] - self.gains[channel][speaker]) * share;

                steps[channel][speaker] = step / Block::FRAMES as f32;
                loudest = loudest
                    .max(self.gains[channel][speaker].abs())
                    .max(wanted[channel][speaker].abs());
            }
        }

        let step_wanted = self.heard.step(self.clip.rate());
        let follows_wanted = follows(self.heard.highest);

        self.step += (step_wanted - self.step) * f64::from(share);
        self.follows += (follows_wanted - self.follows) * share;

        let which = Kernel::which(self.step);

        for frame in &mut into.frames {
            if loudest > INAUDIBLE {
                let sample = self.frame(kernel, which);

                for channel in 0..channels {
                    let sample = self.dulled[channel].pass(sample[channel], self.follows);

                    for (speaker, heard) in frame.iter_mut().enumerate().take(speakers.count()) {
                        self.gains[channel][speaker] += steps[channel][speaker];
                        *heard += sample * self.gains[channel][speaker];
                    }
                }
            }

            self.at += self.step;

            if self.at >= frames {
                if self.loops {
                    self.at %= frames;
                } else if self.at >= frames + TAPS as f64 {
                    self.is_done = true;

                    return;
                }
            }
        }

        if self.is_leaving && loudest <= INAUDIBLE {
            self.is_done = true;
        }
    }
}

impl Mixer {
    pub(crate) fn new(orders: Consumer<Order>, finished: Producer<Finished>) -> Self {
        Self {
            orders,
            finished,
            voices: [const { None }; MOST_VOICES],
            kernel: Kernel::new(),
            limiter: Limiter::new(),
            speakers: Speakers::default(),
            now: Block::SILENT,
            given: Block::FRAMES,
        }
    }

    pub fn sits_before(&mut self, speakers: Speakers) {
        self.speakers = speakers;
    }

    fn obeys(&mut self) {
        while let Ok(order) = self.orders.pop() {
            match order {
                Order::Begin {
                    slot,
                    turn,
                    clip,
                    from,
                    loops,
                    heard,
                } => self.voices[slot] = Some(Voice::begun(turn, clip, from, loops, heard)),

                Order::Hear { slot, turn, heard } => {
                    if let Some(voice) = self.voice(slot, turn) {
                        voice.heard = heard;
                    }
                }

                Order::Leave { slot, turn } => {
                    if let Some(voice) = self.voice(slot, turn) {
                        voice.is_leaving = true;
                    }
                }
            }
        }
    }

    fn voice(&mut self, slot: usize, turn: u32) -> Option<&mut Voice> {
        self.voices[slot]
            .as_mut()
            .filter(|voice| voice.turn == turn)
    }

    fn mix(&mut self) {
        let mut block = Block::SILENT;

        self.obeys();

        for (slot, held) in self.voices.iter_mut().enumerate() {
            if let Some(voice) = held {
                if !voice.is_done {
                    voice.mixed(&self.kernel, &self.speakers, &mut block);
                }

                if voice.is_done && !self.finished.is_full() {
                    let gone = held.take().map(|voice| Finished {
                        slot,
                        turn: voice.turn,
                        clip: voice.clip,
                    });

                    if let Some(gone) = gone {
                        self.finished.push(gone).ok();
                    }
                }
            }
        }

        self.limiter.limited(&block, &mut self.now);
    }

    pub fn fill(&mut self, into: &mut [f32]) {
        let count = self.speakers.count();

        for frame in into.chunks_mut(count) {
            if self.given == Block::FRAMES {
                self.mix();
                self.given = 0;
            }

            frame.copy_from_slice(&self.now.frames[self.given][..frame.len()]);
            self.given += 1;
        }
    }

    pub const fn bytes_of_a_frame(&self) -> usize {
        self.speakers.count() * size_of::<f32>()
    }

    pub fn fill_bytes(&mut self, into: &mut [u8]) -> usize {
        let stride = self.bytes_of_a_frame();
        let mut frames = 0;

        for frame in into.chunks_exact_mut(stride) {
            let mut samples = [0.0; MOST_SPEAKERS];

            let samples = &mut samples[..self.speakers.count()];

            self.fill(samples);

            for (bytes, sample) in frame.as_chunks_mut().0.iter_mut().zip(samples) {
                *bytes = sample.to_ne_bytes();
            }

            frames += 1;
        }

        frames
    }
}

#[cfg(test)]
mod tests;
