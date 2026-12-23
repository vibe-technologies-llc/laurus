#[cfg(test)]
mod tests;

use std::{collections::HashMap, sync::Arc};

use glam::DVec3;
use laurus_core::span;
use rayon::prelude::*;

use crate::terrain::{
    ground::{QUADS_ACROSS_A_TILE, TileId},
    heights::{Heights, over_the_two_triangles},
    paged::Area,
};

const STEPS_AT_A_RIM: f32 = 32_768.0;
const LEAST_SHARE_OF_AN_EDGE: f32 = 1.0 / 64.0;
const SAMPLES_ACROSS_A_BLOCK: u32 = QUADS_ACROSS_A_TILE;
const NOWHERE_NEAR: f32 = f32::MAX * 0.25;

pub type Sample = [u32; 2];

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Spot {
    Sample(Sample),
    Rim { solid: Sample, open: Sample },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pierced {
    pub cells_left_out: Vec<Sample>,
    pub corners: Vec<DVec3>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Solid,
    Open,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rimmed {
    off_by: f32,
    is_all_open: bool,
}

#[derive(Clone)]
struct Level {
    parts: Sheet<f32>,
    tiles: Sheet<Rimmed>,
}

#[derive(Clone)]
struct Sheet<T> {
    wide: u32,
    all: Vec<T>,
}

#[derive(Clone)]
pub struct Holes {
    picture: Arc<Heights>,
    blocks: Sheet<Held>,
    levels: Vec<Level>,
}

impl Held {
    fn with(self, other: Self) -> Self {
        if self == other { self } else { Self::Both }
    }
}

impl<T: Copy + Send + Sync> Sheet<T> {
    fn made(
        [wide, deep]: [u32; 2],
        before: Option<&Self>,
        one: impl Fn(u32, u32) -> Option<T> + Sync,
        otherwise: T,
    ) -> Self {
        let all = (0..wide * deep)
            .into_par_iter()
            .map_init(
                || span("measure holes"),
                |_, at| {
                    one(at % wide, at / wide)
                        .or_else(|| before.map(|before| before.all[at as usize]))
                        .unwrap_or(otherwise)
                },
            )
            .collect();

        Self { wide, all }
    }

    fn at(&self, x: u32, z: u32) -> Option<T> {
        (x < self.wide)
            .then(|| self.all.get((z * self.wide + x) as usize).copied())
            .flatten()
    }

    fn within(&self, area: Area) -> impl Iterator<Item = T> {
        area.all().filter_map(|(x, z)| self.at(x, z))
    }
}

fn is_open(steps: f32) -> bool {
    steps > STEPS_AT_A_RIM
}

fn is_open_at(picture: &Heights, [x, z]: Sample) -> bool {
    is_open(picture.steps_at(x, z))
}

fn rim_between(solid: f32, open: f32) -> f32 {
    ((STEPS_AT_A_RIM - solid) / (open - solid))
        .clamp(LEAST_SHARE_OF_AN_EDGE, 1.0 - LEAST_SHARE_OF_AN_EDGE)
}

fn square_of(x: u32, z: u32, across: u32) -> Area {
    Area {
        least: [x, z].map(|at| at * across),
        most: [x, z].map(|at| (at + 1) * across),
    }
}

fn how_far_from(is_there: &[bool], wide: usize) -> Vec<f32> {
    let mut far: Vec<f32> = is_there
        .iter()
        .map(|is_there| if *is_there { 0.0 } else { NOWHERE_NEAR })
        .collect();

    let deep = far.len() / wide;

    for is_back in [false, true] {
        let toward = if is_back { 1 } else { -1 };

        for step in 0..far.len() {
            let at = if is_back { far.len() - 1 - step } else { step };
            let [x, z] = [at % wide, at / wide];

            for (aside, down, away) in [
                (toward, 0, 1.0),
                (0, toward, 1.0),
                (-1, toward, std::f32::consts::SQRT_2),
                (1, toward, std::f32::consts::SQRT_2),
            ] {
                let beside = x
                    .checked_add_signed(aside)
                    .filter(|x| *x < wide)
                    .zip(z.checked_add_signed(down).filter(|z| *z < deep));

                if let Some((x, z)) = beside {
                    far[at] = far[at].min(far[z * wide + x] + away);
                }
            }
        }
    }

    far
}

fn rim_off_by(picture: &Heights, quad: Area) -> f32 {
    let [left, top] = quad.least;
    let [wide, deep] = [0, 1].map(|axis| (quad.most[axis] - quad.least[axis]) as usize);

    if wide == 0 || deep == 0 {
        return 0.0;
    }

    let fine: Vec<f32> = quad.all().map(|(x, z)| picture.steps_at(x, z)).collect();
    let is_mixed = fine.iter().any(|steps| is_open(*steps) != is_open(fine[0]));

    if !is_mixed {
        return 0.0;
    }

    let corner = |right: u32, bottom: u32| picture.steps_at(left + right, top + bottom);
    let corners = [
        [corner(0, 0), corner(wide as u32, 0)],
        [corner(0, deep as u32), corner(wide as u32, deep as u32)],
    ];

    let across = wide + 1;
    let coarse: Vec<f32> = (0..fine.len())
        .map(|at| {
            over_the_two_triangles(
                corners,
                (at % across) as f32 / wide as f32,
                (at / across) as f32 / deep as f32,
            )
        })
        .collect();

    let is_well_judged = |at: usize| is_open(fine[at]) == is_open(coarse[at]);
    let crossed = |at: usize, next: usize| {
        let is_a_rim = is_open(fine[at]) != is_open(fine[next]);

        if !is_a_rim || !is_well_judged(at) || !is_well_judged(next) {
            return 0.0;
        }

        let along = |of: &[f32]| (STEPS_AT_A_RIM - of[at]) / (of[next] - of[at]);

        (along(&fine) - along(&coarse)).abs()
    };

    let along_the_edges = (0..fine.len())
        .flat_map(|at| {
            let aside = (at % across < wide).then_some(at + 1);
            let down = (at / across < deep).then_some(at + across);

            [aside, down]
                .into_iter()
                .flatten()
                .map(move |next| (at, next))
        })
        .map(|(at, next)| crossed(at, next))
        .fold(0.0, f32::max);

    if (0..fine.len()).all(is_well_judged) {
        return along_the_edges;
    }

    let [from_the_open, from_the_solid] = [true, false].map(|open| {
        let is_there: Vec<bool> = fine.iter().map(|steps| is_open(*steps) == open).collect();

        how_far_from(&is_there, across)
    });

    (0..fine.len())
        .filter(|at| !is_well_judged(*at))
        .map(|at| {
            if is_open(fine[at]) {
                from_the_solid[at]
            } else {
                from_the_open[at]
            }
        })
        .fold(along_the_edges, f32::max)
}

impl Level {
    fn of(
        picture: &Heights,
        blocks: &Sheet<Held>,
        level: u32,
        finer: Option<&Self>,
        before: Option<(&Self, Area)>,
    ) -> Self {
        let step = 1 << level;
        let across_a_tile = QUADS_ACROSS_A_TILE << level;
        let samples_a_part = SAMPLES_ACROSS_A_BLOCK.max(step);
        let quads = [picture.wide(), picture.deep()].map(|side| side - 1);
        let is_as_it_was = |area: Area| before.is_some_and(|(_, changed)| !changed.touches(area));

        let held_in = |area: Area| {
            let last = area.most.map(|most| most - 1);
            let blocks_within = Area { most: last, ..area }.in_steps_of(SAMPLES_ACROSS_A_BLOCK);

            blocks
                .within(blocks_within)
                .reduce(Held::with)
                .unwrap_or(Held::Solid)
        };

        let parts = Sheet::made(
            quads.map(|quads| quads.div_ceil(samples_a_part)),
            before.map(|(before, _)| &before.parts),
            |x, z| {
                let part = square_of(x, z, samples_a_part);

                if is_as_it_was(part) {
                    return None;
                }

                if level == 0 || held_in(part) != Held::Both {
                    return Some(0.0);
                }

                let quads_within = Area {
                    least: part.least,
                    most: part.most.map(|most| most - 1),
                }
                .in_steps_of(step);

                let worst = quads_within
                    .all()
                    .map(|(x, z)| square_of(x, z, step).within(picture.wide(), picture.deep()))
                    .map(|quad| rim_off_by(picture, quad))
                    .fold(0.0, f32::max);

                Some(worst)
            },
            0.0,
        );

        let tiles = Sheet::made(
            quads.map(|quads| quads.div_ceil(across_a_tile)),
            before.map(|(before, _)| &before.tiles),
            |x, z| {
                let tile = square_of(x, z, across_a_tile);

                if is_as_it_was(tile) {
                    return None;
                }

                let of_its_parts = parts
                    .within(
                        Area {
                            least: tile.least,
                            most: tile.most.map(|most| most - 1),
                        }
                        .in_steps_of(samples_a_part),
                    )
                    .fold(0.0, f32::max);
                let of_the_finer = finer
                    .into_iter()
                    .flat_map(|finer| finer.tiles.within(square_of(x, z, 2).less_its_far_edge()))
                    .map(|tile| tile.off_by)
                    .fold(0.0, f32::max);

                let is_all_open = match held_in(tile) {
                    Held::Solid => false,
                    Held::Open => true,

                    Held::Both => (0..=QUADS_ACROSS_A_TILE).all(|down| {
                        (0..=QUADS_ACROSS_A_TILE).all(|right| {
                            let at = [tile.least[0] + right * step, tile.least[1] + down * step];

                            is_open_at(picture, at)
                        })
                    }),
                };

                Some(Rimmed {
                    off_by: of_its_parts.max(of_the_finer),
                    is_all_open,
                })
            },
            Rimmed {
                off_by: 0.0,
                is_all_open: false,
            },
        );

        Self { parts, tiles }
    }
}

impl Area {
    fn less_its_far_edge(self) -> Self {
        Self {
            most: self.most.map(|most| most - 1),
            ..self
        }
    }
}

impl Holes {
    pub fn of(picture: Arc<Heights>, levels: u32) -> Option<Self> {
        Self::measured(picture, levels, None)
    }

    pub fn changed_to(&self, picture: Arc<Heights>, changed: Area) -> Option<Self> {
        Self::measured(picture, self.levels.len() as u32, Some((self, changed)))
    }

    fn measured(picture: Arc<Heights>, levels: u32, before: Option<(&Self, Area)>) -> Option<Self> {
        let quads = [picture.wide(), picture.deep()].map(|side| side - 1);

        let blocks = Sheet::made(
            quads.map(|quads| quads.div_ceil(SAMPLES_ACROSS_A_BLOCK)),
            before.map(|(before, _)| &before.blocks),
            |x, z| {
                let block = square_of(x, z, SAMPLES_ACROSS_A_BLOCK);

                if before.is_some_and(|(_, changed)| !changed.touches(block)) {
                    return None;
                }

                block
                    .within(picture.wide(), picture.deep())
                    .all()
                    .map(|(x, z)| {
                        if is_open_at(&picture, [x, z]) {
                            Held::Open
                        } else {
                            Held::Solid
                        }
                    })
                    .reduce(Held::with)
            },
            Held::Solid,
        );

        if blocks.all.iter().all(|held| *held == Held::Solid) {
            return None;
        }

        let mut measured: Vec<Level> = Vec::with_capacity(levels as usize);

        for level in 0..levels {
            measured.push(Level::of(
                &picture,
                &blocks,
                level,
                measured.last(),
                before.map(|(before, changed)| (&before.levels[level as usize], changed)),
            ));
        }

        Some(Self {
            picture,
            blocks,
            levels: measured,
        })
    }

    pub const fn picture(&self) -> &Arc<Heights> {
        &self.picture
    }

    fn rimmed(&self, tile: TileId) -> Option<Rimmed> {
        self.levels
            .get(tile.level as usize)?
            .tiles
            .at(tile.x, tile.z)
    }

    pub fn samples_off_by(&self, tile: TileId) -> f32 {
        self.rimmed(tile).map_or(0.0, |rimmed| rimmed.off_by)
    }

    pub fn takes_all_of(&self, tile: TileId) -> bool {
        self.rimmed(tile).is_some_and(|rimmed| rimmed.is_all_open)
    }

    pub fn is_open_at(&self, at: Sample) -> bool {
        is_open_at(&self.picture, at)
    }

    pub fn is_open_between(&self, x: f32, z: f32) -> bool {
        is_open(self.picture.steps_between(x, z))
    }

    pub fn share_at_the_rim(&self, solid: Sample, open: Sample) -> f32 {
        let [solid, open] = [solid, open].map(|[x, z]| self.picture.steps_at(x, z));

        rim_between(solid, open)
    }

    pub fn left_of(&self, triangle: [Sample; 3], mut told: impl FnMut([Spot; 3])) {
        let are_open = triangle.map(|at| self.is_open_at(at));

        if are_open == [true; 3] {
            return;
        }

        if are_open == [false; 3] {
            told(triangle.map(Spot::Sample));

            return;
        }

        let mut around: Vec<Spot> = Vec::with_capacity(4);

        for (from, to) in [(0, 1), (1, 2), (2, 0)] {
            let [at, next] = [triangle[from], triangle[to]];

            match [are_open[from], are_open[to]] {
                [false, false] => around.push(Spot::Sample(at)),
                [true, true] => {}

                [false, true] => around.extend([
                    Spot::Sample(at),
                    Spot::Rim {
                        solid: at,
                        open: next,
                    },
                ]),

                [true, false] => around.push(Spot::Rim {
                    solid: next,
                    open: at,
                }),
            }
        }

        for pair in around[1..].windows(2) {
            told([around[0], pair[0], pair[1]]);
        }
    }

    pub fn pierce(&self, heights: &Heights) -> Pierced {
        let mut pierced = Pierced::default();
        let mut numbers: HashMap<Spot, u32> = HashMap::new();
        let across = f64::from(heights.wide() - 1);
        let half = [heights.wide(), heights.deep()].map(|side| f64::from(side - 1) / across * 0.5);

        let sample = |[x, z]: Sample| {
            DVec3::new(
                f64::from(x) / across - half[0],
                f64::from(heights.at(x, z)),
                f64::from(z) / across - half[1],
            )
        };
        let stands = |spot: Spot| match spot {
            Spot::Sample(at) => sample(at),

            Spot::Rim { solid, open } => {
                let share = self.share_at_the_rim(solid, open);

                sample(solid).lerp(sample(open), f64::from(share))
            }
        };

        let blocks = (0..)
            .zip(&self.blocks.all)
            .filter(|(_, held)| **held != Held::Solid);

        for (block, _) in blocks {
            let [x, z] = [block % self.blocks.wide, block / self.blocks.wide];

            let cells = square_of(x, z, SAMPLES_ACROSS_A_BLOCK)
                .less_its_far_edge()
                .within(heights.wide() - 1, heights.deep() - 1);

            for (x, z) in cells.all() {
                let [near, aside, below, over] = [[x, z], [x + 1, z], [x, z + 1], [x + 1, z + 1]];

                if ![near, aside, below, over]
                    .iter()
                    .any(|at| self.is_open_at(*at))
                {
                    continue;
                }

                pierced.cells_left_out.push(near);

                for triangle in [[near, below, aside], [below, over, aside]] {
                    self.left_of(triangle, |spots| {
                        let corners = spots.map(|spot| {
                            *numbers.entry(spot).or_insert_with(|| {
                                pierced.corners.push(stands(spot));
                                pierced.corners.len() as u32 - 1
                            })
                        });

                        pierced.triangles.push(corners);
                    });
                }
            }
        }

        pierced
    }
}
