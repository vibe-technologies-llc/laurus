use std::f32::consts::TAU;

use crate::{
    RATE,
    heard::{Bands, Echoes, MOST_REFLECTIONS},
    mixer::Block,
    speakers::{Gains, MOST_SPEAKERS},
};

const LINES: usize = 16;
const LENGTHS: [usize; LINES] = [
    1031, 1171, 1291, 1427, 1543, 1663, 1777, 1913, 2053, 2179, 2311, 2459, 2593, 2719, 2861, 3001,
];
const LOWS_UP_TO: f32 = 250.0;
const HIGHS_FROM: f32 = 4000.0;
const SHORTEST_RING: f32 = 0.05;
const LONGEST_RING: f32 = 30.0;
const LATEST_REFLECTION: usize = 1 << 15;
const BEFORE_THE_ROOM_RINGS: f32 = 0.02;
const KEEPS_NUMBERS_NORMAL: f32 = 1e-18;
const SETTLES_OVER_BLOCKS: f32 = 8.0;
const CLOSE_ENOUGH: f32 = 1e-6;
const ROW_FED: usize = 5;
const MOST_FED: f32 = 1e4;
const ROW_HEARD: usize = 1;

#[derive(Clone, Copy, Default)]
struct OnePole {
    held: f32,
}

#[derive(Clone, Copy, Default)]
struct Kept {
    low: f32,
    mid: f32,
    high: f32,
    fed: f32,
}

struct Line {
    samples: Box<[f32]>,
    at: usize,
    lows: OnePole,
    below_the_highs: OnePole,
    kept: Kept,
}

#[derive(Clone, Copy, Default)]
struct Tap {
    after: f32,
    gain: f32,
}

pub struct Reverb {
    lines: Box<[Line]>,
    before: Box<[f32]>,
    written: usize,
    wanted: [Kept; LINES],
    taps: [Tap; MOST_REFLECTIONS],
    wanted_taps: [Tap; MOST_REFLECTIONS],
    is_quiet: bool,
    lows: f32,
    below_the_highs: f32,
}

fn follows(hertz: f32) -> f32 {
    1.0 - (-TAU * hertz / RATE as f32).exp()
}

fn settled(now: f32, wanted: f32, share: f32) -> f32 {
    let next = now + (wanted - now) * share;

    if (wanted - next).abs() < CLOSE_ENOUGH {
        wanted
    } else {
        next
    }
}

fn kept_over(length: usize, rings_for: f32) -> f32 {
    if rings_for <= 0.0 {
        return 0.0;
    }

    let rings_for = rings_for.clamp(SHORTEST_RING, LONGEST_RING);

    10.0_f32.powf(-3.0 * length as f32 / (rings_for * RATE as f32))
}

impl OnePole {
    fn pass(&mut self, sample: f32, follows: f32) -> f32 {
        self.held += (sample - self.held) * follows;
        self.held
    }
}

impl Kept {
    fn over(length: usize, rings_for: Bands) -> Self {
        let mid = kept_over(length, rings_for.mid);

        Self {
            low: kept_over(length, rings_for.low),
            mid,
            high: kept_over(length, rings_for.high),
            fed: if mid > 0.0 {
                ((1.0 - mid * mid).max(0.0).sqrt() / mid).min(MOST_FED)
            } else {
                0.0
            },
        }
    }

    fn towards(&mut self, wanted: &Self, share: f32) {
        self.low = settled(self.low, wanted.low, share);
        self.mid = settled(self.mid, wanted.mid, share);
        self.high = settled(self.high, wanted.high, share);
        self.fed = settled(self.fed, wanted.fed, share);
    }

    fn is_silent(&self) -> bool {
        self.low == 0.0 && self.mid == 0.0 && self.high == 0.0
    }
}

impl Line {
    fn of(length: usize) -> Self {
        Self {
            samples: vec![0.0; length].into_boxed_slice(),
            at: 0,
            lows: OnePole::default(),
            below_the_highs: OnePole::default(),
            kept: Kept::default(),
        }
    }

    fn oldest(&self) -> f32 {
        self.samples[self.at]
    }

    fn absorbed(&mut self, sample: f32, lows: f32, below_the_highs: f32) -> f32 {
        let low = self.lows.pass(sample, lows);
        let below_high = self.below_the_highs.pass(sample, below_the_highs);

        low * self.kept.low
            + (below_high - low) * self.kept.mid
            + (sample - below_high) * self.kept.high
    }

    fn write(&mut self, sample: f32) {
        self.samples[self.at] = sample + KEEPS_NUMBERS_NORMAL;
        self.at = (self.at + 1) % self.samples.len();
    }
}

const fn sign(row: usize, line: usize) -> f32 {
    if (row & line).count_ones().is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

impl Reverb {
    pub fn new() -> Self {
        Self {
            lines: LENGTHS.iter().map(|length| Line::of(*length)).collect(),
            before: vec![0.0; LATEST_REFLECTION].into_boxed_slice(),
            written: 0,
            wanted: [Kept::default(); LINES],
            taps: [Tap::default(); MOST_REFLECTIONS],
            wanted_taps: [Tap::default(); MOST_REFLECTIONS],
            is_quiet: true,
            lows: follows(LOWS_UP_TO),
            below_the_highs: follows(HIGHS_FROM),
        }
    }

    pub fn rings_as(&mut self, echoes: &Echoes) {
        for (wanted, length) in self.wanted.iter_mut().zip(LENGTHS) {
            *wanted = Kept::over(length, echoes.rings_for);
        }

        let latest = (LATEST_REFLECTION - 2) as f32 / RATE as f32;

        for (wanted, reflection) in self.wanted_taps.iter_mut().zip(&echoes.reflections) {
            *wanted = Tap {
                after: reflection.after.clamp(0.0, latest),
                gain: if reflection.gain.is_finite() {
                    reflection.gain.max(0.0)
                } else {
                    0.0
                },
            };
        }
    }

    fn settles(&mut self) {
        let share = 1.0 / SETTLES_OVER_BLOCKS;

        for (line, wanted) in self.lines.iter_mut().zip(&self.wanted) {
            line.kept.towards(wanted, share);
        }

        for (tap, wanted) in self.taps.iter_mut().zip(&self.wanted_taps) {
            if tap.gain == 0.0 {
                tap.after = wanted.after;
            }

            tap.after = settled(tap.after, wanted.after, share);
            tap.gain = settled(tap.gain, wanted.gain, share);
        }
    }

    fn rings_out(&self, sent: &[f32; Block::FRAMES]) -> bool {
        let is_silent = self.lines.iter().all(|line| line.kept.is_silent())
            && self.wanted.iter().all(Kept::is_silent)
            && self
                .taps
                .iter()
                .chain(&self.wanted_taps)
                .all(|tap| tap.gain == 0.0);

        !(is_silent && sent.iter().all(|sample| *sample == 0.0))
    }

    fn reflected(&self, after: f32) -> f32 {
        let behind = after * RATE as f32 + 1.0;
        let whole = behind.floor();

        let share = behind - whole;
        let length = self.before.len();
        let newer = (self.written + length - whole as usize) % length;

        let older = (newer + length - 1) % length;

        self.before[newer] * (1.0 - share) + self.before[older] * share
    }

    pub fn mixed(
        &mut self,
        sent: &[f32; Block::FRAMES],
        diffused_to: &[usize],
        reflected_to: &[Gains; MOST_REFLECTIONS],
        into: &mut Block,
    ) {
        self.settles();

        if !self.rings_out(sent) {
            if !self.is_quiet {
                self.lines
                    .iter_mut()
                    .for_each(|line| line.samples.fill(0.0));
                self.before.fill(0.0);
                self.is_quiet = true;
            }

            return;
        }

        self.is_quiet = false;

        let spread: [f32; MOST_SPEAKERS + 1] =
            std::array::from_fn(|speakers| (speakers as f32 / LINES as f32).sqrt());
        let length = self.before.len();
        let room_after = BEFORE_THE_ROOM_RINGS;

        for (frame, sample) in into.frames.iter_mut().zip(sent) {
            self.before[self.written] = *sample;
            self.written = (self.written + 1) % length;

            for (tap, gains) in self.taps.iter().zip(reflected_to) {
                if tap.gain == 0.0 {
                    continue;
                }

                let reflected = self.reflected(tap.after) * tap.gain;

                for (heard, gain) in frame.iter_mut().zip(gains) {
                    *heard += reflected * gain;
                }
            }

            let entering = self.reflected(room_after);
            let mut out = [0.0; LINES];

            for (out, line) in out.iter_mut().zip(self.lines.iter_mut()) {
                let oldest = line.oldest();

                *out = line.absorbed(oldest, self.lows, self.below_the_highs);
            }

            let mixed = out.iter().sum::<f32>() * 2.0 / LINES as f32;

            for (index, (out, line)) in out.iter().zip(self.lines.iter_mut()).enumerate() {
                line.write(out - mixed + entering * sign(ROW_FED, index) * line.kept.fed);
            }

            for (row, speaker) in diffused_to.iter().enumerate().take(MOST_SPEAKERS) {
                let heard: f32 = out
                    .iter()
                    .enumerate()
                    .skip(row)
                    .step_by(diffused_to.len())
                    .map(|(index, out)| out * sign(ROW_HEARD, index / diffused_to.len()))
                    .sum();

                frame[*speaker] += heard * spread[diffused_to.len()];
            }
        }
    }
}

#[cfg(test)]
mod tests;
