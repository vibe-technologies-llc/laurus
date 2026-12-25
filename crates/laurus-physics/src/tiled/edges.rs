use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ops::RangeInclusive,
};

use glam::DVec2;
use laurus_scene::{Edges, Side, Weave, leans_alike};

use super::{BlockAt, TILES_ALONG_A_BLOCK};
use crate::{outline::TILES_A_WALL_BEGINS_BELOW_A_PLATFORM, plane::GoesOn};

const PARTS_OF_A_TILE: f64 = 4096.0;
const PARTS_OF_A_LEAN: f64 = 1.0e9;
const PAST_AN_END: f64 = 1e-6;

type Corner = [i64; 2];

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct End {
    at: Corner,
    kind: Kind,
    leans: [i64; 2],
    begins: bool,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Level,
    Upright,
    Leaning,
    Platform,
}

#[derive(Clone, Debug, PartialEq)]
struct Run {
    kind: Kind,
    side: Side,
    leans: Vec<Side>,
}

#[derive(Default)]
pub struct Runs {
    weave: Weave,
    runs: Vec<Option<Run>>,
    let_go: Vec<usize>,
    at_corners: HashMap<Corner, Vec<usize>>,
    in_blocks: HashMap<BlockAt, Vec<usize>>,
    changed: HashSet<BlockAt>,
    ends_changed: HashMap<End, i64>,
}

#[derive(Default)]
pub struct Begun {
    pub sides: Vec<Side>,
    pub beyond: Vec<GoesOn>,
    pub platforms: Vec<Side>,
}

fn corner_at(at: DVec2) -> Corner {
    (at * PARTS_OF_A_TILE)
        .to_array()
        .map(|along| along.round() as i64)
}

fn block_of(weave: Weave, at: DVec2) -> BlockAt {
    weave
        .cell_over(at)
        .map(|along| along.max(0) as usize / TILES_ALONG_A_BLOCK)
}

fn ends_within([from, to]: Side) -> [DVec2; 2] {
    let along = (to - from).normalize_or_zero();
    let inward = along.perp();

    [from + along * PAST_AN_END, to - along * PAST_AN_END].map(|end| end + inward * PAST_AN_END)
}

fn between(one: usize, other: usize) -> RangeInclusive<usize> {
    one.min(other)..=one.max(other)
}

fn blocks_passed(weave: Weave, side: Side) -> impl Iterator<Item = BlockAt> {
    let [first, last] = ends_within(side).map(|end| block_of(weave, end));

    between(first[0], last[0])
        .flat_map(move |across| between(first[1], last[1]).map(move |down| [across, down]))
}

impl Run {
    fn new(kind: Kind, side: Side) -> Self {
        Self {
            kind,
            side,
            leans: if kind == Kind::Leaning {
                vec![side]
            } else {
                Vec::new()
            },
        }
    }

    fn leaning(leans: Vec<Side>) -> Option<Self> {
        let side = [leans.first()?[0], leans.last()?[1]];

        Some(Self {
            kind: Kind::Leaning,
            side,
            leans,
        })
    }

    fn ends(&self) -> [End; 2] {
        let along = (self.side[1] - self.side[0]).normalize_or_zero();
        let leans = (along * PARTS_OF_A_LEAN)
            .to_array()
            .map(|along| along.round() as i64);

        [(self.side[0], true), (self.side[1], false)].map(|(at, begins)| End {
            at: corner_at(at),
            kind: self.kind,
            leans,
            begins,
        })
    }

    fn begins_in(&self, weave: Weave) -> BlockAt {
        let begins = self.leans.first().copied().unwrap_or(self.side);

        block_of(weave, ends_within(begins)[0])
    }

    fn passes(&self, weave: Weave) -> BTreeSet<BlockAt> {
        if self.leans.is_empty() {
            blocks_passed(weave, self.side).collect()
        } else {
            self.leans
                .iter()
                .flat_map(|lean| blocks_passed(weave, *lean))
                .collect()
        }
    }

    fn goes_on_as(&self, next: &Self) -> bool {
        let last = self.leans.last().copied().unwrap_or(self.side);
        let first = next.leans.first().copied().unwrap_or(next.side);

        self.kind == next.kind
            && corner_at(last[1]) == corner_at(first[0])
            && leans_alike(last, first)
    }

    fn joined_to(mut self, next: Self) -> Self {
        self.side[1] = next.side[1];
        self.leans.extend(next.leans);
        self
    }

    fn holds(&self, kind: Kind, side: Side) -> bool {
        if self.kind != kind {
            return false;
        }

        if kind == Kind::Leaning {
            return self.leans.contains(&side);
        }

        let along = (self.side[1] - self.side[0]).normalize_or_zero();
        let far = |at: DVec2| (at - self.side[0]).dot(along);
        let is_in_line = (side[0] - self.side[0]).perp_dot(along).abs() < PAST_AN_END;

        is_in_line
            && far(side[0]) > -PAST_AN_END
            && far(side[1]) > far(side[0])
            && far(side[1]) < far(self.side[1]) + PAST_AN_END
    }

    fn without(self, side: Side) -> Vec<Self> {
        if self.kind == Kind::Leaning {
            return self
                .leans
                .split(|lean| *lean == side)
                .filter_map(|leans| Self::leaning(leans.to_vec()))
                .collect();
        }

        [[self.side[0], side[0]], [side[1], self.side[1]]]
            .into_iter()
            .filter(|[from, to]| corner_at(*from) != corner_at(*to))
            .map(|side| Self::new(self.kind, side))
            .collect()
    }
}

fn each_of(edges: &Edges) -> impl Iterator<Item = (Kind, Side)> {
    let of = |kind: Kind, sides: &[Side]| {
        sides
            .iter()
            .map(move |side| (kind, *side))
            .collect::<Vec<_>>()
    };

    of(Kind::Level, &edges.levels)
        .into_iter()
        .chain(of(Kind::Upright, &edges.uprights))
        .chain(of(Kind::Leaning, &edges.leaning))
        .chain(of(Kind::Platform, &edges.platforms))
}

fn told_apart(kind: Kind, side: Side) -> (Kind, [Corner; 2]) {
    (kind, side.map(corner_at))
}

impl Runs {
    pub fn of(weave: Weave, edges: &[Edges]) -> Self {
        let mut runs = Self {
            weave,
            ..Self::default()
        };

        for (kind, side) in edges.iter().flat_map(each_of) {
            runs.adds(kind, side);
        }

        runs.changed.clear();
        runs.ends_changed.clear();
        runs
    }

    fn marks(&mut self, run: &Run, comes: bool) {
        self.changed.insert(run.begins_in(self.weave));

        for end in run.ends() {
            *self.ends_changed.entry(end).or_default() += if comes { 1 } else { -1 };
        }
    }

    fn keeps(&mut self, run: Run) {
        let at = self.let_go.pop().unwrap_or_else(|| {
            self.runs.push(None);
            self.runs.len() - 1
        });

        self.marks(&run, true);

        for corner in run.side.map(corner_at) {
            self.at_corners.entry(corner).or_default().push(at);
        }

        for block in run.passes(self.weave) {
            self.in_blocks.entry(block).or_default().push(at);
        }

        self.runs[at] = Some(run);
    }

    fn lets_go_of(&mut self, at: usize) -> Option<Run> {
        let run = self.runs[at].take()?;

        self.marks(&run, false);

        for corner in run.side.map(corner_at) {
            if let Some(there) = self.at_corners.get_mut(&corner) {
                there.retain(|other| *other != at);

                if there.is_empty() {
                    self.at_corners.remove(&corner);
                }
            }
        }

        for block in run.passes(self.weave) {
            if let Some(there) = self.in_blocks.get_mut(&block) {
                there.retain(|other| *other != at);

                if there.is_empty() {
                    self.in_blocks.remove(&block);
                }
            }
        }

        self.let_go.push(at);
        Some(run)
    }

    fn found(&self, among: Option<&Vec<usize>>, is_one: impl Fn(&Run) -> bool) -> Option<usize> {
        among?
            .iter()
            .copied()
            .find(|at| self.runs[*at].as_ref().is_some_and(&is_one))
    }

    fn adds(&mut self, kind: Kind, side: Side) {
        let mut run = Run::new(kind, side);

        let before = self.found(self.at_corners.get(&corner_at(side[0])), |other| {
            other.goes_on_as(&run)
        });

        if let Some(before) = before.and_then(|before| self.lets_go_of(before)) {
            run = before.joined_to(run);
        }

        let after = self.found(self.at_corners.get(&corner_at(side[1])), |other| {
            run.goes_on_as(other)
        });

        if let Some(after) = after.and_then(|after| self.lets_go_of(after)) {
            run = run.joined_to(after);
        }

        self.keeps(run);
    }

    fn cuts(&mut self, kind: Kind, side: Side) {
        let block = block_of(self.weave, ends_within(side)[0]);
        let holds = self.found(self.in_blocks.get(&block), |run| run.holds(kind, side));

        if let Some(run) = holds.and_then(|run| self.lets_go_of(run)) {
            for left in run.without(side) {
                self.keeps(left);
            }
        }
    }

    pub fn turns(&mut self, before: &Edges, after: &Edges) {
        let sides = |edges: &Edges| -> HashSet<(Kind, [Corner; 2])> {
            each_of(edges)
                .map(|(kind, side)| told_apart(kind, side))
                .collect()
        };
        let (were, are) = (sides(before), sides(after));

        for (kind, side) in each_of(before) {
            if !are.contains(&told_apart(kind, side)) {
                self.cuts(kind, side);
            }
        }

        for (kind, side) in each_of(after) {
            if !were.contains(&told_apart(kind, side)) {
                self.adds(kind, side);
            }
        }
    }

    pub fn takes_what_changed(&mut self) -> BTreeSet<BlockAt> {
        let mut changed: BTreeSet<BlockAt> = self.changed.drain().collect();

        for (end, _) in self.ends_changed.drain().filter(|(_, more)| *more != 0) {
            let there = self.at_corners.get(&end.at).into_iter().flatten();

            changed.extend(
                there.filter_map(|at| Some(self.runs[*at].as_ref()?.begins_in(self.weave))),
            );
        }

        changed
    }

    fn at_corner(&self, corner: Corner) -> impl Iterator<Item = &Run> {
        self.at_corners
            .get(&corner)
            .into_iter()
            .flatten()
            .filter_map(|at| self.runs[*at].as_ref())
    }

    fn as_it_is_felt(&self, run: &Run) -> Side {
        let [from, to] = run.side;

        if run.kind != Kind::Upright {
            return run.side;
        }

        let top = if from.y > to.y { from } else { to };
        let ends_at_a_platform = self
            .at_corner(corner_at(top))
            .any(|run| run.kind == Kind::Platform);

        if ends_at_a_platform {
            run.side.map(|end| {
                if end == top {
                    end - DVec2::Y * TILES_A_WALL_BEGINS_BELOW_A_PLATFORM
                } else {
                    end
                }
            })
        } else {
            run.side
        }
    }

    pub fn begun_in(&self, block: BlockAt, laid: impl Fn(DVec2) -> DVec2) -> Begun {
        let mut runs: Vec<&Run> = self
            .in_blocks
            .get(&block)
            .into_iter()
            .flatten()
            .filter_map(|at| self.runs[*at].as_ref())
            .filter(|run| run.begins_in(self.weave) == block)
            .collect();

        runs.sort_by_key(|run| told_apart(run.kind, run.side));

        let mut begun = Begun::default();
        let mut beyond = BTreeMap::new();

        for run in runs {
            if run.kind == Kind::Platform {
                begun.platforms.push(run.side);

                continue;
            }

            let felt = self.as_it_is_felt(run);

            begun.sides.push(felt);

            for (end, felt) in run.side.into_iter().zip(felt) {
                let others = self.at_corner(corner_at(end)).filter(|other| {
                    other.kind != Kind::Platform && other.begins_in(self.weave) != block
                });

                for other in others {
                    let side = self.as_it_is_felt(other);
                    let [from_there, to_there] = side.map(|end| corner_at(end) == corner_at(felt));
                    let in_metres = side.map(&laid);
                    let told = told_apart(other.kind, side);

                    if from_there {
                        beyond.insert((told, false), GoesOn::After(in_metres));
                    }

                    if to_there {
                        beyond.insert((told, true), GoesOn::Before(in_metres));
                    }
                }
            }
        }

        begun.beyond = beyond.into_values().collect();
        begun
    }

    pub fn blocks(&self) -> BTreeSet<BlockAt> {
        self.runs
            .iter()
            .flatten()
            .map(|run| run.begins_in(self.weave))
            .collect()
    }
}
