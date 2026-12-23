mod spectrum;
mod speech_sounds;
#[cfg(test)]
mod synthesised;
#[cfg(test)]
mod tests;

use std::{
    fmt,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

use self::{
    spectrum::{Listener, Spread},
    speech_sounds::shaped_as,
};
use crate::{desk::Piece, error::Result, flow::Reel};

const MOMENTS_A_SECOND: usize = 100;
const MOMENTS_OF_A_SECTION: usize = 20 * MOMENTS_A_SECOND;
const MOST_SECTIONS: usize = 24 * 60 * 60 * MOMENTS_A_SECOND / MOMENTS_OF_A_SECTION;
const SECONDS_ASKED_AHEAD: f64 = 5.0;
const HIGHEST_RATE_HEARD: u32 = 32_000;

const MOMENTS_A_VOICE_IS_AS_LOUD_FOR: usize = 150;
const MOMENTS_A_CLICK_IS_OVER_IN: usize = 4;
const MOMENTS_LOUDNESS_GLIDES_OVER: usize = 40;
const MOMENTS_HEARD_AROUND: usize = 200;
const MOMENTS_BETWEEN_WORDS: usize = 14;
const MOMENTS_TO_BEGIN_AND_END: usize = 8;
const MOMENTS_LIPS_LEAD_BY: usize = 2;
const MOMENTS_LIPS_MEET_FOR: usize = 1;
const MOMENTS_LIPS_GLIDE_OVER: f32 = 2.2;

const QUIETEST_VOICE: f32 = -36.0;
const NO_VOICE: f32 = -62.0;
const NOISE_AT_MOST_UNDER_THE_VOICE: f32 = -20.0;
const OVER_THE_NOISE: [f32; 2] = [4.0, 9.0];
const HISSES: [f32; 2] = [-37.0, -29.0];
const SOUNDS_OF_A_VOICE: [f32; 2] = [-32.0, -24.0];
const SOFT_AND_LOUD: [f32; 2] = [-24.0, -2.0];
const LEAST_A_SOFT_VOICE_OPENS: f32 = 0.3;
const TEETH_KEEP_FROM_OPENING: f32 = 0.7;
const LIPS_THAT_MEET: [f32; 2] = [0.15, 0.6];

const FACETS: usize = 8;

type Kept = [u8; FACETS];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouth {
    pub closed: f32,
    pub open: f32,
    pub wide: f32,
    pub round: f32,
    pub teeth: f32,
    pub tongue: f32,
    pub hiss: f32,
    pub speaks: f32,
}

#[derive(Default)]
struct Section {
    is_asked_for: AtomicBool,
    moments: OnceLock<Box<[Kept]>>,
}

pub struct Mouthing {
    piece: Piece,
    moments: usize,
    sections: Box<[Section]>,
}

struct Heard {
    rate: u32,
    samples: Vec<f32>,
}

impl Mouth {
    pub const REST: Self = Self {
        closed: 0.0,
        open: 0.0,
        wide: 0.0,
        round: 0.0,
        teeth: 0.0,
        tongue: 0.0,
        hiss: 0.0,
        speaks: 0.0,
    };

    const fn facets(self) -> [f32; FACETS] {
        [
            self.closed,
            self.open,
            self.wide,
            self.round,
            self.teeth,
            self.tongue,
            self.hiss,
            self.speaks,
        ]
    }

    const fn of([closed, open, wide, round, teeth, tongue, hiss, speaks]: [f32; FACETS]) -> Self {
        Self {
            closed,
            open,
            wide,
            round,
            teeth,
            tongue,
            hiss,
            speaks,
        }
    }

    fn beside(self, other: Self, told: impl Fn(f32, f32) -> f32) -> Self {
        let others = other.facets();
        let mut facets = self.facets();

        for (facet, other) in facets.iter_mut().zip(others) {
            *facet = told(*facet, other);
        }

        Self::of(facets)
    }

    #[must_use]
    pub fn with(self, other: &Self, share: f32) -> Self {
        self.beside(*other, |facet, other| facet + other * share)
    }

    #[must_use]
    pub fn toward(self, other: Self, share: f32) -> Self {
        self.beside(other, |facet, other| facet + (other - facet) * share)
    }

    #[must_use]
    pub fn or_more(self, other: Self) -> Self {
        self.beside(other, f32::max)
    }

    fn kept(self) -> Kept {
        self.facets()
            .map(|facet| (facet.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    fn read(kept: Kept) -> Self {
        Self::of(kept.map(|facet| f32::from(facet) / 255.0))
    }

    fn as_loud_as(self, under: f32, quieter_by: f32, over_the_noise: f32) -> Self {
        let softly = under + quieter_by;
        let is_there = between(OVER_THE_NOISE, over_the_noise);
        let of_a_voice = between(SOUNDS_OF_A_VOICE, under) * is_there;
        let of_a_hiss = between(HISSES, under) * is_there;

        let opens = of_a_voice
            * (LEAST_A_SOFT_VOICE_OPENS
                + (1.0 - LEAST_A_SOFT_VOICE_OPENS) * between(SOFT_AND_LOUD, softly));

        Self {
            closed: between(LIPS_THAT_MEET, self.closed) * of_a_voice,
            open: self.open * opens,
            wide: self.wide * opens,
            round: self.round * opens.max(of_a_hiss * self.hiss),
            teeth: self.teeth * of_a_hiss,
            tongue: self.tongue * of_a_voice,
            hiss: self.hiss * of_a_hiss,
            speaks: 0.0,
        }
    }

    fn with_lips_that_meet(self) -> Self {
        let opens = (1.0 - self.closed) * (1.0 - self.teeth * TEETH_KEEP_FROM_OPENING);

        Self {
            open: self.open * opens,
            wide: self.wide * opens,
            round: self.round * opens,
            ..self
        }
    }
}

fn between([from, to]: [f32; 2], at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

fn around(all: &[f32], reach: usize, told: impl Fn(&[f32]) -> f32) -> Vec<f32> {
    (0..all.len())
        .map(|at| told(&all[at.saturating_sub(reach)..(at + reach + 1).min(all.len())]))
        .collect()
}

fn most(all: &[f32]) -> f32 {
    all.iter().copied().fold(f32::NEG_INFINITY, f32::max)
}

fn least(all: &[f32]) -> f32 {
    all.iter().copied().fold(f32::INFINITY, f32::min)
}

fn mean(all: &[f32]) -> f32 {
    all.iter().sum::<f32>() / all.len() as f32
}

fn glided(mouths: &[Mouth]) -> Vec<Mouth> {
    let reach = (3.0 * MOMENTS_LIPS_GLIDE_OVER) as usize;
    let shares: Vec<f32> = (0..=2 * reach)
        .map(|at| {
            let away = (at as f32 - reach as f32) / MOMENTS_LIPS_GLIDE_OVER;

            (-0.5 * away * away).exp()
        })
        .collect();
    let whole: f32 = shares.iter().sum();

    (0..mouths.len())
        .map(|at| {
            shares
                .iter()
                .enumerate()
                .filter_map(|(share_at, share)| {
                    Some((mouths.get((at + share_at).checked_sub(reach)?)?, share))
                })
                .fold(Mouth::REST, |mouth, (other, share)| {
                    mouth.with(other, share / whole)
                })
        })
        .collect()
}

fn lips_that_meet_longer(mouths: &[Mouth]) -> Vec<Mouth> {
    let closed: Vec<f32> = mouths.iter().map(|mouth| mouth.closed).collect();
    let teeth: Vec<f32> = mouths.iter().map(|mouth| mouth.teeth).collect();

    mouths
        .iter()
        .zip(around(&closed, MOMENTS_LIPS_MEET_FOR, most))
        .zip(around(&teeth, MOMENTS_LIPS_MEET_FOR, most))
        .map(|((mouth, closed), teeth)| Mouth {
            closed,
            teeth,
            ..*mouth
        })
        .collect()
}

fn mouthed(spreads: &[Spread]) -> Vec<Mouth> {
    let loud: Vec<f32> = spreads.iter().map(|spread| spread.decibels).collect();

    let glides = |levels: &[f32]| around(levels, MOMENTS_LOUDNESS_GLIDES_OVER, mean);
    let without_clicks = around(&loud, MOMENTS_A_CLICK_IS_OVER_IN, mean);

    let voice = glides(&around(
        &without_clicks,
        MOMENTS_A_VOICE_IS_AS_LOUD_FOR,
        most,
    ));
    let noise = glides(&around(&loud, MOMENTS_A_VOICE_IS_AS_LOUD_FOR, least));

    let under: Vec<[f32; 2]> = loud
        .iter()
        .zip(voice.iter().zip(&noise))
        .map(|(loud, (voice, noise))| {
            let voice = voice.max(QUIETEST_VOICE);
            let noise = noise
                .min(voice + NOISE_AT_MOST_UNDER_THE_VOICE)
                .max(NO_VOICE);

            [loud - voice, loud - noise]
        })
        .collect();
    let sounds: Vec<f32> = under
        .iter()
        .map(|[under, over_the_noise]| {
            between(HISSES, *under) * between(OVER_THE_NOISE, *over_the_noise)
        })
        .collect();
    let speaks = around(
        &around(&sounds, MOMENTS_BETWEEN_WORDS, most),
        MOMENTS_TO_BEGIN_AND_END,
        mean,
    );

    let shaped: Vec<Mouth> = spreads
        .iter()
        .zip(&under)
        .zip(&sounds)
        .map(|((spread, [under, over_the_noise]), sounds)| {
            if *sounds > 0.0 {
                let (mouth, quieter_by) = shaped_as(&spread.coloured);

                mouth.as_loud_as(*under, quieter_by, *over_the_noise)
            } else {
                Mouth::REST
            }
        })
        .collect();

    glided(&lips_that_meet_longer(&shaped))
        .into_iter()
        .zip(speaks)
        .map(|(mouth, speaks)| Mouth {
            speaks,
            ..mouth.with_lips_that_meet()
        })
        .collect()
}

impl Heard {
    fn of(piece: &Piece, from: f64, to: f64) -> Result<Self> {
        match piece {
            Piece::Clip(clip) => {
                let frame = |seconds: f64| {
                    ((seconds * f64::from(clip.rate())).round() as usize).min(clip.frames())
                };

                Ok(Self::in_one(
                    clip.rate(),
                    clip.channels(),
                    &clip.samples()[frame(from) * clip.channels()..frame(to) * clip.channels()],
                ))
            }

            Piece::Reel(reel) => Self::of_a_reel(reel, from, to),
        }
    }

    fn of_a_reel(reel: &Reel, from: f64, to: f64) -> Result<Self> {
        let mut decoding = reel.decoded()?;
        let mut decoded = Vec::new();
        let mut samples = Vec::new();

        let form = reel.form();

        let whole = ((to - from) * f64::from(form.rate)) as usize * form.channels;

        if from > 0.0 {
            decoding.seek(from)?;
        }

        while samples.len() < whole
            && let Some(begins) = decoding.next(&mut decoded)?
        {
            if decoding.form() != Some(form) {
                break;
            }

            let early = ((from - begins) * f64::from(form.rate)).round().max(0.0) as usize;
            let early = early.saturating_mul(form.channels).min(decoded.len());

            samples.extend_from_slice(&decoded[early..]);
        }

        samples.truncate(whole);

        Ok(Self::in_one(form.rate, form.channels, &samples))
    }

    fn in_one(rate: u32, channels: usize, samples: &[f32]) -> Self {
        let taken = (rate / HIGHEST_RATE_HEARD).max(1);
        let of_each = taken as usize * channels;

        Self {
            rate: rate / taken,
            samples: samples
                .chunks_exact(of_each)
                .map(|together| {
                    together
                        .iter()
                        .map(|sample| if sample.is_finite() { *sample } else { 0.0 })
                        .sum::<f32>()
                        / of_each as f32
                })
                .collect(),
        }
    }

    fn spreads(&self, moments: usize) -> Vec<Spread> {
        let mut listener = Listener::at(self.rate as f32);
        let middle = |moment: usize| (moment * self.rate as usize / MOMENTS_A_SECOND) as isize;

        let mut spreads: Vec<Spread> = (0..moments)
            .step_by(2)
            .flat_map(|moment| listener.hears(&self.samples, [middle(moment), middle(moment + 1)]))
            .collect();

        spreads.truncate(moments);
        spreads
    }
}

impl fmt::Debug for Mouthing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Mouthing")
            .field("piece", &self.piece)
            .field("sections", &self.sections.len())
            .finish_non_exhaustive()
    }
}

impl Mouthing {
    pub fn of(piece: &Piece) -> Self {
        let moments = (piece.lasts().as_secs_f64() * MOMENTS_A_SECOND as f64).ceil() as usize + 1;
        let sections = moments.div_ceil(MOMENTS_OF_A_SECTION).min(MOST_SECTIONS);

        Self {
            piece: piece.clone(),
            moments: moments.min(sections * MOMENTS_OF_A_SECTION),
            sections: (0..sections).map(|_| Section::default()).collect(),
        }
    }

    pub fn is_of(&self, piece: &Piece) -> bool {
        self.piece.is(piece)
    }

    pub fn bytes(&self) -> usize {
        self.sections
            .iter()
            .filter_map(|section| section.moments.get())
            .map(|moments| size_of_val(&moments[..]))
            .sum()
    }

    pub fn asks_for(&self, seconds: f64) -> Option<usize> {
        [seconds, seconds + SECONDS_ASKED_AHEAD]
            .map(|seconds| (seconds.max(0.0) * MOMENTS_A_SECOND as f64) as usize)
            .map(|moment| moment / MOMENTS_OF_A_SECTION)
            .into_iter()
            .find(|section| {
                self.sections
                    .get(*section)
                    .is_some_and(|section| !section.is_asked_for.swap(true, Ordering::AcqRel))
            })
    }

    pub fn works_out(&self, section: usize) {
        if let Some(there) = self.sections.get(section) {
            there.moments.get_or_init(|| self.worked_out(section));
        }
    }

    pub fn waits_for_what_was_asked(&self) {
        let is_asked_for =
            |section: &usize| self.sections[*section].is_asked_for.load(Ordering::Acquire);

        (0..self.sections.len())
            .filter(is_asked_for)
            .for_each(|section| self.works_out(section));
    }

    fn worked_out(&self, section: usize) -> Box<[Kept]> {
        let first = section * MOMENTS_OF_A_SECTION;
        let last = (first + MOMENTS_OF_A_SECTION).min(self.moments);

        let before = first.min(MOMENTS_HEARD_AROUND);
        let heard_from = first - before;
        let heard_until = last + MOMENTS_HEARD_AROUND;
        let seconds = |moment: usize| moment as f64 / MOMENTS_A_SECOND as f64;

        let heard = match Heard::of(&self.piece, seconds(heard_from), seconds(heard_until)) {
            Ok(heard) => heard,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    piece = ?self.piece,
                    "no lips go with a stretch of a voice"
                );

                return vec![Kept::default(); last - first].into();
            }
        };

        mouthed(&heard.spreads(heard_until - heard_from))
            .into_iter()
            .skip(before + MOMENTS_LIPS_LEAD_BY)
            .take(last - first)
            .map(Mouth::kept)
            .collect()
    }

    fn moment(&self, moment: usize) -> Option<Mouth> {
        self.sections
            .get(moment / MOMENTS_OF_A_SECTION)?
            .moments
            .get()?
            .get(moment % MOMENTS_OF_A_SECTION)
            .copied()
            .map(Mouth::read)
    }

    pub fn at(&self, seconds: f64) -> Option<Mouth> {
        let at = seconds.max(0.0) * MOMENTS_A_SECOND as f64;
        let moment = at as usize;

        let before = self.moment(moment)?;
        let after = self.moment(moment + 1).unwrap_or(before);

        Some(before.toward(after, at.fract() as f32))
    }
}
