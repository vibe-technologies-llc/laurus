use std::f32::consts::FRAC_PI_2;

use crate::sheet::Image;

pub const MOST_PIXELS_OF_BLUR: f32 = 96.0;
pub const MOST_ROUND_OF_A_SHADOW: f32 = 512.0;
pub const PARTS_A_PIXEL_OF_SPREAD: f32 = 4.0;

const SPREADS_TO_EACH_SIDE: f32 = 3.0;
const BLUR_A_SPREAD: f32 = 2.0;
const PAST_WHICH_NOTHING_IS_LEFT: f32 = 4.0;
const FEWEST_SLICES_OF_A_ROUND: f32 = 8.0;
const MOST_SLICES_OF_A_ROUND: f32 = 512.0;
const SLICES_A_SPREAD: f32 = 4.0;
const SHORTEST_SLICE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Open,
    Whole(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Blurred {
    pub radius: u32,
    pub spread: u32,
    pub sides: [Side; 2],
}

impl Blurred {
    pub fn spread_of(blur: f32) -> u32 {
        let spread = blur.min(MOST_PIXELS_OF_BLUR) / BLUR_A_SPREAD;

        (spread * PARTS_A_PIXEL_OF_SPREAD).round().max(1.0) as u32
    }

    pub fn reach_of(spread: u32) -> u32 {
        (spread as f32 / PARTS_A_PIXEL_OF_SPREAD * SPREADS_TO_EACH_SIDE).ceil() as u32
    }

    pub fn sigma(&self) -> f32 {
        self.spread as f32 / PARTS_A_PIXEL_OF_SPREAD
    }

    pub fn reach(&self) -> u32 {
        Self::reach_of(self.spread)
    }

    fn open_to(&self) -> u32 {
        self.radius + 2 * self.reach()
    }

    fn side(&self, axis: usize) -> f32 {
        match self.sides[axis] {
            Side::Open => (2 * (self.radius + self.reach()) + 1) as f32,
            Side::Whole(side) => side as f32,
        }
    }

    pub fn size(&self) -> [u32; 2] {
        self.sides.map(|side| match side {
            Side::Open => self.open_to(),
            Side::Whole(side) => side + 2 * self.reach(),
        })
    }

    pub fn image(&self) -> Image {
        let [wide, high] = self.size();

        let reach = self.reach() as f32;
        let sigma = self.sigma();
        let slices = Slices::of(self.side(1), self.radius as f32, sigma);
        let across = self.side(0);
        let mut pixels = Vec::with_capacity((wide * high) as usize);

        for row in 0..high {
            let weighed = slices.weighed_at(row as f32 + 0.5 - reach);

            pixels.extend((0..wide).map(|column| {
                let x = column as f32 + 0.5 - reach;

                let covered: f32 = weighed
                    .iter()
                    .map(|&(mass, cut)| mass * below(x - cut, x - (across - cut), sigma))
                    .sum();

                [(covered.clamp(0.0, 1.0) * 255.0).round() as u8; 4]
            }));
        }

        Image {
            size: [wide, high],
            offset: [0; 2],
            has_its_own_colour: false,
            pixels,
        }
    }
}

fn cumulative(spreads: f32) -> f32 {
    if spreads >= PAST_WHICH_NOTHING_IS_LEFT {
        return 1.0;
    }

    if spreads <= -PAST_WHICH_NOTHING_IS_LEFT {
        return 0.0;
    }

    let x = spreads.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_72 + t * (1.421_413_8 + t * (-1.453_152 + t * 1.061_405_4))));

    let error = 1.0 - poly * (-x * x).exp();

    0.5 * (1.0 + error.copysign(spreads))
}

fn below(from: f32, to: f32, sigma: f32) -> f32 {
    cumulative(from / sigma) - cumulative(to / sigma)
}

struct Slices {
    all: Vec<(f32, f32, f32)>,
    sigma: f32,
}

impl Slices {
    fn of(side: f32, radius: f32, sigma: f32) -> Self {
        let step = (sigma / SLICES_A_SPREAD).max(SHORTEST_SLICE);
        let count = if radius > 0.0 {
            (radius * FRAC_PI_2 / step)
                .ceil()
                .clamp(FEWEST_SLICES_OF_A_ROUND, MOST_SLICES_OF_A_ROUND) as u32
        } else {
            0
        };
        let at = |slice: u32| {
            let turned = FRAC_PI_2 * slice as f32 / count as f32;
            let (sine, cosine) = turned.sin_cos();

            (radius * (1.0 - cosine), radius * (1.0 - sine))
        };

        let mut slices = vec![(radius, side - radius, 0.0)];

        for slice in 0..count {
            let (from, to) = (at(slice).0, at(slice + 1).0);
            let turned = FRAC_PI_2 * (slice as f32 + 0.5) / count as f32;
            let cut = radius * (1.0 - turned.sin());

            slices.push((from, to, cut));
            slices.push((side - to, side - from, cut));
        }

        Self { all: slices, sigma }
    }

    fn weighed_at(&self, y: f32) -> Vec<(f32, f32)> {
        let sigma = self.sigma;

        self.all
            .iter()
            .map(|&(from, to, cut)| (below(y - from, y - to, sigma), cut))
            .filter(|(mass, _)| *mass > 0.0)
            .collect()
    }
}

#[cfg(test)]
mod tests;
