use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    ops::Range,
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_scene::Filled;
use rapier3d_f64::prelude::{Aabb, InteractionGroups, Pose};
use rayon::prelude::*;

use super::{Cells, Paving, TILES_ALONG_A_BLOCK, Tiled};
use crate::{form::vector, physics::wide};

const TILES_GONE_DOWN_AT_ONCE: f64 = 0.5;
const LEANS_LESS_THAN_IS_UPRIGHT: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Run {
    top: usize,
    foot: usize,
}

pub struct Columns {
    runs: Vec<Vec<Run>>,
    fills: Option<Cells>,
    stirred: BTreeMap<usize, Run>,
}

#[derive(Clone, Copy)]
pub struct Pool<'a> {
    paving: &'a Paving,
    columns: &'a Columns,
    fills: Cells,
    pub whose: Entity,
    pub stands: Pose,
    pub meets: InteractionGroups,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub bottom: f64,
    pub still: f64,
}

fn filled_by(runs: &[Vec<Run>]) -> Option<Cells> {
    runs.iter()
        .enumerate()
        .filter_map(|(column, runs)| {
            let (first, last) = (runs.first()?, runs.last()?);

            Some([[column, first.top], [column + 1, last.foot]])
        })
        .reduce(|[from, to], [least, most]| {
            [
                [0, 1].map(|axis| from[axis].min(least[axis])),
                [0, 1].map(|axis| to[axis].max(most[axis])),
            ]
        })
}

impl Run {
    fn and(self, other: Self) -> Self {
        Self {
            top: self.top.min(other.top),
            foot: self.foot.max(other.foot),
        }
    }
}

impl Paving {
    fn runs_down(&self, columns: Range<usize>) -> Vec<Vec<Run>> {
        let high = self.tiles.high();
        let mut runs: Vec<Vec<Run>> = vec![Vec::new(); columns.len()];
        let mut above = vec![Filled::NOTHING; columns.len()];

        for from in (0..high).step_by(TILES_ALONG_A_BLOCK) {
            let rows = from..(from + TILES_ALONG_A_BLOCK).min(high);

            if self
                .tiles
                .is_bare_within([columns.start, rows.start], [columns.end, rows.end])
            {
                above.fill(Filled::NOTHING);
                continue;
            }

            for row in rows {
                for (at, column) in columns.clone().enumerate() {
                    let filled = self.filled_at([column, row]);
                    let goes_on = filled.holds_up(&above[at]);

                    match runs[at].last_mut() {
                        Some(run) if goes_on => run.foot = row + 1,

                        _ if filled.is_filled() => runs[at].push(Run {
                            top: row,
                            foot: row + 1,
                        }),

                        _ => {}
                    }

                    above[at] = filled;
                }
            }
        }

        runs
    }

    fn around(&self, stands: &Pose, [from, to]: Cells) -> Aabb {
        let [left, right] = [from[0], to[0]].map(|column| column as f64 * self.metres);
        let [top, foot] = [from[1], to[1]].map(|row| -(row as f64) * self.metres);
        let half = self.depth.half;

        Aabb::new(
            vector(DVec3::new(left, foot, -half)),
            vector(DVec3::new(right, top, half)),
        )
        .transform_by(stands)
    }
}

impl Columns {
    pub fn of(paving: &Paving) -> Self {
        let wide = paving.tiles.wide();
        let stretches: Vec<Range<usize>> = (0..wide)
            .step_by(TILES_ALONG_A_BLOCK)
            .map(|from| from..(from + TILES_ALONG_A_BLOCK).min(wide))
            .collect();

        let runs: Vec<Vec<Run>> = stretches
            .into_par_iter()
            .flat_map_iter(|columns| paving.runs_down(columns))
            .collect();

        Self {
            fills: filled_by(&runs),
            runs,
            stirred: BTreeMap::new(),
        }
    }

    pub fn turn(&mut self, paving: &Paving, cells: &[[usize; 2]]) {
        let turned: BTreeSet<usize> = cells.iter().map(|[column, _]| *column).collect();

        for column in turned {
            let after = paving
                .runs_down(column..column + 1)
                .pop()
                .unwrap_or_default();
            let before = &self.runs[column];

            let unlike = |some: &[Run], others: &[Run]| {
                some.iter()
                    .filter(|run| !others.contains(run))
                    .copied()
                    .reduce(Run::and)
            };
            let stirred = unlike(before, &after)
                .into_iter()
                .chain(unlike(&after, before))
                .reduce(Run::and);

            self.stirred
                .extend(stirred.into_iter().map(|run| (column, run)));
            self.runs[column] = after;
        }

        self.fills = filled_by(&self.runs);
    }

    fn at_or_below(&self, column: usize, row: usize) -> Option<Run> {
        let runs = self.runs.get(column)?;

        runs.get(runs.partition_point(|run| run.foot <= row))
            .copied()
    }

    fn level_with(&self, column: usize, top: usize) -> Option<Run> {
        self.at_or_below(column, top).filter(|run| run.top == top)
    }
}

impl Pool<'_> {
    pub const fn standing_at(self, stands: Pose) -> Self {
        Self { stands, ..self }
    }

    pub fn reaches(&self) -> Aabb {
        self.paving.around(&self.stands, self.fills)
    }

    fn in_tiles(&self, at: DVec3) -> DVec3 {
        wide(self.stands.inverse_transform_point(vector(at))) / self.paving.metres
    }

    pub fn holds(&self, at: DVec3) -> bool {
        let at = self.in_tiles(at);

        let is_in_the_map = (0.0..self.paving.tiles.wide() as f64).contains(&at.x)
            && (0.0..self.paving.tiles.high() as f64).contains(&-at.y)
            && at.z.abs() * self.paving.metres <= self.paving.depth.half;

        if !is_in_the_map {
            return false;
        }

        let (column, row) = (at.x as usize, -at.y as usize);

        let [along, up] = [at.x - column as f64, at.y + row as f64 + 1.0];

        self.paving.filled_at([column, row]).is_filled_at(along, up)
    }

    pub fn level_at(&self, at: DVec3) -> Option<Level> {
        let rises = wide(self.stands.rotation.inverse() * vector(DVec3::Y));

        if rises.y > 1.0 - LEANS_LESS_THAN_IS_UPRIGHT {
            let (column, run) = self.run_at_or_below(at)?;

            return Some(self.level_of(column, run));
        }

        let (column, run) = self.run_at_or_below(self.straight_down_in_it(at)?)?;

        Some(self.level_of_a_leaning_sheet(rises, column, run))
    }

    fn run_at_or_below(&self, at: DVec3) -> Option<(usize, Run)> {
        let at = self.in_tiles(at);

        if at.x < 0.0 {
            return None;
        }

        let (column, row) = (at.x as usize, (-at.y).max(0.0) as usize);

        Some((column, self.columns.at_or_below(column, row)?))
    }

    fn straight_down_in_it(&self, at: DVec3) -> Option<DVec3> {
        let reaches = self.reaches();
        let mut under = at.with_y(at.y.min(reaches.maxs.y));

        while under.y > reaches.mins.y {
            if self.holds(under) {
                return Some(under);
            }

            under.y -= self.paving.metres * TILES_GONE_DOWN_AT_ONCE;
        }

        None
    }

    fn up_to(&self, column: usize, run: Run) -> f64 {
        let filled = self.paving.filled_at([column, run.top]).filled_up_to();

        (filled - 1.0 - run.top as f64) * self.paving.metres
    }

    fn level_of(&self, column: usize, run: Run) -> Level {
        let stands = self.stands.translation.y;

        Level {
            bottom: stands - run.foot as f64 * self.paving.metres,
            still: stands + self.up_to(column, run),
        }
    }

    fn level_of_a_leaning_sheet(&self, rises: DVec3, column: usize, run: Run) -> Level {
        let stands = self.stands.translation.y;
        let deep = rises.z.abs() * self.paving.depth.half;

        let beside = |column: usize| Some((column, self.columns.level_with(column, run.top)?));
        let left = (0..column).rev().map_while(beside);
        let right = (column + 1..).map_while(beside);

        left.chain(right)
            .chain([(column, run)])
            .flat_map(|(column, run)| {
                let up = [
                    self.up_to(column, run),
                    -(run.foot as f64) * self.paving.metres,
                ];

                [column, column + 1]
                    .map(|column| column as f64 * self.paving.metres * rises.x)
                    .into_iter()
                    .flat_map(move |across| up.map(|up| stands + across + up * rises.y))
            })
            .fold(
                Level {
                    bottom: f64::INFINITY,
                    still: f64::NEG_INFINITY,
                },
                |level, corner| Level {
                    bottom: level.bottom.min(corner - deep),
                    still: level.still.max(corner + deep),
                },
            )
    }
}

impl Tiled {
    pub fn pool(&self, whose: Entity, stands: Pose) -> Option<Pool<'_>> {
        let columns = self.water.as_ref()?;

        Some(Pool {
            paving: &self.paving,
            columns,
            fills: columns.fills?,
            whose,
            stands,
            meets: self.meets,
        })
    }

    pub fn takes_what_was_stirred(&mut self, stands: Pose) -> Vec<Aabb> {
        let Some(water) = &mut self.water else {
            return Vec::new();
        };
        let stirred: Vec<(usize, Run)> = mem::take(&mut water.stirred).into_iter().collect();

        stirred
            .chunk_by(|(one, _), (other, _)| one + 1 == *other)
            .filter_map(|beside| {
                let run = beside.iter().map(|(_, run)| *run).reduce(Run::and)?;
                let (first, last) = (beside.first()?.0, beside.last()?.0);

                Some(
                    self.paving
                        .around(&stands, [[first, run.top], [last + 1, run.foot]]),
                )
            })
            .collect()
    }
}
