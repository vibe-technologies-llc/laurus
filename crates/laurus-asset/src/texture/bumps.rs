#[cfg(test)]
mod tests;

use laurus_core::{Coding, span};
use rayon::prelude::*;

use super::{LEVELS_AT_ONCE, Level, Role, Texture, averaged, coded, held_in, texels_of_a_block};
use crate::{
    block,
    cells::{Cells, Tags},
    ktx2::Held,
    picture::Picture,
};

const STEPS_A_DOUBLING: f32 = 8.0;
const LEAST_FACTOR: f32 = 1.0 / 256.0;
const MOST_STRENGTH: f32 = 64.0;
const LEAST_THEY_STAND_OUT: f32 = 1e-3;
const LEAST_LOST_THAT_IS_NO_ROUNDING: f32 = 1e-6;
const LEAST_LEFT_OF_A_NORMAL: f32 = 1e-3;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
struct Steps(i8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FinishTimes {
    Roughness(f32),
    Gloss(f32),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
enum Finish {
    Roughness(Steps),
    Gloss(Steps),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bumps {
    strength: Steps,
    finish: Finish,
}

#[derive(Clone, Copy, Debug)]
pub struct Over<'a> {
    pub relief: &'a [u8],
    pub bumps: Bumps,
}

enum Averaged {
    NotYet(Picture),
    To(Level),
}

pub(super) struct Leans {
    averaged: Averaged,
    bumps: Bumps,
    channel: usize,
}

impl Steps {
    fn nearest(factor: f32) -> Self {
        Self((factor.log2() * STEPS_A_DOUBLING).round() as i8)
    }

    fn factor(self) -> f32 {
        (f32::from(self.0) / STEPS_A_DOUBLING).exp2()
    }

    const fn byte(self) -> u8 {
        self.0.to_le_bytes()[0]
    }
}

impl Bumps {
    pub fn that_stand_out(strength: f32, finish: FinishTimes) -> Option<Self> {
        let strength = strength.abs();
        let (FinishTimes::Roughness(factor) | FinishTimes::Gloss(factor)) = finish;

        if !(strength >= LEAST_FACTOR && factor >= LEAST_FACTOR) {
            return None;
        }

        let factor = Steps::nearest(factor.min(1.0));

        Some(Self {
            strength: Steps::nearest(strength.min(MOST_STRENGTH)),
            finish: match finish {
                FinishTimes::Roughness(_) => Finish::Roughness(factor),
                FinishTimes::Gloss(_) => Finish::Gloss(factor),
            },
        })
    }

    pub(crate) const fn tag(self) -> [u8; 3] {
        let (kind, factor) = match self.finish {
            Finish::Roughness(factor) => (0, factor),
            Finish::Gloss(factor) => (1, factor),
        };

        [kind, self.strength.byte(), factor.byte()]
    }

    const fn channel_of(self, coding: Coding) -> Option<usize> {
        match (self.finish, coding) {
            (Finish::Roughness(_), Coding::TwoChannelBlocks) => Some(0),

            (
                Finish::Roughness(_),
                Coding::FourBytes | Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks,
            ) => Some(1),

            (
                Finish::Gloss(_),
                Coding::FourBytes
                | Coding::FourCurvedBytes
                | Coding::FourChannelBlocks
                | Coding::FourCurvedChannelBlocks,
            ) => Some(3),

            _ => None,
        }
    }

    fn widened(self, held: u8, left: f32) -> u8 {
        let held = f32::from(held) / 255.0;

        let roughness = match self.finish {
            Finish::Roughness(factor) => held * factor.factor(),
            Finish::Gloss(factor) => 1.0 - held * factor.factor(),
        };

        let left = left.max(LEAST_LEFT_OF_A_NORMAL);
        let spread = 2.0 * (1.0 - left) / left;
        let widened = (roughness.powi(4) + spread).min(1.0).powf(0.25);

        let held = match self.finish {
            Finish::Roughness(factor) => widened / factor.factor(),
            Finish::Gloss(factor) => (1.0 - widened) / factor.factor(),
        };

        (held.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    fn widen(self, pixels: &mut [[u8; 4]], channel: usize, left: &[f32]) {
        pixels
            .par_iter_mut()
            .with_min_len(LEVELS_AT_ONCE)
            .zip(left)
            .filter(|(_, left)| 1.0 - **left > LEAST_LOST_THAT_IS_NO_ROUNDING)
            .for_each(|(pixel, left)| pixel[channel] = self.widened(pixel[channel], *left));
    }
}

fn leant(Picture { width, pixels, .. }: &Picture, strength: f32, (x, y): (u32, u32)) -> [f32; 4] {
    let [across, up, out, _] =
        pixels[y as usize * *width as usize + x as usize].map(|part| f32::from(part) / 127.5 - 1.0);

    let times = strength
        / (across * across + up * up + out * out)
            .sqrt()
            .max(f32::MIN_POSITIVE);
    let (across, up) = (across * times, up * times);

    let flat = across * across + up * up;

    let out = (1.0 - flat).max(0.0).sqrt().max(LEAST_THEY_STAND_OUT);
    let length = (flat + out * out).sqrt();

    [across / length, up / length, out / length, 1.0]
}

impl Leans {
    pub(super) fn of(over: Over<'_>, coding: Coding) -> Option<Self> {
        Some(Self {
            channel: over.bumps.channel_of(coding)?,
            averaged: Averaged::NotYet(over.relief_drawn()?),
            bumps: over.bumps,
        })
    }

    fn size(&self) -> (u32, u32) {
        match &self.averaged {
            Averaged::NotYet(relief) => (relief.width, relief.height),
            Averaged::To(level) => (level.width, level.height),
        }
    }

    fn averaged_to(&self, to: (u32, u32)) -> Level {
        let from = self.size();

        match &self.averaged {
            Averaged::To(level) => averaged(from, to, false, |x, y| level.at(x, y)),

            Averaged::NotYet(relief) => {
                let strength = self.bumps.strength.factor();

                averaged(from, to, false, |x, y| leant(relief, strength, (x, y)))
            }
        }
    }

    fn left_of_each(&mut self, (width, height): (u32, u32)) -> Vec<f32> {
        let _averages = span("average what leans");

        while let from = self.size()
            && let half = Coding::level_of(from.0, from.1, 1)
            && half != from
            && half.0 >= width
            && half.1 >= height
        {
            self.averaged = Averaged::To(self.averaged_to(half));
        }

        let between;
        let level = match &self.averaged {
            Averaged::To(level) if self.size() == (width, height) => level,

            _ => {
                between = self.averaged_to((width, height));

                &between
            }
        };

        level
            .texels
            .par_iter()
            .with_min_len(LEVELS_AT_ONCE)
            .map(|[across, up, out, _]| (across * across + up * up + out * out).sqrt())
            .collect()
    }

    pub(super) fn widen(&mut self, pixels: &mut [[u8; 4]], size: (u32, u32)) {
        let left = self.left_of_each(size);

        self.bumps.widen(pixels, self.channel, &left);
    }
}

impl Over<'_> {
    fn relief_drawn(&self) -> Option<Picture> {
        match held_in(self.relief, Cells::Whole, Tags::PassedOver).ok()? {
            Held::Blocks(texture) => texture.unfolded_for(Role::Normal),
            Held::Picture(picture) => Some(picture),
        }
        .map(|drawn| drawn.picture)
    }
}

impl Texture {
    pub(super) fn widen_in_blocks(&mut self, over: Over<'_>) {
        let Some(mut leans) = Leans::of(over, self.coding) else {
            return;
        };

        for level in 1..self.levels.len() {
            let Some(Picture {
                width,
                height,
                pixels: before,
            }) = self.pixels_of(level)
            else {
                return;
            };

            let mut after = before.clone();

            leans.widen(&mut after, (width, height));

            let coding = self.coding;
            let (blocks, _) = self.levels[level].as_chunks_mut::<{ block::BYTES }>();

            blocks.par_iter_mut().enumerate().for_each(|(at, block)| {
                let of = |pixels| texels_of_a_block((width, height), pixels, at as u32);
                let texels = of(&after);

                if texels != of(&before) {
                    *block = coded(coding, &texels);
                }
            });
        }
    }
}
