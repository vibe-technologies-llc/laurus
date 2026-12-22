use crate::{
    RATE,
    heard::{MOST_REFLECTIONS, Reflection},
    mixer::{Block, INAUDIBLE, SHARE_OF_A_FADE, follows},
    speakers::{Gains, MOST_SPEAKERS},
};

const REMEMBERED: usize = 1 << 15;
const LATEST: f32 = (REMEMBERED - 2 * Block::FRAMES) as f32;
const FARTHEST_GLIDED: f32 = RATE as f32 * 0.01;
const MOST_GLIDED_IN_A_BLOCK: f32 = 0.25 * Block::FRAMES as f32;
const SHARE_OF_A_GLIDE: f32 = 0.125;
const KEEPS_NUMBERS_NORMAL: f32 = 1e-18;

#[derive(Clone, Copy, Default)]
struct Tap {
    behind: f32,
    gains: Gains,
    follows: f32,
    held: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Aimed {
    pub reflection: Reflection,
    pub toward: Gains,
}

pub struct Echo {
    remembered: Box<[f32]>,
    written: usize,
    taps: [Tap; MOST_REFLECTIONS],
}

impl Tap {
    fn is_silent(&self) -> bool {
        self.gains.iter().all(|gain| *gain == 0.0)
    }
}

impl Echo {
    pub fn new() -> Self {
        Self {
            remembered: vec![KEEPS_NUMBERS_NORMAL; REMEMBERED].into_boxed_slice(),
            written: 0,
            taps: [Tap::default(); MOST_REFLECTIONS],
        }
    }

    pub fn forgets(&mut self) {
        self.written = 0;
        self.taps = [Tap::default(); MOST_REFLECTIONS];
    }

    pub fn blocks_to_ring_out(&self) -> u16 {
        self.taps
            .iter()
            .filter(|tap| !tap.is_silent())
            .map(|tap| (tap.behind / Block::FRAMES as f32) as u16 + 2)
            .max()
            .unwrap_or_default()
    }

    pub fn is_heard(&self) -> bool {
        self.taps.iter().any(|tap| !tap.is_silent())
    }

    pub fn hears(
        &mut self,
        sounds: &[f32; Block::FRAMES],
        aimed: &[Aimed; MOST_REFLECTIONS],
        speakers: usize,
        into: &mut Block,
    ) {
        let begins = self.written % REMEMBERED;

        for (remembered, sound) in self.remembered[begins..begins + Block::FRAMES]
            .iter_mut()
            .zip(sounds)
        {
            *remembered = sound + KEEPS_NUMBERS_NORMAL;
        }

        for (tap, aimed) in self.taps.iter_mut().zip(aimed) {
            tap.hears(&self.remembered, self.written, aimed, speakers, into);
        }

        self.written += Block::FRAMES;
    }
}

impl Tap {
    fn hears(
        &mut self,
        remembered: &[f32],
        written: usize,
        aimed: &Aimed,
        speakers: usize,
        into: &mut Block,
    ) {
        let Reflection {
            after,
            gain,
            highest,
            ..
        } = aimed.reflection;
        let behind_wanted = after * RATE as f32;

        let is_wanted = gain > INAUDIBLE && behind_wanted < LATEST;

        if self.is_silent() {
            if !is_wanted {
                return;
            }

            self.behind = behind_wanted;
            self.follows = follows(highest);
            self.held = 0.0;
        }

        let is_another = (behind_wanted - self.behind).abs() > FARTHEST_GLIDED;
        let wanted = if is_wanted && !is_another {
            aimed.toward.map(|toward| toward * gain)
        } else {
            Gains::default()
        };

        let glides_by = if is_wanted && !is_another {
            ((behind_wanted - self.behind) * SHARE_OF_A_GLIDE)
                .clamp(-MOST_GLIDED_IN_A_BLOCK, MOST_GLIDED_IN_A_BLOCK)
        } else {
            0.0
        };

        self.follows += (follows(highest) - self.follows) * SHARE_OF_A_FADE;

        let mut steps = Gains::default();

        for ((step, gain), wanted) in steps.iter_mut().zip(&self.gains).zip(&wanted) {
            *step = (wanted - gain) * SHARE_OF_A_FADE / Block::FRAMES as f32;
        }

        for (index, frame) in into.frames.iter_mut().enumerate() {
            let share_gone = index as f32 / Block::FRAMES as f32;
            let behind = self.behind + glides_by * share_gone;
            let heard = read(remembered, written + index, behind);

            self.held += (heard - self.held) * self.follows;

            for ((frame, gain), step) in frame
                .iter_mut()
                .zip(&mut self.gains)
                .zip(&steps)
                .take(speakers)
            {
                *gain += step;
                *frame += self.held * *gain;
            }
        }

        self.behind += glides_by;

        for speaker in 0..MOST_SPEAKERS {
            let is_over = wanted[speaker] == 0.0 && self.gains[speaker].abs() < INAUDIBLE;

            if is_over || speaker >= speakers {
                self.gains[speaker] = 0.0;
            }
        }
    }
}

fn read(remembered: &[f32], at: usize, behind: f32) -> f32 {
    let whole = behind.floor();
    let share = behind - whole;
    let whole = whole as usize;

    if whole >= at {
        return 0.0;
    }

    let newer = remembered[(at - whole) % REMEMBERED];
    let older = remembered[(at - whole - 1) % REMEMBERED];

    newer * (1.0 - share) + older * share
}

#[cfg(test)]
mod tests;
