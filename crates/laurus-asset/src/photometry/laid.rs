use std::{
    f32::consts::{PI, TAU},
    iter::once,
};

use laurus_core::Coding;

use super::Measured;
use crate::panorama::packed_light;

const ROWS: u32 = 512;
const COLUMNS: u32 = 256;
const TAKEN_ACROSS_A_TEXEL: u32 = 2;
const DIMMER_THAN_IT_IS_HEEDED_BY: f32 = 8.0;
const ROWS_IT_IS_SMOOTHED_OVER: f32 = 1.0;
const ROWS_PAST_THE_LAST_LIT: f32 = 2.0;
const NARROWINGS: usize = 48;
const SPARE: f32 = 1.001;
const WHERE_IT_STANDS: [f32; 2] = [0.0; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Photometry {
    pub lumens: f32,
    pub times_its_mean_at_the_most: f32,
    pub lights_ahead: f32,
    pub lights_around: f32,
    pub lights_within: f32,
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
}

struct Level {
    width: u32,
    height: u32,
    candela: Vec<f32>,
}

fn share_of_the_sphere(row: u32, rows: u32) -> f32 {
    let cosine = |row: u32| (PI * row as f32 / rows as f32).cos();

    (cosine(row) - cosine(row + 1)) * 0.5
}

impl Level {
    fn finest(measured: &Measured) -> Self {
        let width = if measured.is_the_same_all_around() {
            1
        } else {
            COLUMNS
        };
        let parts = TAKEN_ACROSS_A_TEXEL;
        let within = |index: u32, part: u32, all: u32| {
            (index as f32 + (part as f32 + 0.5) / parts as f32) / all as f32
        };

        let texel = |row: u32, column: u32| {
            (0..parts * parts)
                .map(|part| {
                    let down = PI * within(row, part / parts, ROWS);
                    let around = TAU * within(column, part % parts, width);

                    let (aside, ahead) = down.sin_cos();
                    let (up, right) = around.sin_cos();

                    measured.candela_toward([right * aside, up * aside, ahead])
                })
                .sum::<f32>()
                / (parts * parts) as f32
        };

        Self {
            width,
            height: ROWS,
            candela: (0..ROWS)
                .flat_map(|row| (0..width).map(move |column| (row, column)))
                .map(|(row, column)| texel(row, column))
                .collect(),
        }
    }

    fn row(&self, row: u32) -> &[f32] {
        &self.candela[(row * self.width) as usize..][..self.width as usize]
    }

    fn coarser(&self) -> Self {
        let width = (self.width / 2).max(1);
        let height = (self.height / 2).max(1);
        let below = self.height / height;
        let beside = self.width / width;

        let texel = |row: u32, column: u32| {
            let (light, share) = (0..below)
                .map(|step| row * below + step)
                .map(|from| {
                    let share = share_of_the_sphere(from, self.height);
                    let light: f32 = self.row(from)[(column * beside) as usize..]
                        [..beside as usize]
                        .iter()
                        .sum();

                    (light * share, share * beside as f32)
                })
                .fold((0.0, 0.0), |had, one| (had.0 + one.0, had.1 + one.1));

            light / share
        };

        Self {
            width,
            height,
            candela: (0..height)
                .flat_map(|row| (0..width).map(move |column| (row, column)))
                .map(|(row, column)| texel(row, column))
                .collect(),
        }
    }

    fn mean(&self) -> f32 {
        (0..self.height)
            .map(|row| {
                share_of_the_sphere(row, self.height) * self.row(row).iter().sum::<f32>()
                    / self.width as f32
            })
            .sum()
    }

    fn strongest_of_each_row(&self) -> Vec<f32> {
        (0..self.height)
            .map(|row| self.row(row).iter().copied().fold(0.0, f32::max))
            .collect()
    }

    fn written(&self, most: f32) -> Vec<u8> {
        self.candela
            .iter()
            .flat_map(|candela| packed_light([candela / most; 3]))
            .collect()
    }
}

fn farthest_lit(strongest: &[f32], most: f32) -> Vec<[f32; 2]> {
    let rows = strongest.len() as f32;

    let lit = strongest
        .iter()
        .enumerate()
        .filter(|(_, candela)| **candela > 0.0);

    once(WHERE_IT_STANDS)
        .chain(lit.flat_map(|(row, candela)| {
            let far = (candela / most * DIMMER_THAN_IT_IS_HEEDED_BY)
                .sqrt()
                .min(1.0);

            [
                row as f32 - ROWS_IT_IS_SMOOTHED_OVER,
                row as f32 + 1.0 + ROWS_IT_IS_SMOOTHED_OVER,
            ]
            .map(|row| {
                let (aside, ahead) = (PI * (row / rows).clamp(0.0, 1.0)).sin_cos();

                [far * ahead, far * aside]
            })
        }))
        .collect()
}

fn smallest_ball_about(places: &[[f32; 2]]) -> (f32, f32) {
    let radius = |centre: f32| {
        places
            .iter()
            .map(|[ahead, aside]| (ahead - centre).hypot(*aside))
            .fold(0.0, f32::max)
    };
    let (mut least, mut most) = (-1.0_f32, 1.0_f32);

    for _ in 0..NARROWINGS {
        let third = (most - least) / 3.0;

        if radius(least + third) <= radius(most - third) {
            most -= third;
        } else {
            least += third;
        }
    }

    let centre = (least + most) * 0.5;

    (centre, radius(centre) * SPARE)
}

impl Photometry {
    pub const CODING: Coding = Coding::SharedExponent;

    pub(crate) fn of(measured: &Measured) -> Option<Self> {
        let finest = Level::finest(measured);

        let strongest = finest.strongest_of_each_row();
        let most = strongest.iter().copied().fold(0.0, f32::max);
        let mean = finest.mean();

        if mean < f32::MIN_POSITIVE {
            return None;
        }

        let (lights_ahead, lights_around) = smallest_ball_about(&farthest_lit(&strongest, most));
        let last_lit = strongest
            .iter()
            .rposition(|candela| *candela > 0.0)
            .unwrap_or_default() as f32;

        let (width, height) = (finest.width, finest.height);
        let mut levels = vec![finest.written(most)];
        let mut level = finest;

        while level.width > 1 || level.height > 1 {
            level = level.coarser();
            levels.push(level.written(most));
        }

        Some(Self {
            lumens: mean * 2.0 * TAU,
            times_its_mean_at_the_most: most / mean,
            lights_ahead,
            lights_around,
            lights_within: (last_lit + 1.0 + ROWS_PAST_THE_LAST_LIT) / ROWS as f32 * PI,
            width,
            height,
            levels,
        })
    }
}
