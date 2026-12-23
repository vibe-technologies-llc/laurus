use std::f32::consts::{PI, TAU};

const STEPS_OF_THE_DICE: u32 = 0x9E37_79B9;
const LOUDEST_VOICE: f32 = 0.5;

#[derive(Clone, Copy)]
pub struct Uttered {
    pub lasts: f32,
    pub resounds: [f32; 3],
    pub pitch: f32,
    pub voiced: f32,
    pub breathed: f32,
    pub noise: Option<[f32; 2]>,
    pub swallows: Option<f32>,
}

struct Resonator {
    feeds: f32,
    back: [f32; 2],
    went: [f32; 2],
}

pub struct Dice(u32);

impl Dice {
    pub const fn new() -> Self {
        Self(1)
    }

    fn noise(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(STEPS_OF_THE_DICE);

        let mut mixed = self.0;

        mixed = (mixed ^ (mixed >> 16)).wrapping_mul(0x85EB_CA6B);
        mixed = (mixed ^ (mixed >> 13)).wrapping_mul(0xC2B2_AE35);
        mixed ^= mixed >> 16;

        mixed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

impl Resonator {
    const fn still() -> Self {
        Self {
            feeds: 0.0,
            back: [0.0; 2],
            went: [0.0; 2],
        }
    }

    fn tuned(&mut self, at: f32, wide: f32, rate: f32) {
        let kept = (-PI * wide / rate).exp();

        self.back = [2.0 * kept * (TAU * at / rate).cos(), -kept * kept];
        self.feeds = 1.0 - self.back[0] - self.back[1];
    }

    fn lets_by(&mut self, at: f32, wide: f32, rate: f32) {
        self.tuned(at, wide, rate);

        let kept = (-self.back[1]).sqrt();
        let twice = (2.0 * TAU * at / rate).cos();

        self.feeds = (1.0 - kept) * (1.0 - 2.0 * kept * twice + kept * kept).sqrt();
    }

    fn swallows(&mut self, now: f32) -> f32 {
        let out = (now - self.back[0] * self.went[0] - self.back[1] * self.went[1]) / self.feeds;

        self.went = [now, self.went[0]];
        out
    }

    fn passes(&mut self, now: f32) -> f32 {
        let out = self.feeds * now + self.back[0] * self.went[0] + self.back[1] * self.went[1];

        self.went = [out, self.went[0]];
        out
    }
}

impl Uttered {
    pub const SILENCE: Self = Self {
        lasts: 0.2,
        resounds: [500.0, 1500.0, 2500.0],
        pitch: 120.0,
        voiced: 0.0,
        breathed: 0.0,
        noise: None,
        swallows: None,
    };

    pub const fn vowel(resounds: [f32; 3], pitch: f32, lasts: f32) -> Self {
        Self {
            lasts,
            resounds,
            pitch,
            voiced: 1.0,
            ..Self::SILENCE
        }
    }

    pub const fn nasal(resounds: [f32; 3], swallows: f32, pitch: f32, lasts: f32) -> Self {
        Self {
            swallows: Some(swallows),
            ..Self::vowel(resounds, pitch, lasts)
        }
    }

    pub const fn hiss(from: f32, wide: f32, loud: f32, lasts: f32) -> Self {
        Self {
            lasts,
            breathed: loud,
            noise: Some([from, wide]),
            ..Self::SILENCE
        }
    }
}

pub fn spoken(rate: u32, seconds_to_glide: f32, said: &[Uttered]) -> Vec<f32> {
    let hertz = rate as f32;
    let glides = 1.0 - (-1.0 / (seconds_to_glide * hertz)).exp();
    let shorter = said
        .iter()
        .map(|uttered| uttered.resounds[2] / 2500.0)
        .fold(1.0, f32::max);

    let mut dice = Dice::new();
    let mut tract: [Resonator; 7] = std::array::from_fn(|_| Resonator::still());
    let mut hisses: [Resonator; 2] = std::array::from_fn(|_| Resonator::still());
    let mut nose = Resonator::still();
    let mut through_the_nose = 0.0;
    let mut now = said.first().copied().unwrap_or(Uttered::SILENCE);

    now.voiced = 0.0;
    now.breathed = 0.0;

    let mut turned = 0.0;
    let mut before = 0.0;
    let mut glottis = [0.0_f32; 2];
    let (mut voice, mut breath) = (Vec::new(), Vec::new());

    for uttered in said {
        for _ in 0..(uttered.lasts * hertz) as usize {
            let toward = |now: &mut f32, to: f32| *now += (to - *now) * glides;

            for (now, to) in now.resounds.iter_mut().zip(uttered.resounds) {
                toward(now, to);
            }

            toward(&mut now.pitch, uttered.pitch);
            toward(&mut now.voiced, uttered.voiced);
            toward(&mut now.breathed, uttered.breathed);

            if uttered.noise.is_some() {
                now.noise = uttered.noise;
            }

            turned += now.pitch / hertz;

            let strikes = if turned >= 1.0 { 1.0 } else { 0.0 };

            turned -= strikes;

            let softens = (-TAU * 80.0 / hertz).exp();

            glottis[0] = glottis[0] * softens + strikes * (1.0 + 0.05 * dice.noise());
            glottis[1] = glottis[1] * softens + glottis[0] * (1.0 - softens);

            let mut heard = glottis[1] * now.voiced;

            for (number, resonator) in tract.iter_mut().enumerate() {
                let at = now
                    .resounds
                    .get(number)
                    .copied()
                    .unwrap_or((2 * number + 1) as f32 * 500.0 * shorter);

                if at < hertz * 0.45 {
                    resonator.tuned(at, 60.0 + at * 0.05, hertz);
                    heard = resonator.passes(heard);
                }
            }

            if let Some(swallows) = uttered.swallows {
                now.swallows = Some(swallows);
            }

            let is_nasal = if uttered.swallows.is_some() { 1.0 } else { 0.0 };

            toward(&mut through_the_nose, is_nasal);

            if let Some(swallows) = now.swallows {
                nose.tuned(swallows, 150.0, hertz);

                let swallowed = nose.swallows(heard);

                heard += (swallowed - heard) * through_the_nose;
            }

            let radiated = heard - before;

            before = heard;

            let mut hiss = dice.noise() * now.breathed;

            if let Some([from, wide]) = now.noise {
                for resonator in &mut hisses {
                    resonator.lets_by(from.min(hertz * 0.45), wide, hertz);
                    hiss = resonator.passes(hiss);
                }
            }

            voice.push(radiated);
            breath.push(hiss);
        }
    }

    let loudest = voice.iter().fold(f32::MIN_POSITIVE, |loudest, sample| {
        loudest.max(sample.abs())
    });

    voice
        .into_iter()
        .zip(breath)
        .map(|(voice, breath)| (voice * LOUDEST_VOICE / loudest + breath).clamp(-1.0, 1.0))
        .collect()
}
