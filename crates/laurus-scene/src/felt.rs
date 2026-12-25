#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use glam::DVec2;

use crate::{
    feels::{Feel, Feels},
    kinds::Sides,
    lattice::{Lattice, Weave},
    tiles::{Lie, Tiles},
};

const PARTS_OF_A_TILE: f64 = 4096.0;
const LEANS_ALIKE_WITHIN: f64 = 1e-3;

pub type Side = [DVec2; 2];

#[derive(Clone, Debug, PartialEq)]
pub enum Bulk {
    Box([DVec2; 2]),
    Wedge(Vec<DVec2>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeltTiles {
    pub sides: Vec<Side>,
    pub bulks: Vec<Bulk>,
    pub platforms: Vec<Side>,
    pub ladders: Vec<[DVec2; 2]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edges {
    pub levels: Vec<Side>,
    pub uprights: Vec<Side>,
    pub leaning: Vec<Side>,
    pub platforms: Vec<Side>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filled {
    As(Feel),
    Against([DVec2; 4]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Bottom,
    Top,
}

struct Cells {
    weave: Weave,
    from: [usize; 2],
    wide: usize,
    high: usize,
    filled: Vec<Filled>,
}

#[derive(Default)]
struct Joined {
    sides: Vec<Side>,
}

type Share = [f64; 2];

const NOTHING: Share = [0.0, 0.0];
const ALL: Share = [0.0, 1.0];

impl Edge {
    fn of(self, corner: DVec2) -> Option<f64> {
        let (across_it, along_it, lies_at) = match self {
            Self::Left => (corner.x, corner.y, 0.0),
            Self::Right => (corner.x, corner.y, 1.0),
            Self::Bottom => (corner.y, corner.x, 0.0),
            Self::Top => (corner.y, corner.x, 1.0),
        };

        (across_it == lies_at).then_some(along_it)
    }

    const fn facing(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Bottom => Self::Top,
            Self::Top => Self::Bottom,
        }
    }
}

fn covered(corners: &[DVec2; 4], edge: Edge) -> Share {
    let [from, to] = corners
        .iter()
        .filter_map(|corner| edge.of(*corner))
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[from, to], along| {
            [from.min(along), to.max(along)]
        });

    if from < to { [from, to] } else { NOTHING }
}

fn as_corners(feel: Feel) -> Option<[DVec2; 4]> {
    let corners = match feel {
        Feel::Slope([left, right]) => [[0.0, 0.0], [1.0, 0.0], [1.0, right], [0.0, left]],

        Feel::Ceiling([left, right]) => [
            [0.0, 1.0 - left],
            [1.0, 1.0 - right],
            [1.0, 1.0],
            [0.0, 1.0],
        ],

        Feel::Open | Feel::Whole | Feel::Platform | Feel::Ladder => return None,
    };

    Some(corners.map(DVec2::from))
}

impl Filled {
    pub const NOTHING: Self = Self::As(Feel::Open);

    #[must_use]
    pub fn of(feel: Feel, lie: Lie) -> Self {
        let Some(corners) = as_corners(feel).filter(|_| lie != Lie::AS_IT_IS) else {
            return Self::As(feel);
        };
        let mut corners = corners.map(|corner| DVec2::from(lie.moves(corner.to_array())));

        if lie.is_mirrored() {
            corners.reverse();
        }

        let stands_between_its_sides = corners
            .iter()
            .all(|corner| corner.x == 0.0 || corner.x == 1.0);
        let heights = |edge: Edge, bare: f64, from_it: fn(Share) -> f64| {
            let covered = covered(&corners, edge);

            if covered == NOTHING {
                bare
            } else {
                from_it(covered)
            }
        };

        if stands_between_its_sides && covered(&corners, Edge::Bottom) == ALL {
            let shares = [Edge::Left, Edge::Right].map(|side| heights(side, 0.0, |[_, to]| to));

            return Self::As(Feel::Slope(shares).as_it_is_felt());
        }

        if stands_between_its_sides && covered(&corners, Edge::Top) == ALL {
            let shares =
                [Edge::Left, Edge::Right].map(|side| heights(side, 0.0, |[from, _]| 1.0 - from));

            return Self::As(Feel::Ceiling(shares).as_it_is_felt());
        }

        Self::Against(corners)
    }

    #[must_use]
    pub const fn is_filled(&self) -> bool {
        matches!(
            self,
            Self::As(Feel::Whole | Feel::Slope(_) | Feel::Ceiling(_)) | Self::Against(_)
        )
    }

    #[must_use]
    pub fn covers(&self, edge: Edge) -> [f64; 2] {
        let feel = match self {
            Self::Against(corners) => return covered(corners, edge),
            Self::As(feel) => *feel,
        };

        match (feel, edge) {
            (Feel::Whole, _) | (Feel::Slope(_), Edge::Bottom) | (Feel::Ceiling(_), Edge::Top) => {
                ALL
            }

            (Feel::Slope([left, _]), Edge::Left) => [0.0, left],
            (Feel::Slope([_, right]), Edge::Right) => [0.0, right],
            (Feel::Ceiling([left, _]), Edge::Left) => [1.0 - left, 1.0],
            (Feel::Ceiling([_, right]), Edge::Right) => [1.0 - right, 1.0],
            _ => NOTHING,
        }
    }

    #[must_use]
    pub fn holds_up(&self, above: &Self) -> bool {
        let [from, to] = above.covers(Edge::Bottom);
        let [top_from, top_to] = self.covers(Edge::Top);

        from.max(top_from) < to.min(top_to)
    }

    #[must_use]
    pub fn is_filled_at(&self, along: f64, up: f64) -> bool {
        let leans = |[left, right]: Share| left + (right - left) * along;

        match self {
            Self::As(Feel::Whole) => true,
            Self::As(Feel::Slope(rises)) => up <= leans(*rises),
            Self::As(Feel::Ceiling(hangs)) => up >= 1.0 - leans(*hangs),
            Self::As(Feel::Open | Feel::Platform | Feel::Ladder) => false,

            Self::Against(corners) => {
                let at = DVec2::new(along, up);

                (0..corners.len()).all(|from| {
                    let [from, to] = [corners[from], corners[(from + 1) % corners.len()]];

                    (to - from).perp_dot(at - from) >= 0.0
                })
            }
        }
    }

    #[must_use]
    pub fn filled_up_to(&self) -> f64 {
        match self {
            Self::As(Feel::Whole | Feel::Ceiling(_)) => 1.0,
            Self::As(Feel::Slope([left, right])) => left.max(*right),
            Self::As(Feel::Open | Feel::Platform | Feel::Ladder) => 0.0,
            Self::Against(corners) => corners.iter().map(|corner| corner.y).fold(0.0, f64::max),
        }
    }

    fn corners(&self) -> Option<[DVec2; 4]> {
        match self {
            Self::As(feel) => as_corners(*feel),
            Self::Against(corners) => Some(*corners),
        }
    }
}

fn past([from, to]: Share, [other_from, other_to]: Share) -> [Share; 2] {
    if other_from >= other_to {
        return [[from, to], NOTHING];
    }

    [[from, to.min(other_from)], [from.max(other_to), to]]
}

fn key(at: DVec2) -> [i64; 2] {
    (at * PARTS_OF_A_TILE)
        .to_array()
        .map(|along| along.round() as i64)
}

pub fn leans_alike([a, b]: Side, [c, d]: Side) -> bool {
    let (one, other) = ((b - a).normalize_or_zero(), (d - c).normalize_or_zero());

    one.dot(other) > 0.0 && one.perp_dot(other).abs() < LEANS_ALIKE_WITHIN
}

impl Joined {
    fn adds(&mut self, from: DVec2, to: DVec2) {
        if from != to {
            self.sides.push([from, to]);
        }
    }

    fn whole(self) -> Vec<Side> {
        let mut begins: BTreeMap<[i64; 2], Vec<usize>> = BTreeMap::new();

        for (at, [from, _]) in self.sides.iter().enumerate() {
            begins.entry(key(*from)).or_default().push(at);
        }

        let follows: Vec<Option<usize>> = self
            .sides
            .iter()
            .map(|side| {
                begins
                    .get(&key(side[1]))?
                    .iter()
                    .copied()
                    .find(|next| leans_alike(*side, self.sides[*next]))
            })
            .collect();
        let mut is_followed = vec![false; self.sides.len()];

        for next in follows.iter().flatten() {
            is_followed[*next] = true;
        }

        (0..self.sides.len())
            .filter(|at| !is_followed[*at])
            .map(|first| {
                let mut last = first;

                while let Some(next) = follows[last] {
                    last = next;
                }

                [self.sides[first][0], self.sides[last][1]]
            })
            .collect()
    }
}

impl Cells {
    fn of(weave: Weave, tiles: &Tiles, feels: &Feels, from: [usize; 2], to: [usize; 2]) -> Self {
        let [wide, high] = [0, 1].map(|axis| to[axis].saturating_sub(from[axis]) + 2);

        let filled = (0..high)
            .flat_map(|row| (0..wide).map(move |column| [column, row]))
            .map(|[column, row]| {
                let at = |along: usize, axis: usize| (from[axis] + along).checked_sub(1);

                at(column, 0)
                    .zip(at(row, 1))
                    .and_then(|(column, row)| tiles.at(column, row))
                    .map_or(Filled::NOTHING, |tile| {
                        Filled::of(feels.of_tile(tile.number()).as_it_is_felt(), tile.lie())
                    })
            })
            .collect();

        Self {
            weave,
            from,
            wide,
            high,
            filled,
        }
    }

    fn at(&self, column: usize, row: usize) -> &Filled {
        &self.filled[row * self.wide + column]
    }

    fn corner(&self, column: usize, row: usize) -> DVec2 {
        let [left, top] = self.from.map(|from| from as f64);

        DVec2::new(left + column as f64 - 1.0, 1.0 - top - row as f64)
    }

    fn within(&self) -> impl Iterator<Item = [usize; 2]> {
        let columns = self.wide - 1;

        (1..self.high - 1).flat_map(move |row| (1..columns).map(move |column| [column, row]))
    }

    fn cell_of(&self, [column, row]: [usize; 2]) -> [i64; 2] {
        [
            (self.from[0] + column) as i64 - 1,
            (self.from[1] + row) as i64 - 1,
        ]
    }

    fn is_filled_beside(&self, cell: [i64; 2], side: Sides) -> bool {
        let beside = self.weave.beside(cell, side);
        let within = |axis: usize| usize::try_from(beside[axis] + 1 - self.from[axis] as i64);

        within(0)
            .ok()
            .zip(within(1).ok())
            .is_some_and(|(column, row)| self.at(column, row).is_filled())
    }

    fn whole_hexagons(&self) -> impl Iterator<Item = [i64; 2]> {
        self.within()
            .filter(|[column, row]| self.at(*column, *row).is_filled())
            .map(|cell| self.cell_of(cell))
    }

    fn sides_of_hexagons(&self) -> Vec<Side> {
        self.whole_hexagons()
            .flat_map(|cell| {
                self.weave
                    .sides()
                    .iter()
                    .enumerate()
                    .filter(move |(_, side)| !self.is_filled_beside(cell, **side))
                    .map(move |(at, _)| self.weave.side_of(cell, at))
            })
            .collect()
    }

    fn levels(&self, mut told: impl FnMut(Side)) {
        for row in 1..self.high - 1 {
            for edge in [Edge::Top, Edge::Bottom] {
                let is_its_top = edge == Edge::Top;
                let (line, beyond) = if is_its_top {
                    (row, row - 1)
                } else {
                    (row + 1, row + 1)
                };

                let mut tell = |run: Share| {
                    let [from, to] = run.map(|along| self.corner(0, line) + DVec2::X * along);

                    told(if is_its_top { [to, from] } else { [from, to] });
                };
                let mut begun: Option<Share> = None;

                for column in 1..self.wide - 1 {
                    let bare = past(
                        self.at(column, row).covers(edge),
                        self.at(column, beyond).covers(edge.facing()),
                    );

                    for run in bare.into_iter().filter(|[from, to]| from < to) {
                        let [from, to] = run.map(|along| column as f64 + along);

                        match &mut begun {
                            Some([_, end]) if *end == from => *end = to,

                            _ => {
                                if let Some(run) = begun.replace([from, to]) {
                                    tell(run);
                                }
                            }
                        }
                    }
                }

                if let Some(run) = begun {
                    tell(run);
                }
            }
        }
    }

    fn uprights(&self, joined: &mut Joined) {
        for [column, row] in self.within() {
            let filled = self.at(column, row);

            if !filled.is_filled() {
                continue;
            }

            for side in [Edge::Right, Edge::Left] {
                let (beside, line) = if side == Edge::Right {
                    (column + 1, column + 1)
                } else {
                    (column - 1, column)
                };
                let foot = self.corner(line, row + 1);
                let bare = past(
                    filled.covers(side),
                    self.at(beside, row).covers(side.facing()),
                );

                for [low, high] in bare.into_iter().filter(|[low, high]| low < high) {
                    let [low, high] = [low, high].map(|up| foot + DVec2::Y * up);

                    if side == Edge::Right {
                        joined.adds(low, high);
                    } else {
                        joined.adds(high, low);
                    }
                }
            }
        }
    }

    fn leaning(&self, joined: &mut Joined) {
        for [column, row] in self.within() {
            let foot = self.corner(column, row + 1);
            let Some(corners) = self.at(column, row).corners() else {
                continue;
            };

            for from in 0..corners.len() {
                let [from, to] = [corners[from], corners[(from + 1) % corners.len()]];

                let lies_on_an_edge = [Edge::Left, Edge::Right, Edge::Bottom, Edge::Top]
                    .into_iter()
                    .any(|edge| edge.of(from).is_some() && edge.of(to).is_some());

                if !lies_on_an_edge {
                    joined.adds(foot + from, foot + to);
                }
            }
        }
    }

    fn platforms(&self) -> Vec<Side> {
        let mut platforms = Vec::new();

        for row in 1..self.high - 1 {
            let mut begun = None;

            for column in 1..self.wide {
                let is_one =
                    column < self.wide - 1 && *self.at(column, row) == Filled::As(Feel::Platform);

                match (begun, is_one) {
                    (None, true) => begun = Some(column),

                    (Some(from), false) => {
                        platforms.push([self.corner(column, row), self.corner(from, row)]);
                        begun = None;
                    }

                    _ => {}
                }
            }
        }

        platforms
    }

    fn bulks(&self) -> Vec<Bulk> {
        if self.weave.is_of_hexagons() {
            return self
                .whole_hexagons()
                .map(|cell| {
                    let corners = 0..self.weave.sides().len();

                    Bulk::Wedge(
                        corners
                            .map(|corner| self.weave.side_of(cell, corner)[0])
                            .collect(),
                    )
                })
                .collect();
        }

        self.boxes(Feel::Whole)
            .into_iter()
            .map(Bulk::Box)
            .chain(self.wedges().map(Bulk::Wedge))
            .collect()
    }

    fn edges(&self) -> Edges {
        if self.weave.is_of_hexagons() {
            return Edges {
                leaning: self.sides_of_hexagons(),
                ..Edges::default()
            };
        }

        let mut levels = Vec::new();
        let mut uprights = Joined::default();
        let mut leaning = Joined::default();

        self.levels(|side| levels.push(side));
        self.uprights(&mut uprights);
        self.leaning(&mut leaning);

        Edges {
            levels,
            uprights: uprights.whole(),
            leaning: leaning.sides,
            platforms: self.platforms(),
        }
    }

    fn boxes(&self, wanted: Feel) -> Vec<[DVec2; 2]> {
        let wanted = Filled::As(wanted);
        let mut taken = vec![false; self.filled.len()];
        let mut boxes = Vec::new();

        for [column, row] in self.within() {
            let is_free = |column: usize, row: usize, taken: &[bool]| {
                *self.at(column, row) == wanted && !taken[row * self.wide + column]
            };

            if !is_free(column, row, &taken) {
                continue;
            }

            let wide = (column..self.wide - 1)
                .take_while(|column| is_free(*column, row, &taken))
                .count();
            let high = (row..self.high - 1)
                .take_while(|row| {
                    (column..column + wide).all(|column| is_free(column, *row, &taken))
                })
                .count();

            for row in row..row + high {
                let from = row * self.wide + column;

                taken[from..from + wide].fill(true);
            }

            boxes.push([
                self.corner(column, row + high),
                self.corner(column + wide, row),
            ]);
        }

        boxes
    }

    fn wedges(&self) -> impl Iterator<Item = Vec<DVec2>> {
        self.within().filter_map(|[column, row]| {
            let foot = self.corner(column, row + 1);
            let corners = self.at(column, row).corners()?;

            let mut wedge: Vec<DVec2> = corners.into_iter().map(|corner| foot + corner).collect();

            wedge.dedup();
            Some(wedge)
        })
    }
}

impl Bulk {
    fn laid(self, lattice: Lattice) -> Self {
        match (self, lattice.weave()) {
            (bulk, Weave::Square) => bulk,

            (Self::Box([low, high]), _) => {
                let around = [
                    low,
                    DVec2::new(high.x, low.y),
                    high,
                    DVec2::new(low.x, high.y),
                ];

                Self::Wedge(around.map(|corner| lattice.laid(corner)).to_vec())
            }

            (Self::Wedge(mut corners), _) => {
                for corner in &mut corners {
                    *corner = lattice.laid(*corner);
                }

                Self::Wedge(corners)
            }
        }
    }
}

impl Tiles {
    pub fn felt(&self, lattice: Lattice, feels: &Feels) -> FeltTiles {
        self.felt_within(lattice, feels, [0, 0], [self.wide(), self.high()])
    }

    pub fn edges_within(
        &self,
        weave: Weave,
        feels: &Feels,
        from: [usize; 2],
        to: [usize; 2],
    ) -> Edges {
        Cells::of(weave, self, feels, from, to).edges()
    }

    pub fn ladders_within(
        &self,
        feels: &Feels,
        from: [usize; 2],
        to: [usize; 2],
    ) -> Vec<[DVec2; 2]> {
        Cells::of(Weave::Square, self, feels, from, to).boxes(Feel::Ladder)
    }

    pub fn bulks_within(
        &self,
        lattice: Lattice,
        feels: &Feels,
        from: [usize; 2],
        to: [usize; 2],
    ) -> Vec<Bulk> {
        Cells::of(lattice.weave(), self, feels, from, to)
            .bulks()
            .into_iter()
            .map(|bulk| bulk.laid(lattice))
            .collect()
    }

    pub fn felt_within(
        &self,
        lattice: Lattice,
        feels: &Feels,
        from: [usize; 2],
        to: [usize; 2],
    ) -> FeltTiles {
        let cells = Cells::of(lattice.weave(), self, feels, from, to);
        let Edges {
            levels: mut sides,
            uprights,
            leaning,
            platforms,
        } = cells.edges();

        sides.extend(uprights);
        sides.extend(Joined { sides: leaning }.whole());

        if !lattice.weave().is_square() {
            for corner in sides.iter_mut().flatten() {
                *corner = lattice.laid(*corner);
            }
        }

        FeltTiles {
            sides,
            bulks: cells
                .bulks()
                .into_iter()
                .map(|bulk| bulk.laid(lattice))
                .collect(),
            platforms,
            ladders: cells.boxes(Feel::Ladder),
        }
    }
}
