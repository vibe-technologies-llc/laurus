use std::{array::from_fn, iter::once};

use super::{
    CHANNELS, MOST, PIXELS,
    modes::{Lowest, Mode, PARTITIONS, holds, pixels_of},
    spread::{Lanes, Spread, all_of, drawn_to_its_axis, multiplied, summed},
};

const SQUARINGS: usize = 2;

type OfEachPartition = [f32; PARTITIONS];
type Members = [OfEachPartition; PIXELS];

static SECOND_OF_TWO: Members = members_of(2, 1);
static SECOND_OF_THREE: Members = members_of(3, 1);
static THIRD_OF_THREE: Members = members_of(3, 2);

#[derive(Clone, Copy)]
pub struct Left<const N: usize> {
    beside: [f32; N],
    along: [f32; N],
}

struct Sums<const C: usize> {
    counts: OfEachPartition,
    values: [OfEachPartition; C],
    products: Spread<C, PARTITIONS>,
}

const fn members_of(parts: usize, part: usize) -> Members {
    let mut members = [[0.0; PARTITIONS]; PIXELS];
    let mut partition = 0;

    while partition < PARTITIONS {
        let pixels = pixels_of(parts, partition, part);
        let mut pixel = 0;

        while pixel < PIXELS {
            if holds(pixels, pixel) {
                members[pixel][partition] = 1.0;
            }

            pixel += 1;
        }

        partition += 1;
    }

    members
}

fn gathered(values: &Lanes, members: &Members) -> OfEachPartition {
    let mut sums = [0.0; PARTITIONS];

    for (value, members) in values.iter().zip(members) {
        for partition in 0..PARTITIONS {
            sums[partition] += value * members[partition];
        }
    }

    sums
}

impl<const N: usize> Left<N> {
    const NOTHING: Self = Self {
        beside: [0.0; N],
        along: [0.0; N],
    };

    pub fn by_a_line_through<const C: usize>(spread: &Spread<C, N>) -> Self {
        let all = all_of(spread);
        let drawn = drawn_to_its_axis(spread, SQUARINGS);
        let weight = all_of(&drawn);
        let mut left = Self::NOTHING;

        for (drawn, spread) in drawn.as_flattened().iter().zip(spread.as_flattened()) {
            for lane in 0..N {
                left.along[lane] += drawn[lane] * spread[lane];
            }
        }

        for lane in 0..N {
            left.along[lane] /= weight[lane].max(f32::MIN_POSITIVE);
            left.beside[lane] = (all[lane] - left.along[lane]).max(0.0);
        }

        left
    }

    fn with(mut self, other: &Self) -> Self {
        for lane in 0..N {
            self.beside[lane] += other.beside[lane];
            self.along[lane] += other.along[lane];
        }

        self
    }

    pub fn in_steps_of(&self, index_bits: u32) -> [f32; N] {
        let share = share_left_by_indices(index_bits);

        from_fn(|lane| self.beside[lane] + self.along[lane] * share)
    }
}

impl Left<PARTITIONS> {
    pub fn by_lines_through_parts<const C: usize>(away: &[Lanes; C], parts: usize) -> Self {
        let beyond_the_first: &[&Members] = match parts {
            2 => &[&SECOND_OF_TWO],
            _ => &[&SECOND_OF_THREE, &THIRD_OF_THREE],
        };
        let products = from_fn(|down| from_fn(|across| multiplied(&away[down], &away[across])));
        let mut first = Sums::of_whole_blocks(away, &products);
        let mut left = Self::NOTHING;

        for members in beyond_the_first {
            let own = Sums::of_members(away, &products, members);

            first.lose(&own);
            left = left.with(&Self::by_a_line_through(&own.spread()));
        }

        left.with(&Self::by_a_line_through(&first.spread()))
    }
}

impl<const C: usize> Sums<C> {
    fn of_whole_blocks(away: &[Lanes; C], products: &[[Lanes; C]; C]) -> Self {
        Self {
            counts: [PIXELS as f32; PARTITIONS],
            values: away.each_ref().map(|lanes| [summed(lanes); PARTITIONS]),
            products: products
                .each_ref()
                .map(|row| row.each_ref().map(|lanes| [summed(lanes); PARTITIONS])),
        }
    }

    fn of_members(away: &[Lanes; C], products: &[[Lanes; C]; C], members: &Members) -> Self {
        let mut own = Self {
            counts: gathered(&[1.0; PIXELS], members),
            values: away.each_ref().map(|lanes| gathered(lanes, members)),
            products: [[[0.0; PARTITIONS]; C]; C],
        };

        for down in 0..C {
            for across in 0..=down {
                let gathered = gathered(&products[down][across], members);

                own.products[down][across] = gathered;
                own.products[across][down] = gathered;
            }
        }

        own
    }

    fn lose(&mut self, other: &Self) {
        let own = once(&mut self.counts)
            .chain(&mut self.values)
            .chain(self.products.as_flattened_mut());
        let others = once(&other.counts)
            .chain(&other.values)
            .chain(other.products.as_flattened());

        for (own, other) in own.zip(others) {
            for partition in 0..PARTITIONS {
                own[partition] -= other[partition];
            }
        }
    }

    fn spread(&self) -> Spread<C, PARTITIONS> {
        let mut spread = self.products;

        for down in 0..C {
            for across in 0..C {
                for partition in 0..PARTITIONS {
                    spread[down][across][partition] -= self.values[down][partition]
                        * self.values[across][partition]
                        / self.counts[partition];
                }
            }
        }

        spread
    }
}

pub const fn share_left_by_indices(index_bits: u32) -> f32 {
    let steps = ((1 << index_bits) - 1) as f32;

    1.0 / (steps * steps)
}

pub fn left_by_the_steps_of(mode: &Mode) -> f32 {
    let off_by = |bits: u32| {
        let step = MOST / ((1 << (bits + mode.lowest.bits_of_an_end())) - 1) as f32;

        step * step / 12.0
    };
    let of_colours = (CHANNELS - 1) as f32 * off_by(mode.colour_bits);
    let of_alpha = if mode.alpha_bits > 0 {
        off_by(mode.alpha_bits)
    } else {
        0.0
    };

    (of_colours + of_alpha) * times_more_is_left_by_sharing(mode.lowest) * PIXELS as f32
}

const fn times_more_is_left_by_sharing(lowest: Lowest) -> f32 {
    match lowest {
        Lowest::Absent => 1.0,
        Lowest::OfEachEnd | Lowest::SetInBoth => 2.4,
        Lowest::OfBothEnds => 2.9,
    }
}
