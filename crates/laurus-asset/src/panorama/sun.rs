use std::{
    f64::consts::{PI, TAU},
    ops::Range,
};

use laurus_color::Primaries;
use rayon::prelude::*;

use super::{
    down_to,
    opened::{Opened, Texel},
    solid_angle_in,
};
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

struct Near {
    row: usize,
    column: usize,
    texel: Texel,
}

struct Dimmed {
    row: usize,
    column: usize,
    kept: f32,
}

struct Sky {
    width: u32,
    height: u32,
    weights: [f64; 3],
}

struct Above {
    flux: f64,
    brightest: Option<Weighed>,
}

pub struct Found {
    pub sun: SunWithin,
    dimmed: Vec<Dimmed>,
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

const fn brighter(one: Weighed, other: Weighed) -> Weighed {
    if other.luminance > one.luminance {
        other
    } else {
        one
    }
}

impl Sky {
    fn toward(&self, row: usize, column: usize) -> [f64; 3] {
        let bearing = ((column as f64 + 0.5) / f64::from(self.width) - 0.5) * TAU;
        let (away, up) = down_to(row as f64 + 0.5, self.height).sin_cos();

        [bearing.sin() * away, up, -bearing.cos() * away]
    }

    fn luminance(&self, texel: Texel) -> f64 {
        dot(self.weights, texel.map(f64::from))
    }

    fn solid_angle(&self, row: usize) -> f64 {
        solid_angle_in(row as u32, self.width, self.height)
    }

    fn weighed(&self, row: usize, texels: &[Texel]) -> Above {
        let luminances = texels.iter().map(|texel| self.luminance(*texel));
        let brightest = (0..)
            .zip(luminances.clone())
            .map(|(column, luminance)| Weighed {
                row,
                column,
                luminance,
            })
            .reduce(brighter);

        Above {
            flux: luminances.sum::<f64>() * self.solid_angle(row),
            brightest,
        }
    }

    fn above_the_horizon(&self, opened: &Opened<'_>) -> Result<Above> {
        let mut above = Above {
            flux: 0.0,
            brightest: None,
        };

        opened.lit_rows(0..opened.height.div_ceil(2) as usize, |first, rows| {
            let each: Vec<Above> = rows
                .par_chunks_exact(self.width as usize)
                .enumerate()
                .map(|(row, texels)| self.weighed(first + row, texels))
                .collect();

            for row in each {
                above.flux += row.flux;
                above.brightest = above
                    .brightest
                    .into_iter()
                    .chain(row.brightest)
                    .reduce(brighter);
            }

            Ok(())
        })?;

        Ok(above)
    }

    fn rows_within(&self, middle: [f64; 3], reaches: f64) -> Range<usize> {
        let height = f64::from(self.height);
        let reached = (reaches / PI * height).ceil() as usize + 1;
        let row = (middle[1].clamp(-1.0, 1.0).acos() / PI * height) as usize;

        row.saturating_sub(reached)..(row + reached + 1).min(self.height as usize)
    }

    fn near(&self, opened: &Opened<'_>, middle: [f64; 3], reaches: f64) -> Result<Vec<Near>> {
        let mut near = Vec::new();

        opened.lit_rows(self.rows_within(middle, reaches), |first, rows| {
            near.par_extend(
                rows.par_chunks_exact(self.width as usize)
                    .enumerate()
                    .flat_map_iter(|(row, texels)| {
                        let row = first + row;
                        let is_near = move |column| {
                            is_apart_by(&(0.0..reaches), self.toward(row, column), middle)
                        };

                        (0..)
                            .zip(texels)
                            .filter(move |(column, _)| is_near(*column))
                            .map(move |(column, texel)| Near {
                                row,
                                column,
                                texel: *texel,
                            })
                    }),
            );

            Ok(())
        })?;

        Ok(near)
    }

    fn around(&self, near: &[Near], middle: [f64; 3], glare: f64) -> Option<Ring> {
        let ring = glare..glare * RING_IN_GLARES;

        let (light, all, brightest) = near
            .iter()
            .filter(|near| is_apart_by(&ring, self.toward(near.row, near.column), middle))
            .fold((0.0, 0.0, 0.0_f64), |(light, all, brightest), near| {
                let weight = self.solid_angle(near.row);
                let luminance = self.luminance(near.texel);

                (
                    light + luminance * weight,
                    all + weight,
                    brightest.max(luminance),
                )
            });

        (all > 0.0).then_some(Ring {
            mean: light / all,
            brightest,
        })
    }

    fn found_among(
        &self,
        near: &[Near],
        (peak, flux_above): (Weighed, f64),
        glare: f64,
    ) -> Option<Found> {
        let middle = self.toward(peak.row, peak.column);
        let around = self.around(near, middle, glare)?;

        if peak.luminance <= around.mean * TIMES_AS_BRIGHT_AS_AROUND_IT {
            return None;
        }

        let mut light = [0.0; 3];
        let mut toward = [0.0; 3];
        let mut flux = 0.0;
        let mut squared = 0.0;
        let mut dimmed = Vec::new();

        for &Near { row, column, texel } in near {
            let along = self.toward(row, column);
            let luminance = self.luminance(texel);

            if luminance <= around.brightest || !is_apart_by(&(0.0..glare), along, middle) {
                continue;
            }

            let kept = around.brightest / luminance;
            let solid_angle = self.solid_angle(row);
            let above = luminance - around.brightest;

            for part in 0..3 {
                light[part] += f64::from(texel[part]) * (1.0 - kept) * solid_angle;
                toward[part] += along[part] * above * solid_angle;
            }

            flux += above * solid_angle;
            squared += above * above * solid_angle;
            dimmed.push(Dimmed {
                row,
                column,
                kept: kept as f32,
            });
        }

        let length = dot(toward, toward).sqrt();

        if length <= 0.0 || squared <= 0.0 || flux < flux_above * LEAST_SHARE_OF_THE_LIGHT {
            return None;
        }

        let covers = flux * flux / squared;

        Some(Found {
            sun: SunWithin {
                toward: toward.map(|part| (part / length) as f32),
                light: light.map(|part| part as f32),
                across: (2.0 * (covers / PI).sqrt()).min(2.0 * glare) as f32,
            },
            dimmed,
        })
    }
}

fn is_apart_by(apart: &Range<f64>, one: [f64; 3], other: [f64; 3]) -> bool {
    (apart.end.cos()..=apart.start.cos()).contains(&dot(one, other).min(1.0))
}

pub fn sought_in(opened: &Opened<'_>) -> Result<Option<Found>> {
    let Some(weights) = Primaries::WORKING.luminance_weights() else {
        return Ok(None);
    };
    let sky = Sky {
        width: opened.width,
        height: opened.height,
        weights,
    };

    let above = sky.above_the_horizon(opened)?;
    let Some(peak) = above.brightest else {
        return Ok(None);
    };

    let middle = sky.toward(peak.row, peak.column);
    let glare = FARTHEST_OF_ITS_GLARE.max(TEXELS_ACROSS_ITS_GLARE * PI / f64::from(sky.height));

    let near = sky.near(opened, middle, glare * RING_IN_GLARES)?;

    Ok(sky.found_among(&near, (peak, above.flux), glare))
}

impl Found {
    pub fn taken_out_of(&self, first: usize, rows: &mut [Texel], width: usize) {
        let last = first + rows.len() / width;
        let from = self.dimmed.partition_point(|dimmed| dimmed.row < first);

        for Dimmed { row, column, kept } in self.dimmed[from..]
            .iter()
            .take_while(|dimmed| dimmed.row < last)
        {
            let texel = &mut rows[(row - first) * width + column];

            *texel = texel.map(|part| part * kept);
        }
    }
}
