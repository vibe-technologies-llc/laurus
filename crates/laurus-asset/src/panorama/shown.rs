use laurus_color::{Gamut, Primaries, Transfer};
use rayon::prelude::*;

use super::{
    down_to, finite, in_the_working_space,
    opened::{Opened, Texel},
    way_into_the_working_space,
};
use crate::{
    error::{Error, Result},
    picture::Picture,
};

const ACROSS_A_SKY_SHOWN: u32 = 512;

const ITS_MIDDLE_IS_SHOWN_AS: f64 = 0.18;
const NO_HEADROOM: f64 = 1.0;

struct Shrunk {
    width: u32,
    height: u32,
    column_of: Vec<u32>,
    row_of: Vec<u32>,
    sums: Vec<[f64; 3]>,
}

fn spread_over(most: u32, side: u32) -> (u32, Vec<u32>) {
    let shown = side.min(most);
    let falls_on = (0..u64::from(side))
        .map(|at| (at * u64::from(shown) / u64::from(side)) as u32)
        .collect();

    (shown, falls_on)
}

fn how_many_fall_on(shown: u32, falls_on: &[u32]) -> Vec<f64> {
    let mut counts = vec![0.0; shown as usize];

    for on in falls_on {
        counts[*on as usize] += 1.0;
    }

    counts
}

impl Shrunk {
    fn of(width: u32, height: u32) -> Self {
        let (shown_wide, column_of) = spread_over(ACROSS_A_SKY_SHOWN, width);
        let (shown_high, row_of) = spread_over(ACROSS_A_SKY_SHOWN / 2, height);

        Self {
            width: shown_wide,
            height: shown_high,
            column_of,
            row_of,
            sums: vec![[0.0; 3]; shown_wide as usize * shown_high as usize],
        }
    }

    fn takes(&mut self, first: usize, rows: &[Texel]) {
        let across = self.column_of.len();
        let falls_on = &self.row_of[first..first + rows.len() / across];

        self.sums
            .par_chunks_exact_mut(self.width as usize)
            .enumerate()
            .for_each(|(on, sums)| {
                let falls_before = |on: usize| falls_on.partition_point(|row| (*row as usize) < on);
                let fall_here = falls_before(on) * across..falls_before(on + 1) * across;

                for row in rows[fall_here].chunks_exact(across) {
                    for (column, texel) in self.column_of.iter().zip(row) {
                        for (sum, part) in sums[*column as usize].iter_mut().zip(texel) {
                            *sum += finite(*part);
                        }
                    }
                }
            });
    }

    fn means(&self) -> impl Iterator<Item = [f32; 3]> {
        let along = how_many_fall_on(self.width, &self.column_of);
        let down = how_many_fall_on(self.height, &self.row_of);

        self.sums.iter().enumerate().map(move |(at, sum)| {
            let [x, y] = [at % self.width as usize, at / self.width as usize];

            let count = along[x] * down[y];

            sum.map(|part| (part / count) as f32)
        })
    }
}

fn luminance(weights: [f64; 3], light: [f64; 3]) -> f64 {
    weights
        .iter()
        .zip(light)
        .map(|(weight, part)| weight * part)
        .sum()
}

fn middle_of(luminances: &[f64], width: u32, height: u32) -> Option<f64> {
    let (sum, all) = luminances
        .iter()
        .enumerate()
        .filter(|(_, luminance)| **luminance > 0.0)
        .fold((0.0, 0.0), |(sum, all), (at, luminance)| {
            let row = (at / width as usize) as f64 + 0.5;
            let open_to = down_to(row, height).sin();

            (sum + luminance.ln() * open_to, all + open_to)
        });

    (all > 0.0).then(|| (sum / all).exp())
}

fn exposed_to(luminance: f64, middle: f64) -> f64 {
    let exposure = -(1.0 - ITS_MIDDLE_IS_SHOWN_AS).ln() / middle;

    1.0 - (-luminance * exposure).exp()
}

pub fn sky_shown_in_srgb(bytes: &[u8]) -> Result<Picture> {
    let opened = super::opened(bytes)?;
    let mut shrunk = Shrunk::of(opened.width, opened.height);

    opened.rows(0..opened.height as usize, |first, rows| {
        shrunk.takes(first, rows);

        Ok(())
    })?;

    let Opened {
        primaries, coded, ..
    } = opened;
    let damaged = || Error::DamagedPicture { coded };

    let into = way_into_the_working_space(primaries, coded)?;
    let weights = Primaries::WORKING.luminance_weights().ok_or_else(damaged)?;
    let shown = Gamut::of(Primaries::BT709, NO_HEADROOM).ok_or_else(damaged)?;

    let Shrunk { width, height, .. } = shrunk;
    let light: Vec<[f64; 3]> = shrunk
        .means()
        .map(|mean| in_the_working_space(into, mean).map(f64::from))
        .collect();
    let luminances: Vec<f64> = light
        .iter()
        .map(|light| luminance(weights, *light))
        .collect();

    let middle = middle_of(&luminances, width, height).unwrap_or(1.0);

    let pixels = light
        .iter()
        .zip(&luminances)
        .map(|(light, luminance)| {
            let dimmed = if *luminance > 0.0 {
                exposed_to(*luminance, middle) / luminance
            } else {
                0.0
            };
            let [red, green, blue] = shown
                .nearest(light.map(|part| part * dimmed))
                .map(|part| (Transfer::Srgb.encoded(part).clamp(0.0, 1.0) * 255.0).round() as u8);

            [red, green, blue, u8::MAX]
        })
        .collect();

    Ok(Picture {
        width,
        height,
        pixels,
    })
}
