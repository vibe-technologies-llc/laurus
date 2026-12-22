use std::{
    f64::consts::{PI, TAU},
    ops::Range,
};

use laurus_color::Primaries;
use rayon::prelude::*;

use super::{Shot, down_to, solid_angle_in};
use crate::{
    error::Result,
    packed::{Reader, Writer},
};

const FARTHEST_OF_ITS_GLARE: f64 = 3.0 * PI / 180.0;
const TEXELS_ACROSS_ITS_GLARE: f64 = 3.0;
const RING_IN_GLARES: f64 = 1.5;
const TIMES_AS_BRIGHT_AS_AROUND_IT: f64 = 16.0;
const LEAST_SHARE_OF_THE_LIGHT: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunWithin {
    pub toward: [f32; 3],
    pub light: [f32; 3],
    pub across: f32,
}

#[derive(Clone, Copy)]
struct Weighed {
    row: usize,
    column: usize,
    luminance: f64,
}

struct Ring {
    mean: f64,
    brightest: f64,
}

struct Sky<'a> {
    shot: &'a Shot,
    weights: [f64; 3],
}

impl SunWithin {
    pub fn pack(&self, writer: &mut Writer) {
        writer.floats(&self.toward);
        writer.floats(&self.light);
        writer.floats(&[self.across]);
    }

    pub fn unpack(reader: &mut Reader<'_>) -> Result<Self> {
        let sun = Self {
            toward: reader.floats()?,
            light: reader.floats()?,
            across: reader.float()?,
        };

        let length: f32 = sun.toward.iter().map(|part| part * part).sum();
        let is_sound = (length - 1.0).abs() < 1e-3
            && sun.light.iter().all(|part| *part >= 0.0)
            && (0.0..=PI as f32).contains(&sun.across);

        if is_sound {
            Ok(sun)
        } else {
            Err(reader.unreadable())
        }
    }
}

fn dot(one: [f64; 3], other: [f64; 3]) -> f64 {
    one[0] * other[0] + one[1] * other[1] + one[2] * other[2]
}

impl Sky<'_> {
    fn toward(&self, row: usize, column: usize) -> [f64; 3] {
        let bearing = ((column as f64 + 0.5) / f64::from(self.shot.width) - 0.5) * TAU;
        let (away, up) = down_to(row as f64 + 0.5, self.shot.height).sin_cos();

        [bearing.sin() * away, up, -bearing.cos() * away]
    }

    fn luminance(&self, texel: [f32; 3]) -> f64 {
        dot(self.weights, texel.map(f64::from))
    }

    fn row(&self, row: usize) -> &[[f32; 3]] {
        let width = self.shot.width as usize;

        &self.shot.texels[row * width..(row + 1) * width]
    }

    fn solid_angle(&self, row: usize) -> f64 {
        solid_angle_in(row as u32, self.shot.width, self.shot.height)
    }

    fn above_the_horizon(&self) -> Range<usize> {
        0..(self.shot.height as usize).div_ceil(2)
    }

    fn flux(&self) -> f64 {
        self.above_the_horizon()
            .map(|row| {
                let along: f64 = self
                    .row(row)
                    .par_iter()
                    .with_min_len(self.shot.width as usize)
                    .map(|texel| self.luminance(*texel))
                    .sum();

                along * self.solid_angle(row)
            })
            .sum()
    }

    fn brightest(&self) -> Option<Weighed> {
        let brighter = |one: Weighed, other: Weighed| {
            if other.luminance > one.luminance {
                other
            } else {
                one
            }
        };

        self.above_the_horizon()
            .flat_map(|row| {
                (0..)
                    .zip(self.row(row))
                    .map(move |(column, texel)| Weighed {
                        row,
                        column,
                        luminance: self.luminance(*texel),
                    })
            })
            .reduce(brighter)
    }

    fn within(
        &self,
        middle: [f64; 3],
        apart: Range<f64>,
    ) -> impl Iterator<Item = (usize, usize, [f64; 3])> {
        let height = self.shot.height;
        let reached = (apart.end / PI * f64::from(height)).ceil() as usize + 1;
        let row = (middle[1].clamp(-1.0, 1.0).acos() / PI * f64::from(height)) as usize;

        let rows = row.saturating_sub(reached)..(row + reached + 1).min(height as usize);
        let cosines = apart.end.cos()..=apart.start.cos();

        rows.flat_map(move |row| (0..self.shot.width as usize).map(move |column| (row, column)))
            .filter_map(move |(row, column)| {
                let toward = self.toward(row, column);

                cosines
                    .contains(&dot(toward, middle).min(1.0))
                    .then_some((row, column, toward))
            })
    }

    fn around(&self, middle: [f64; 3], glare: f64) -> Option<Ring> {
        let (light, all, brightest) = self.within(middle, glare..glare * RING_IN_GLARES).fold(
            (0.0, 0.0, 0.0_f64),
            |(light, all, brightest), (row, column, _)| {
                let weight = self.solid_angle(row);
                let luminance = self.luminance(self.row(row)[column]);

                (
                    light + luminance * weight,
                    all + weight,
                    brightest.max(luminance),
                )
            },
        );

        (all > 0.0).then(|| Ring {
            mean: light / all,
            brightest,
        })
    }
}

pub fn taken_out_of(shot: &mut Shot) -> Option<SunWithin> {
    let weights = Primaries::WORKING.luminance_weights()?;
    let sky = Sky { shot, weights };

    let peak = sky.brightest()?;
    let middle = sky.toward(peak.row, peak.column);
    let glare = FARTHEST_OF_ITS_GLARE.max(TEXELS_ACROSS_ITS_GLARE * PI / f64::from(shot.height));

    let around = sky.around(middle, glare)?;

    if peak.luminance <= around.mean * TIMES_AS_BRIGHT_AS_AROUND_IT {
        return None;
    }

    let mut light = [0.0; 3];
    let mut toward = [0.0; 3];
    let mut flux = 0.0;
    let mut squared = 0.0;
    let mut dimmed = Vec::new();

    for (row, column, along) in sky.within(middle, 0.0..glare) {
        let texel = sky.row(row)[column];
        let luminance = sky.luminance(texel);

        if luminance <= around.brightest {
            continue;
        }

        let kept = around.brightest / luminance;
        let solid_angle = sky.solid_angle(row);
        let above = luminance - around.brightest;

        for part in 0..3 {
            light[part] += f64::from(texel[part]) * (1.0 - kept) * solid_angle;
            toward[part] += along[part] * above * solid_angle;
        }

        flux += above * solid_angle;
        squared += above * above * solid_angle;
        dimmed.push((row * shot.width as usize + column, kept as f32));
    }

    let length = dot(toward, toward).sqrt();

    if length <= 0.0 || squared <= 0.0 || flux < sky.flux() * LEAST_SHARE_OF_THE_LIGHT {
        return None;
    }

    for (at, kept) in dimmed {
        shot.texels[at] = shot.texels[at].map(|part| part * kept);
    }

    let covers = flux * flux / squared;

    Some(SunWithin {
        toward: toward.map(|part| (part / length) as f32),
        light: light.map(|part| part as f32),
        across: (2.0 * (covers / PI).sqrt()).min(2.0 * glare) as f32,
    })
}
