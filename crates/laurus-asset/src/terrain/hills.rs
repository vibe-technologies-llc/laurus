use glam::Vec2;
use rayon::prelude::*;

use crate::terrain::{Heights, relief::rolling};

const FEWEST_SAMPLES: u32 = 65;
const MOST_SAMPLES: u32 = 8193;
const RANGES_ACROSS: f32 = 3.0;
const OCTAVES: u32 = 9;
const GROWS_ROUGHER: f32 = 2.03;
const FADES: f32 = 0.47;
const BENDS_BY: f32 = 0.35;

const SAMPLES_A_DROP: usize = 4;
const LIFE_OF_A_DROP: usize = 48;
const KEEPS_ITS_WAY: f32 = 0.1;
const CARRIES: f32 = 6.0;
const LEAST_CARRIED: f32 = 0.005;
const WEARS: f32 = 0.35;
const LETS_FALL: f32 = 0.25;
const DRIES: f32 = 0.02;
const PULLS: f32 = 4.0;
const WIDE_IN_SAMPLES: i32 = 3;
const HIGH_IN_SAMPLES: f32 = 0.12;
const SMOOTHED_TIMES: u32 = 4;
const DROPS_ARE_SEEDED_BY: u64 = 0x6c61_6e64_666f_726d;

struct Chance(u64);

struct Worn {
    wide: usize,
    deep: usize,
    heights: Vec<f32>,
    brush: Vec<(i32, i32, f32)>,
}

#[derive(Clone, Copy)]
enum Bounds<'a> {
    Everywhere,
    Within(&'a [f32]),
}

struct Stands {
    height: f32,
    slope: Vec2,
}

impl Chance {
    fn one(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mut mixed = self.0;

        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^= mixed >> 31;

        (mixed >> 40) as f32 / (1_u64 << 24) as f32
    }
}

fn rough(at: Vec2, octaves: u32, shape: impl Fn(f32) -> f32) -> f32 {
    let mut at = at;
    let mut share = 1.0;
    let mut sum = 0.0;
    let mut all = 0.0;

    for _ in 0..octaves {
        sum += shape(rolling(at)) * share;
        all += share;
        share *= FADES;
        at = Vec2::new(at.x * 0.8 - at.y * 0.6, at.x * 0.6 + at.y * 0.8) * GROWS_ROUGHER
            + Vec2::splat(19.7);
    }

    sum / all
}

fn raised(at: Vec2, octaves: u32) -> f32 {
    let bent = at
        + Vec2::new(
            rough(at + Vec2::new(5.2, 1.3), 4, |part| part) - 0.5,
            rough(at + Vec2::new(9.1, 7.7), 4, |part| part) - 0.5,
        ) * 2.0
            * BENDS_BY;
    let ridge = rough(bent, octaves, |part| {
        let sharp = 1.0 - (part * 2.0 - 1.0).abs();

        sharp * sharp
    });
    let broad = rough(bent * 0.5 + Vec2::splat(31.0), 3, |part| part);
    let lifted = ((broad - 0.3) * 1.8).clamp(0.0, 1.0);

    lifted * (0.25 + 0.75 * ridge) * 0.85 + broad * 0.15
}

impl Bounds<'_> {
    fn is_open(self, index: usize) -> bool {
        match self {
            Self::Everywhere => true,
            Self::Within(weights) => weights[index] > 0.0,
        }
    }
}

impl Worn {
    fn index_at(&self, at: Vec2) -> usize {
        at.y as usize * self.wide + at.x as usize
    }

    fn stands(&self, at: Vec2) -> Stands {
        let first = at.floor();
        let within = at - first;
        let index = self.index_at(first);

        let [near, aside] = [self.heights[index], self.heights[index + 1]];
        let [below, across] = [
            self.heights[index + self.wide],
            self.heights[index + self.wide + 1],
        ];

        let upper = near + (aside - near) * within.x;
        let lower = below + (across - below) * within.x;

        Stands {
            height: upper + (lower - upper) * within.y,
            slope: Vec2::new(
                (aside - near) * (1.0 - within.y) + (across - below) * within.y,
                (below - near) * (1.0 - within.x) + (across - aside) * within.x,
            ),
        }
    }

    fn holds(&self, at: Vec2) -> bool {
        let last = Vec2::new((self.wide - 2) as f32, (self.deep - 2) as f32);

        at.x >= 0.0 && at.y >= 0.0 && at.x < last.x && at.y < last.y
    }

    fn laid_down(&mut self, at: Vec2, much: f32, bounds: Bounds<'_>) {
        let first = at.floor();
        let within = at - first;
        let index = self.index_at(first);

        let corners = [
            (index, (1.0 - within.x) * (1.0 - within.y)),
            (index + 1, within.x * (1.0 - within.y)),
            (index + self.wide, (1.0 - within.x) * within.y),
            (index + self.wide + 1, within.x * within.y),
        ];
        let open = match bounds {
            Bounds::Everywhere => 1.0,

            Bounds::Within(_) => corners
                .iter()
                .filter(|(index, _)| bounds.is_open(*index))
                .map(|(_, share)| share)
                .sum(),
        };

        for (index, share) in corners {
            if bounds.is_open(index) {
                self.heights[index] += much * share / open;
            }
        }
    }

    fn taken_away(&mut self, at: Vec2, much: f32, bounds: Bounds<'_>) -> f32 {
        let last = [self.wide as i32 - 1, self.deep as i32 - 1];
        let [x, z] = [at.x as i32, at.y as i32];

        let around = |(right, down): (i32, i32)| {
            (z + down).clamp(0, last[1]) as usize * self.wide
                + (x + right).clamp(0, last[0]) as usize
        };

        let open: f32 = match bounds {
            Bounds::Everywhere => 1.0,

            Bounds::Within(_) => self
                .brush
                .iter()
                .filter(|(right, down, _)| bounds.is_open(around((*right, *down))))
                .map(|(.., share)| share)
                .sum(),
        };
        let mut taken = 0.0;

        for index in 0..self.brush.len() {
            let (right, down, share) = self.brush[index];

            let at = (z + down).clamp(0, last[1]) as usize * self.wide
                + (x + right).clamp(0, last[0]) as usize;

            match bounds {
                Bounds::Everywhere => self.heights[at] -= much * share,

                Bounds::Within(_) if bounds.is_open(at) => {
                    let took = (much * share / open).min(self.heights[at].max(0.0));

                    self.heights[at] -= took;
                    taken += took;
                }

                Bounds::Within(_) => {}
            }
        }

        match bounds {
            Bounds::Everywhere => much,
            Bounds::Within(_) => taken,
        }
    }

    fn runs(&mut self, from: Vec2, bounds: Bounds<'_>) -> (Vec2, f32) {
        let mut at = from;
        let mut toward = Vec2::ZERO;
        let mut speed: f32 = 1.0;
        let mut water = 1.0;
        let mut carried = 0.0;

        for _ in 0..LIFE_OF_A_DROP {
            if !self.holds(at) {
                break;
            }

            let before = self.stands(at);

            toward =
                (toward * KEEPS_ITS_WAY - before.slope * (1.0 - KEEPS_ITS_WAY)).normalize_or_zero();

            let next = at + toward;

            if toward == Vec2::ZERO || !self.holds(next) || !bounds.is_open(self.index_at(next)) {
                break;
            }

            let rose = self.stands(next).height - before.height;
            let most = (-rose * speed * water * CARRIES).max(LEAST_CARRIED);

            if rose > 0.0 || carried > most {
                let much = if rose > 0.0 {
                    rose.min(carried)
                } else {
                    (carried - most) * LETS_FALL
                };

                carried -= much;
                self.laid_down(at, much, bounds);
            } else {
                let much = ((most - carried) * WEARS).min(-rose);

                carried += self.taken_away(at, much, bounds);
            }

            speed = (speed * speed - rose * PULLS).max(0.0).sqrt();
            water *= 1.0 - DRIES;
            at = next;
        }

        (at, carried)
    }

    fn rained_on(&mut self, chance: &mut Chance) {
        let last = (self.wide - 2) as f32;
        let from = Vec2::new(chance.one(), chance.one()) * last;

        self.runs(from, Bounds::Everywhere);
    }
}

pub(super) struct Washed {
    pub wide: usize,
    pub heights: Vec<f32>,
    pub open: Vec<f32>,
}

pub(super) fn washed(ground: Washed, drops_a_sample: f32, round: u32) -> Vec<f32> {
    let Washed {
        wide,
        heights,
        open,
    } = ground;

    let deep = heights.len() / wide;

    let mut worn = Worn {
        wide,
        deep,
        heights,
        brush: brush(),
    };
    let bounds = Bounds::Within(&open);

    for (index, share) in open.iter().enumerate() {
        let [x, z] = [index % wide, index / wide];

        let mut chance =
            Chance(u64::from(round) << 48 ^ (z as u64) << 24 ^ x as u64 ^ DROPS_ARE_SEEDED_BY);

        if *share <= 0.0 || chance.one() >= drops_a_sample * share {
            continue;
        }

        let from = Vec2::new(x as f32, z as f32) + Vec2::new(chance.one(), chance.one()) * 0.999;

        if !worn.holds(from) || !bounds.is_open(worn.index_at(from)) {
            continue;
        }

        let (at, carried) = worn.runs(from, bounds);

        worn.laid_down(at, carried, bounds);
    }

    worn.heights
}

fn smoothed(worn: &[f32], across: usize) -> Vec<f32> {
    let along = |held: &[f32], step: usize, place: fn(usize, usize) -> usize| -> Vec<f32> {
        (0..held.len())
            .into_par_iter()
            .map(|index| {
                let at = place(index, across);

                let before = if at > 0 { index - step } else { index };
                let after = if at + 1 < across { index + step } else { index };

                (held[before] + held[index] * 2.0 + held[after]) * 0.25
            })
            .collect()
    };

    let over = along(worn, 1, |index, across| index % across);

    along(&over, across, |index, across| index / across)
}

fn brush() -> Vec<(i32, i32, f32)> {
    let around = -WIDE_IN_SAMPLES..=WIDE_IN_SAMPLES;

    let mut brush: Vec<(i32, i32, f32)> = around
        .clone()
        .flat_map(|down| around.clone().map(move |right| (right, down)))
        .map(|(right, down)| {
            let away = ((right * right + down * down) as f32).sqrt();

            (right, down, (WIDE_IN_SAMPLES as f32 - away).max(0.0))
        })
        .filter(|(.., share)| *share > 0.0)
        .collect();

    let all: f32 = brush.iter().map(|(.., share)| share).sum();

    for (.., share) in &mut brush {
        *share /= all;
    }

    brush
}

impl Heights {
    pub fn of_hills(samples: u32, seed: u32) -> Self {
        let across = samples.clamp(FEWEST_SAMPLES, MOST_SAMPLES);
        let mut chance = Chance(u64::from(seed));

        let from = Vec2::new(chance.one(), chance.one()) * 4096.0;
        let high = across as f32 * HIGH_IN_SAMPLES;
        let octaves = OCTAVES.min(across.ilog2() - 1);

        let raw: Vec<f32> = (0..across)
            .into_par_iter()
            .flat_map_iter(|z| (0..across).map(move |x| Vec2::new(x as f32, z as f32)))
            .map(|at| raised(from + at / across as f32 * RANGES_ACROSS, octaves) * high)
            .collect();
        let mut worn = Worn {
            wide: across as usize,
            deep: across as usize,
            heights: raw.clone(),
            brush: brush(),
        };

        for _ in 0..worn.heights.len() / SAMPLES_A_DROP {
            worn.rained_on(&mut chance);
        }

        let moved: Vec<f32> = worn
            .heights
            .par_iter()
            .zip(&raw)
            .map(|(worn, raw)| worn - raw)
            .collect();
        let moved = (0..SMOOTHED_TIMES).fold(moved, |moved, _| smoothed(&moved, worn.wide));

        for ((height, raw), moved) in worn.heights.iter_mut().zip(&raw).zip(moved) {
            *height = raw + moved;
        }

        let [least, most] = worn.heights.iter().fold(
            [f32::INFINITY, f32::NEG_INFINITY],
            |[least, most], height| [least.min(*height), most.max(*height)],
        );

        let spread = (most - least).max(f32::MIN_POSITIVE);

        Self::made(across, across, |x, z| {
            (worn.heights[z as usize * worn.wide + x as usize] - least) / spread
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Heights;

    #[test]
    fn hills_are_the_same_for_the_same_number_and_others_for_another() {
        let [one, again, other] = [7, 7, 8].map(|seed| Heights::of_hills(129, seed));

        assert_eq!(one, again);
        assert_ne!(one, other);
        assert_eq!((one.wide(), one.deep()), (129, 129));
    }

    #[test]
    fn hills_reach_from_the_bottom_to_the_top_without_a_spike() {
        let hills = Heights::of_hills(257, 3);

        let all = || (0..257).flat_map(|z| (0..257).map(move |x| (x, z)));
        let most = all().map(|(x, z)| hills.at(x, z)).fold(0.0, f32::max);
        let least = all().map(|(x, z)| hills.at(x, z)).fold(1.0, f32::min);
        let steepest = all()
            .map(|(x, z)| (hills.at(x + 1, z) - hills.at(x, z)).abs())
            .fold(0.0, f32::max);

        assert!((most - 1.0).abs() < 1e-4 && least < 1e-4);
        assert!(steepest < 0.12, "{steepest}");
    }
}
