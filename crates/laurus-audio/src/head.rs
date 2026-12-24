use std::{
    array,
    f32::consts::{FRAC_1_SQRT_2, PI},
};

use glam::{FloatExt, Vec3};

use crate::{
    RATE,
    heard::{CLOSEST, SOUND_GOES, SOUND_GOES_IN_WATER},
    kernel::{BEFORE, Kernel, TAPS},
    mixer::Block,
    section::{Abreast, Passed, Section},
};

const FRAMES: f32 = RATE as f32;
const HALF_A_HEAD: f32 = 0.0875;
const FRAMES_OVER_HALF_A_HEAD: f32 = HALF_A_HEAD / SOUND_GOES as f32 * FRAMES;
const FRAMES_A_METRE_IN_WATER: f32 = FRAMES / SOUND_GOES_IN_WATER as f32;
const SOONEST: usize = TAPS - BEFORE;
const LATEST: usize = 48;
const FARTHER_IS_ALL_THE_SAME: f32 = 50.0;

const HIGHS_FROM_AHEAD: f32 = 0.756_43;
const HEARD_IN_THE_SHADE: f32 = 0.1;
const DARKEST_AT: f32 = 150.0 / 180.0;

const NOTCH_ALL_AROUND: f32 = 3.6;
const DEEPER_AHEAD: f32 = 2.4;
const SHALLOWER_ABOVE: f32 = 3.6;
const NOTCH_OF_THE_LEVEL: f32 = 7500.0;
const NOTCH_RISES_BY: f32 = 0.5;
const NOTCH_IS_NARROW_BY: f32 = 3.0;

const CREST_FROM_ABOVE: f32 = 5.0;
const CREST_IS_AT: f32 = 8000.0;
const CREST_IS_NARROW_BY: f32 = 1.5;

const SHADE_OF_THE_OUTER_EAR: f32 = 7.0;
const SHADE_OF_THE_BODY: f32 = 5.0;
const SHADES_ABOVE: f32 = 4000.0;

const SHOULDER_GIVES_BACK: f32 = 0.3;
const SHOULDER_ANSWERS_AFTER: f32 = 0.0005 * FRAMES;
const SHOULDER_ANSWERS_WITHIN: usize = 48;

const EARS: [f32; 2] = [-1.0, 1.0];
const LANES: usize = 2 * EARS.len();
const AS_IT_IS_TO_BE: usize = EARS.len();
const SECTIONS: usize = 4;
const BLOCKS_TO_TURN: u8 = 8;
const REMEMBERED: usize = 128;
const KEEPS_NUMBERS_NORMAL: f32 = 1e-18;

const _: () = assert!(LATEST + SHOULDER_ANSWERS_WITHIN + BEFORE <= REMEMBERED);

pub const BLOCKS_TO_RING_OUT: u16 = (REMEMBERED / Block::FRAMES) as u16 + 1;

type Lanes = [f32; LANES];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Posed {
    pub toward: Vec3,
    pub away: f32,
    pub spread: f32,
    pub under_water: f32,
}

#[derive(Clone, Copy)]
struct Ear {
    waits: usize,
    taps: [f32; TAPS],
    gain: f32,
    shoulder_waits: usize,
    shoulder: f32,
    sections: [Section; SECTIONS],
}

pub struct Head {
    posed: Option<Posed>,
    ears: [Ear; LANES],
    sections: [Abreast<LANES>; SECTIONS],
    turns_for: u8,
    remembered: [f32; REMEMBERED + Block::FRAMES],
    passed: [Passed<LANES>; SECTIONS + 1],
}

fn path_to_an_ear(aside: f32, away: f32) -> f32 {
    let around = aside.acos();
    let grazes_at = (HALF_A_HEAD / away).acos();

    if around <= grazes_at {
        (away * away + HALF_A_HEAD * HALF_A_HEAD - 2.0 * away * HALF_A_HEAD * aside).sqrt()
    } else {
        (away * away - HALF_A_HEAD * HALF_A_HEAD).sqrt() + HALF_A_HEAD * (around - grazes_at)
    }
}

fn path_through_the_water(aside: f32, away: f32) -> f32 {
    (away * away + HALF_A_HEAD * HALF_A_HEAD - 2.0 * away * HALF_A_HEAD * aside).sqrt()
}

fn highs_past_the_head(aside: f32) -> f32 {
    let around = aside.acos() / PI;
    let least = HEARD_IN_THE_SHADE / 2.0;

    1.0 + least + (1.0 - least) * (around / DARKEST_AT * PI).cos()
}

impl Ear {
    const DEAF: Self = Self {
        waits: SOONEST,
        taps: [0.0; TAPS],
        gain: 0.0,
        shoulder_waits: 0,
        shoulder: 0.0,
        sections: [Section::PLAIN; SECTIONS],
    };

    fn of(side: f32, posed: &Posed, kernel: &Kernel) -> Self {
        let under_water = posed.under_water.clamp(0.0, 1.0);
        let shades = 1.0 - under_water;
        let sure = 1.0 - posed.spread.clamp(0.0, 1.0);
        let away = posed.away.clamp(CLOSEST, FARTHER_IS_ALL_THE_SAME);
        let direction = posed.toward * sure;
        let aside = (direction.x * side).clamp(-1.0, 1.0);
        let (above, below) = (direction.y.max(0.0), (-direction.y).max(0.0));
        let (ahead, behind) = (-direction.z, direction.z.max(0.0));

        let path = path_to_an_ear(aside, away);
        let in_water = path_through_the_water(aside, away);

        let further = ((path - away) / HALF_A_HEAD * FRAMES_OVER_HALF_A_HEAD)
            .lerp((in_water - away) * FRAMES_A_METRE_IN_WATER, under_water);
        let waits = SOONEST as f32 + FRAMES_OVER_HALF_A_HEAD + further;
        let whole = waits.ceil();

        let notch =
            (NOTCH_ALL_AROUND * sure + DEEPER_AHEAD * ahead - SHALLOWER_ABOVE * above) * shades;
        let notch_at = NOTCH_OF_THE_LEVEL * (NOTCH_RISES_BY * direction.y).exp2();
        let shade = (SHADE_OF_THE_OUTER_EAR * behind + SHADE_OF_THE_BODY * below) * shades;
        let shoulder_waits = SHOULDER_ANSWERS_AFTER * (1.0 + direction.y);

        Self {
            waits: (whole as usize).clamp(SOONEST, LATEST),
            taps: kernel.taps(0, whole - waits),
            gain: away / path.lerp(in_water, under_water),
            shoulder_waits: (shoulder_waits as usize).min(SHOULDER_ANSWERS_WITHIN),
            shoulder: SHOULDER_GIVES_BACK * above * shades,
            sections: [
                Section::leaning(
                    2.0 * SOUND_GOES as f32 / HALF_A_HEAD,
                    highs_past_the_head(aside).lerp(HIGHS_FROM_AHEAD, under_water),
                    HIGHS_FROM_AHEAD,
                ),
                Section::bell(notch_at, NOTCH_IS_NARROW_BY, -notch.max(0.0)),
                Section::bell(
                    CREST_IS_AT,
                    CREST_IS_NARROW_BY,
                    CREST_FROM_ABOVE * above * shades,
                ),
                Section::shelf_above(SHADES_ABOVE, -shade),
            ],
        }
    }

    fn hears(&self, remembered: &[f32; REMEMBERED + Block::FRAMES]) -> [f32; Block::FRAMES] {
        let mut heard = [0.0; Block::FRAMES];
        let first = REMEMBERED - self.waits - BEFORE;

        let mut adds = |from: usize, weight: f32| {
            for (heard, sample) in heard.iter_mut().zip(&remembered[from..]) {
                *heard += sample * weight;
            }
        };

        for (tap, weight) in self.taps.iter().enumerate() {
            adds(first + tap, weight * self.gain);
        }

        if self.shoulder > 0.0 {
            adds(
                REMEMBERED - self.waits - self.shoulder_waits,
                self.shoulder * self.gain,
            );
        }

        heard
    }
}

impl Head {
    pub const fn new() -> Self {
        Self {
            posed: None,
            ears: [Ear::DEAF; LANES],
            sections: [Abreast::PLAIN; SECTIONS],
            turns_for: 0,
            remembered: [0.0; REMEMBERED + Block::FRAMES],
            passed: [Passed::NOTHING; SECTIONS + 1],
        }
    }

    pub const fn forgets(&mut self) {
        *self = Self::new();
    }

    fn turns(&mut self, posed: &Posed, kernel: &Kernel) {
        if self.turns_for > 0 || self.posed.as_ref() == Some(posed) {
            return;
        }

        let ears = EARS.map(|side| Ear::of(side, posed, kernel));

        if self.posed.is_some() {
            self.ears.copy_within(AS_IT_IS_TO_BE.., 0);
            self.turns_for = BLOCKS_TO_TURN;

            for passed in &mut self.passed {
                passed.once.copy_within(AS_IT_IS_TO_BE.., 0);
                passed.twice.copy_within(AS_IT_IS_TO_BE.., 0);
            }
        } else {
            self.ears[..AS_IT_IS_TO_BE].copy_from_slice(&ears);
        }

        self.ears[AS_IT_IS_TO_BE..].copy_from_slice(&ears);
        self.posed = Some(*posed);
        self.sections = array::from_fn(|section| {
            Abreast::of(array::from_fn(|lane| self.ears[lane].sections[section]))
        });
    }

    pub fn hears(
        &mut self,
        sounds: &[f32; Block::FRAMES],
        posed: &Posed,
        kernel: &Kernel,
    ) -> [[f32; 2]; Block::FRAMES] {
        self.turns(posed, kernel);

        self.remembered.copy_within(Block::FRAMES.., 0);

        for (remembered, sound) in self.remembered[REMEMBERED..].iter_mut().zip(sounds) {
            *remembered = sound + KEEPS_NUMBERS_NORMAL;
        }

        let arrives = self.ears.each_ref().map(|ear| ear.hears(&self.remembered));
        let whole = f32::from(BLOCKS_TO_TURN) * Block::FRAMES as f32;
        let still_to_turn = f32::from(self.turns_for) * Block::FRAMES as f32;

        let heard = array::from_fn(|frame| {
            let mut now: Lanes = array::from_fn(|lane| arrives[lane][frame]);

            for (index, section) in self.sections.iter().enumerate() {
                let goes = section.pass(now, &self.passed[index], &self.passed[index + 1]);

                self.passed[index].takes(now);
                now = goes;
            }

            self.passed[SECTIONS].takes(now);

            let as_it_was = (still_to_turn - frame as f32).max(0.0) / whole;

            array::from_fn(|ear| {
                let to_be = now[AS_IT_IS_TO_BE + ear];

                (to_be + (now[ear] - to_be) * as_it_was) * FRAC_1_SQRT_2
            })
        });

        self.turns_for = self.turns_for.saturating_sub(1);

        heard
    }
}

#[cfg(test)]
mod tests;
