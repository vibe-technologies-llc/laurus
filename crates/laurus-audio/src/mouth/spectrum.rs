use std::{array, f32::consts::PI, sync::Arc};

use rustfft::{Fft, FftPlanner, num_complex::Complex};

pub const BANDS: usize = 20;
pub const SPREADS: usize = 11;

const LOWEST: f32 = 100.0;
const HIGHEST: f32 = 8000.0;
const SECONDS_OF_A_WINDOW: f32 = 0.025;
const UNDER_THE_STRONGEST_BAND: f32 = 45.0;
const LEAST_POWER: f32 = 1e-10;
const BELOW_THE_HIGHEST_KEPT: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub decibels: f32,
    pub coloured: [f32; SPREADS],
}

struct Band {
    first: usize,
    shares: Vec<f32>,
}

pub struct Listener {
    transform: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    bands: Vec<Band>,
    power_of_a_bin: f32,
    turned: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
}

fn mel_of(hertz: f32) -> f32 {
    2595.0 * (1.0 + hertz / 700.0).log10()
}

fn hertz_of(mel: f32) -> f32 {
    700.0 * (10.0_f32.powf(mel / 2595.0) - 1.0)
}

fn edge(number: usize) -> f32 {
    let (from, to) = (mel_of(LOWEST), mel_of(HIGHEST));

    hertz_of(from + (to - from) * number as f32 / (BANDS + 1) as f32)
}

pub fn share_of_a_band(band: usize, hertz: f32) -> f32 {
    let [from, middle, to] = [band, band + 1, band + 2].map(edge);

    ((hertz - from) / (middle - from))
        .min((to - hertz) / (to - middle))
        .max(0.0)
}

pub fn decibels(power: f32) -> f32 {
    10.0 * power.max(LEAST_POWER).log10()
}

fn basis(spread: usize, band: usize) -> f32 {
    let turn = PI * (spread + 1) as f32 * (band as f32 + 0.5) / BANDS as f32;

    turn.cos() * (2.0 / BANDS as f32).sqrt()
}

impl Spread {
    pub fn of(powers: &[f32; BANDS]) -> Self {
        let levels = powers.map(decibels);
        let strongest = levels.iter().copied().fold(f32::NEG_INFINITY, f32::max);

        let levels = levels.map(|level| level.max(strongest - UNDER_THE_STRONGEST_BAND));

        Self {
            decibels: decibels(powers.iter().sum()),
            coloured: array::from_fn(|spread| {
                levels
                    .iter()
                    .enumerate()
                    .map(|(band, level)| level * basis(spread, band))
                    .sum()
            }),
        }
    }
}

impl Listener {
    pub fn at(rate: f32) -> Self {
        let frames = (rate * SECONDS_OF_A_WINDOW) as usize;
        let bins = frames.next_power_of_two();
        let hertz_of_a_bin = rate / bins as f32;

        let window: Vec<f32> = (0..frames)
            .map(|frame| 0.5 - 0.5 * (2.0 * PI * (frame as f32 + 0.5) / frames as f32).cos())
            .collect();
        let transform = FftPlanner::new().plan_fft_forward(bins);
        let bands = (0..BANDS)
            .map(|band| {
                let first = (edge(band) / hertz_of_a_bin).ceil() as usize;
                let last = ((edge(band + 2) / hertz_of_a_bin) as usize).min(bins / 2);
                let is_heard = edge(band + 1) < rate / 2.0 * BELOW_THE_HIGHEST_KEPT;

                Band {
                    first,
                    shares: (first..=last)
                        .filter(|_| is_heard)
                        .map(|bin| share_of_a_band(band, bin as f32 * hertz_of_a_bin))
                        .collect(),
                }
            })
            .collect();
        let kept: f32 = window.iter().map(|share| share * share).sum();

        Self {
            power_of_a_bin: 2.0 / (bins as f32 * kept),
            turned: vec![Complex::default(); bins],
            scratch: vec![Complex::default(); transform.get_inplace_scratch_len()],
            transform,
            window,
            bands,
        }
    }

    pub fn hears(&mut self, samples: &[f32], middles: [isize; 2]) -> [Spread; 2] {
        let begins = middles.map(|middle| middle - self.window.len() as isize / 2);
        let sample = |begins: isize, frame: usize| {
            usize::try_from(begins + frame as isize)
                .ok()
                .and_then(|at| samples.get(at))
                .copied()
                .unwrap_or(0.0)
        };

        self.turned.fill(Complex::default());

        for (frame, (turned, share)) in self.turned.iter_mut().zip(&self.window).enumerate() {
            *turned = Complex::new(sample(begins[0], frame), sample(begins[1], frame)) * share;
        }

        self.transform
            .process_with_scratch(&mut self.turned, &mut self.scratch);

        let bins = self.turned.len();
        let powers_at = |bin: usize| {
            let (one, other) = (self.turned[bin], self.turned[(bins - bin) % bins].conj());
            let halved = 0.25 * self.power_of_a_bin;

            [(one + other).norm_sqr(), (one - other).norm_sqr()].map(|power| power * halved)
        };

        let mut powers = [[0.0; BANDS]; 2];
        let mut highest_heard = [0.0; 2];

        for (number, band) in self.bands.iter().enumerate() {
            let mut heard = [0.0; 2];

            for (bin, share) in (band.first..).zip(&band.shares) {
                let at = powers_at(bin);

                heard[0] += at[0] * share;
                heard[1] += at[1] * share;
            }

            if !band.shares.is_empty() {
                highest_heard = heard;
            }

            powers[0][number] = highest_heard[0];
            powers[1][number] = highest_heard[1];
        }

        powers.each_ref().map(Spread::of)
    }
}
