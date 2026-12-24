use std::ops::Range;

use glam::{DVec2, DVec3};

use crate::{
    filling::Shape,
    footing::{Footing, Underfoot},
    ladders::ladder_of,
    mesh::{Join, Spot},
    runs::past_the_ends_of,
    section::{Filled, LEVEL_WITHIN, Rows, as_one, cut_by_the_plane, filled_by},
    stride::{METRES_OF_A_TILE, Stride},
    tile::{Edge, Polygon, Side, Tile, TileAt},
};

const CELLS_ACROSS_A_RADIUS: f64 = 4.0;
const FEWEST_CELLS_OF_A_TILE: f64 = 64.0;
const MOST_CELLS_OF_A_TILE: f64 = 1024.0;
const RADII_KEPT_FROM_AN_EDGE: f64 = 0.5;
const HALF_AS_DEEP: f64 = 0.1;
const WANDERS_FROM_THE_GROUND_BY: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Top {
    pub column: usize,
    pub height: f64,
    pub is_passed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ladder {
    pub least: DVec2,
    pub most: DVec2,
}

pub(crate) struct Profile<'a> {
    pub stride: &'a Stride,
    pub rows: Rows,
    pub tops: Vec<Top>,
    pub runs: Vec<Vec<usize>>,
    pub ladders: Vec<Ladder>,
    within: Range<usize>,
    solids: Vec<Vec<Filled>>,
    passed: Vec<Vec<Filled>>,
    begins: Vec<usize>,
    rightward: Vec<Vec<usize>>,
    leftward: Vec<Vec<usize>>,
    run_of: Vec<Option<usize>>,
}

#[derive(Clone, Copy)]
struct Ends {
    first: u32,
    last: u32,
}

impl Ladder {
    fn goes_on_as(&self, other: &Self) -> bool {
        let is_in_line = (self.least.x - other.least.x).abs() <= LEVEL_WITHIN
            && (self.most.x - other.most.x).abs() <= LEVEL_WITHIN;

        is_in_line
            && self.least.y <= other.most.y + LEVEL_WITHIN
            && other.least.y <= self.most.y + LEVEL_WITHIN
    }

    pub fn middle(&self) -> f64 {
        self.least.x.midpoint(self.most.x)
    }
}

fn ladders_among(shapes: &[Shape]) -> Vec<Ladder> {
    let mut ladders: Vec<Ladder> = shapes
        .iter()
        .filter(|shape| shape.is_in_front)
        .flat_map(|shape| {
            if shape.filled_with.is_empty() {
                let sides = cut_by_the_plane(&shape.triangles);

                vec![sides.into_iter().flatten().collect()]
            } else {
                shape.filled_with.clone()
            }
        })
        .filter_map(|corners: Vec<DVec2>| {
            Some(Ladder {
                least: corners.iter().copied().reduce(DVec2::min)?,
                most: corners.into_iter().reduce(DVec2::max)?,
            })
        })
        .collect();

    ladders.sort_by(|one, other| {
        (one.least.x.total_cmp(&other.least.x)).then(one.least.y.total_cmp(&other.least.y))
    });

    let mut whole: Vec<Ladder> = Vec::with_capacity(ladders.len());

    for one in ladders {
        match whole.iter_mut().find(|ladder| ladder.goes_on_as(&one)) {
            Some(ladder) => {
                ladder.least = ladder.least.min(one.least);
                ladder.most = ladder.most.max(one.most);
            }

            None => whole.push(one),
        }
    }

    whole
}

fn nearest_to(height: f64, among: Range<usize>, tops: &[Top]) -> Option<usize> {
    among.min_by(|one, other| {
        let apart = |index: usize| (tops[index].height - height).abs();

        apart(*one).total_cmp(&apart(*other))
    })
}

fn simplified(points: &[DVec2], kept: &mut Vec<DVec2>) {
    let [first, .., last] = points else {
        return;
    };

    let along = *last - *first;
    let apart = |at: &DVec2| {
        let share = (at.x - first.x) / along.x.max(f64::EPSILON);

        (at.y - (first.y + along.y * share)).abs()
    };

    let furthest = points
        .iter()
        .enumerate()
        .skip(1)
        .take(points.len() - 2)
        .map(|(index, at)| (index, apart(at)))
        .max_by(|(_, one), (_, other)| one.total_cmp(other))
        .filter(|(_, apart)| *apart > WANDERS_FROM_THE_GROUND_BY);

    match furthest {
        Some((index, _)) => {
            simplified(&points[..=index], kept);
            simplified(&points[index..], kept);
        }

        None => kept.push(*last),
    }
}

impl<'a> Profile<'a> {
    pub fn of(at: TileAt, stride: &'a Stride, shapes: &[Shape]) -> Self {
        let in_a_tile = (METRES_OF_A_TILE * CELLS_ACROSS_A_RADIUS
            / stride.radius.max(f64::EPSILON))
        .round()
        .clamp(FEWEST_CELLS_OF_A_TILE, MOST_CELLS_OF_A_TILE);
        let across = METRES_OF_A_TILE / in_a_tile;
        let border = (stride.reach_past_a_tile() / across).ceil();

        let within = border as usize..(border + in_a_tile) as usize;
        let rows = Rows {
            begins: at.least().x - border * across,
            across,
            count: within.end + within.start,
        };

        let mut solids: Vec<Vec<Filled>> = vec![Vec::new(); rows.count];

        let mut passed = solids.clone();

        for shape in shapes.iter().filter(|shape| !shape.is_in_front) {
            let sides = cut_by_the_plane(&shape.triangles);
            let whole = filled_by(shape, &sides, &rows);
            let kept = if shape.is_passed_from_below {
                &mut passed
            } else {
                &mut solids
            };

            for (kept, filled) in kept.iter_mut().zip(whole) {
                kept.extend(filled);
            }
        }

        let ladders = ladders_among(shapes);

        for ladder in &ladders {
            for (row, passed) in passed.iter_mut().enumerate() {
                if (ladder.least.x..ladder.most.x).contains(&rows.middle(row)) {
                    passed.push(Filled {
                        least: ladder.least.y,
                        most: ladder.most.y,
                        steep: 0.0,
                    });
                }
            }
        }

        let mut profile = Self {
            stride,
            rows,
            tops: Vec::new(),
            runs: Vec::new(),
            ladders,
            within,
            solids: solids
                .into_iter()
                .map(|filled| as_one(filled, LEVEL_WITHIN))
                .collect(),
            passed,
            begins: Vec::new(),
            rightward: Vec::new(),
            leftward: Vec::new(),
            run_of: Vec::new(),
        };

        profile.finds_where_one_stands();
        profile.ties_what_goes_on();
        profile.parts_into_runs();
        profile
    }

    pub fn is_within(&self, column: usize) -> bool {
        self.within.contains(&column)
    }

    pub fn tops_in(&self, column: usize) -> Range<usize> {
        self.begins[column]..self.begins[column + 1]
    }

    pub fn solids_in(&self, column: usize) -> &[Filled] {
        &self.solids[column]
    }

    pub fn run_of(&self, top: usize) -> Option<usize> {
        self.run_of[top]
    }

    pub fn highest_under(&self, column: usize, height: f64) -> Option<f64> {
        self.solids[column]
            .iter()
            .chain(&self.passed[column])
            .map(|filled| filled.most)
            .filter(|most| *most <= height)
            .reduce(f64::max)
    }

    fn columns_of_a_radius(&self) -> usize {
        (self.stride.radius / self.rows.across - LEVEL_WITHIN).ceil() as usize
    }

    pub fn has_room(&self, column: usize, height: f64, up_to: f64) -> bool {
        let beside = self.columns_of_a_radius();
        let last = (column + beside).min(self.rows.count - 1);

        (column.saturating_sub(beside)..=last).all(|other| {
            let far = other.abs_diff(column) as f64 * self.rows.across;
            let passes_over = height + self.stride.lift_over(far) + LEVEL_WITHIN;

            self.solids[other]
                .iter()
                .all(|solid| solid.most <= passes_over || solid.least >= up_to)
        })
    }

    fn finds_where_one_stands(&mut self) {
        let steepest = self.stride.slope.to_radians().tan();

        let mut tops: Vec<Top> = Vec::new();
        let mut begins = vec![0];

        for column in 0..self.rows.count {
            let is_in_a_solid = |height: f64| {
                self.solids[column].iter().any(|solid| {
                    solid.least < height + LEVEL_WITHIN && height < solid.most + LEVEL_WITHIN
                })
            };

            let whole = self.solids[column].iter().map(|solid| (solid, false));
            let passed = self.passed[column]
                .iter()
                .filter(|platform| !is_in_a_solid(platform.most))
                .map(|platform| (platform, true));

            let mut here: Vec<Top> = whole
                .chain(passed)
                .filter(|(filled, _)| filled.steep <= steepest)
                .map(|(filled, is_passed)| Top {
                    column,
                    height: filled.most,
                    is_passed,
                })
                .filter(|top| self.has_room(column, top.height, top.height + self.stride.height))
                .collect();

            here.sort_by(|one, other| one.height.total_cmp(&other.height));
            here.dedup_by(|one, other| (one.height - other.height).abs() <= LEVEL_WITHIN);

            tops.extend(here);
            begins.push(tops.len());
        }

        self.tops = tops;
        self.begins = begins;
    }

    fn ties_what_goes_on(&mut self) {
        let most = self.stride.lift_over(self.rows.across) + LEVEL_WITHIN;

        self.rightward = vec![Vec::new(); self.tops.len()];
        self.leftward = vec![Vec::new(); self.tops.len()];

        for column in 1..self.rows.count {
            let (left, right) = (self.tops_in(column - 1), self.tops_in(column));

            for one in left.clone() {
                for other in right.clone() {
                    let (from, to) = (self.tops[one].height, self.tops[other].height);

                    let is_nearest = nearest_to(from, right.clone(), &self.tops) == Some(other)
                        || nearest_to(to, left.clone(), &self.tops) == Some(one);

                    if is_nearest && (from - to).abs() <= most {
                        self.rightward[one].push(other);
                        self.leftward[other].push(one);
                    }
                }
            }
        }
    }

    fn goes_on(&self, top: usize) -> Option<usize> {
        match *self.rightward[top].as_slice() {
            [next] if self.leftward[next].len() == 1 => Some(next),
            _ => None,
        }
    }

    fn is_a_ledge(&self, top: usize, beside: Option<usize>) -> bool {
        let Some(beside) = beside.filter(|beside| *beside < self.rows.count) else {
            return false;
        };
        let height = self.tops[top].height;

        let is_level = |filled: &Filled| (filled.most - height).abs() <= self.stride.step;
        let stands_there = |solid: &Filled| {
            solid.least < height + self.stride.height && solid.most > height - self.stride.step
        };

        !self.solids[beside].iter().any(stands_there) && !self.passed[beside].iter().any(is_level)
    }

    fn parts_into_runs(&mut self) {
        let kept_off =
            (self.stride.radius * RADII_KEPT_FROM_AN_EDGE / self.rows.across).round() as usize;

        for first in 0..self.tops.len() {
            let is_gone_on_to = matches!(
                *self.leftward[first].as_slice(),
                [before] if self.goes_on(before) == Some(first)
            );

            if is_gone_on_to {
                continue;
            }

            let mut run: Vec<usize> =
                std::iter::successors(Some(first), |top| self.goes_on(*top)).collect();

            let last = run[run.len() - 1];
            let most = kept_off.min((run.len() - 1) / 2);
            let column = |top: usize| self.tops[top].column;

            let after =
                self.rightward[last].is_empty() && self.is_a_ledge(last, Some(column(last) + 1));
            let before = self.leftward[first].is_empty()
                && self.is_a_ledge(first, column(first).checked_sub(1));

            if after {
                run.truncate(run.len() - most);
            }

            if before {
                run.drain(..most);
            }

            self.runs.push(run);
        }

        self.run_of = vec![None; self.tops.len()];

        for (index, run) in self.runs.iter().enumerate() {
            for top in run {
                self.run_of[*top] = Some(index);
            }
        }
    }

    pub fn place_of(&self, top: usize) -> DVec3 {
        let Top { column, height, .. } = self.tops[top];

        DVec3::new(self.rows.middle(column), height, 0.0)
    }

    fn highest_of(&self, among: &[usize]) -> Option<usize> {
        among
            .iter()
            .copied()
            .max_by(|one, other| self.tops[*one].height.total_cmp(&self.tops[*other].height))
    }

    fn outline_of(&self, piece: &[usize]) -> Vec<DVec2> {
        let edge = |top: usize, tied: &[usize], columns_on: usize| {
            let Top { column, height, .. } = self.tops[top];
            let beside = self
                .highest_of(tied)
                .map_or(height, |tied| height.midpoint(self.tops[tied].height));

            DVec2::new(
                self.rows.begins + (column + columns_on) as f64 * self.rows.across,
                beside,
            )
        };

        let (first, last) = (piece[0], piece[piece.len() - 1]);

        let points: Vec<DVec2> = std::iter::once(edge(first, &self.leftward[first], 0))
            .chain(piece.iter().map(|top| self.place_of(*top).truncate()))
            .chain(std::iter::once(edge(last, &self.rightward[last], 1)))
            .collect();
        let mut kept = vec![points[0]];

        simplified(&points, &mut kept);
        kept
    }

    fn footing_of(&self, top: usize, underfoot: Option<Underfoot<'_>>) -> Footing {
        underfoot.map_or(Footing::PLAIN, |underfoot| underfoot(self.place_of(top)))
    }

    fn lays(&self, tile: &mut Tile, piece: &[usize], underfoot: Option<Underfoot<'_>>) -> Ends {
        let (from, to) = (piece[0], piece[piece.len() - 1]);

        let is_at_the_west =
            self.tops[from].column == self.within.start && !self.leftward[from].is_empty();
        let is_at_the_east =
            self.tops[to].column + 1 == self.within.end && !self.rightward[to].is_empty();

        let of_a_kind: Vec<(usize, Footing)> = piece
            .iter()
            .map(|top| (*top, self.footing_of(*top, underfoot)))
            .collect();
        let stretches: Vec<([DVec2; 2], Footing)> = of_a_kind
            .chunk_by(|(_, one), (_, other)| one == other)
            .flat_map(|stretch| {
                let tops: Vec<usize> = stretch.iter().map(|(top, _)| *top).collect();

                self.outline_of(&tops)
                    .windows(2)
                    .map(|ends| ([ends[0], ends[1]], stretch[0].1))
                    .collect::<Vec<_>>()
            })
            .collect();
        let first = tile.polygons.len() as u32;

        let last = first + stretches.len() as u32 - 1;

        for (index, ([west, east], footing)) in stretches.into_iter().enumerate() {
            let polygon = first + index as u32;
            let corners = tile.corners.len() as u32;

            let ring = [
                west.extend(-HALF_AS_DEEP),
                east.extend(-HALF_AS_DEEP),
                east.extend(HALF_AS_DEEP),
                west.extend(HALF_AS_DEEP),
            ];
            let side = |is_the_end: bool, goes_on: bool, edge: Edge, next: u32| match (
                is_the_end, goes_on,
            ) {
                (false, _) => Side::Within(next),
                (true, true) => Side::Border(edge),
                (true, false) => Side::Wall,
            };

            tile.corners.extend(ring);
            tile.polygons.push(Polygon {
                corners: (corners..corners + 4).collect(),
                sides: vec![
                    Side::Wall,
                    side(polygon == last, is_at_the_east, Edge::East, polygon + 1),
                    Side::Wall,
                    side(
                        polygon == first,
                        is_at_the_west,
                        Edge::West,
                        polygon.saturating_sub(1),
                    ),
                ],
                middle: west.midpoint(east).extend(0.0),
                least: ring.into_iter().fold(DVec3::INFINITY, DVec3::min),
                most: ring.into_iter().fold(DVec3::NEG_INFINITY, DVec3::max),
                footing,
            });
        }

        Ends { first, last }
    }

    fn forks(&self, at: TileAt, tile: &Tile, laid: &[Option<Ends>]) -> Vec<(u32, Join)> {
        const EAST: usize = 1;
        const WEST: usize = 3;

        let laid_at = |top: usize| {
            self.run_of[top]
                .filter(|_| self.is_within(self.tops[top].column))
                .and_then(|run| laid[run])
        };
        let join = |from: u32, side: usize, to: u32| {
            let join = Join {
                side,
                to: Spot {
                    tile: at,
                    polygon: to,
                },
                between: tile.side(from, side),
            };

            (from, join)
        };
        let mut forks = Vec::new();

        for run in &self.runs {
            let last = run[run.len() - 1];

            for next in &self.rightward[last] {
                let (Some(one), Some(other)) = (laid_at(last), laid_at(*next)) else {
                    continue;
                };

                if self.highest_of(&self.rightward[last]) == Some(*next) {
                    forks.push(join(one.last, EAST, other.first));
                }

                if self.highest_of(&self.leftward[*next]) == Some(last) {
                    forks.push(join(other.first, WEST, one.last));
                }
            }
        }

        forks
    }
}

pub(crate) fn seen_from_the_side(
    at: TileAt,
    stride: &Stride,
    shapes: &[Shape],
    underfoot: Option<Underfoot<'_>>,
) -> Tile {
    let profile = Profile::of(at, stride, shapes);
    let mut tile = Tile {
        at,
        ..Tile::default()
    };

    let laid: Vec<Option<Ends>> = profile
        .runs
        .iter()
        .map(|run| {
            let piece: Vec<usize> = run
                .iter()
                .copied()
                .filter(|top| profile.is_within(profile.tops[*top].column))
                .collect();

            (!piece.is_empty()).then(|| profile.lays(&mut tile, &piece, underfoot))
        })
        .collect();

    tile.forks = profile.forks(at, &tile, &laid);
    tile.links = shapes
        .iter()
        .filter(|shape| !shape.is_in_front)
        .flat_map(|shape| ladder_of(shape, at, stride))
        .chain(past_the_ends_of(&profile))
        .collect();
    tile
}
