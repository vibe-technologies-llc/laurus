#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use glam::DVec2;

use crate::{
    feels::{Feel, Feels},
    tiles::Tiles,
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

struct Cells {
    from: [usize; 2],
    wide: usize,
    high: usize,
    feels: Vec<Feel>,
}

#[derive(Default)]
struct Joined {
    sides: Vec<Side>,
}

type Share = [f64; 2];

impl Feel {
    #[must_use]
    pub const fn is_filled(self) -> bool {
        matches!(self, Self::Whole | Self::Slope(_) | Self::Ceiling(_))
    }

    #[must_use]
    pub const fn fills_its_foot(self) -> bool {
        matches!(self, Self::Whole | Self::Slope(_))
    }

    #[must_use]
    pub const fn fills_its_top(self) -> bool {
        matches!(self, Self::Whole | Self::Ceiling(_))
    }

    #[must_use]
    pub fn is_filled_at(self, along: f64, up: f64) -> bool {
        let leans = |[left, right]: Share| left + (right - left) * along;

        match self {
            Self::Whole => true,
            Self::Slope(rises) => up <= leans(rises),
            Self::Ceiling(hangs) => up >= 1.0 - leans(hangs),
            Self::Open | Self::Platform | Self::Ladder => false,
        }
    }

    #[must_use]
    pub const fn filled_up_to(self) -> f64 {
        match self {
            Self::Whole | Self::Ceiling(_) => 1.0,
            Self::Slope([left, right]) => left.max(right),
            Self::Open | Self::Platform | Self::Ladder => 0.0,
        }
    }
}

const NOTHING: Share = [0.0, 0.0];
const ALL: Share = [0.0, 1.0];

const fn fills_beside(feel: Feel, at_its_right: bool) -> Share {
    match feel {
        Feel::Whole => ALL,
        Feel::Slope([left, right]) => [0.0, if at_its_right { right } else { left }],
        Feel::Ceiling([left, right]) => [1.0 - if at_its_right { right } else { left }, 1.0],
        Feel::Open | Feel::Platform | Feel::Ladder => NOTHING,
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
    fn of(tiles: &Tiles, feels: &Feels, from: [usize; 2], to: [usize; 2]) -> Self {
        let [wide, high] = [0, 1].map(|axis| to[axis].saturating_sub(from[axis]) + 2);

        let feels = (0..high)
            .flat_map(|row| (0..wide).map(move |column| [column, row]))
            .map(|[column, row]| {
                let at = |along: usize, axis: usize| (from[axis] + along).checked_sub(1);

                at(column, 0)
                    .zip(at(row, 1))
                    .and_then(|(column, row)| tiles.number_at(column, row))
                    .map_or(Feel::Open, |tile| feels.of_tile(tile).as_it_is_felt())
            })
            .collect();

        Self {
            from,
            wide,
            high,
            feels,
        }
    }

    fn at(&self, column: usize, row: usize) -> Feel {
        self.feels[row * self.wide + column]
    }

    fn corner(&self, column: usize, row: usize) -> DVec2 {
        let [left, top] = self.from.map(|from| from as f64);

        DVec2::new(left + column as f64 - 1.0, 1.0 - top - row as f64)
    }

    fn within(&self) -> impl Iterator<Item = [usize; 2]> {
        let columns = self.wide - 1;

        (1..self.high - 1).flat_map(move |row| (1..columns).map(move |column| [column, row]))
    }

    fn levels(&self, mut told: impl FnMut(Side)) {
        for row in 1..self.high - 1 {
            for is_its_top in [true, false] {
                let mut begun: Option<usize> = None;

                for column in 1..self.wide {
                    let is_bare = column < self.wide - 1 && {
                        let feel = self.at(column, row);

                        if is_its_top {
                            feel.fills_its_top() && !self.at(column, row - 1).fills_its_foot()
                        } else {
                            feel.fills_its_foot() && !self.at(column, row + 1).fills_its_top()
                        }
                    };

                    match (begun, is_bare) {
                        (None, true) => begun = Some(column),

                        (Some(from), false) => {
                            let line = if is_its_top { row } else { row + 1 };
                            let [from, to] = [from, column].map(|at| self.corner(at, line));

                            told(if is_its_top { [to, from] } else { [from, to] });
                            begun = None;
                        }

                        _ => {}
                    }
                }
            }
        }
    }

    fn uprights(&self, joined: &mut Joined) {
        for [column, row] in self.within() {
            let feel = self.at(column, row);

            if !feel.is_filled() {
                continue;
            }

            for at_its_right in [true, false] {
                let (beside, line) = if at_its_right {
                    (column + 1, column + 1)
                } else {
                    (column - 1, column)
                };
                let foot = self.corner(line, row + 1);
                let bare = past(
                    fills_beside(feel, at_its_right),
                    fills_beside(self.at(beside, row), !at_its_right),
                );

                for [low, high] in bare.into_iter().filter(|[low, high]| low < high) {
                    let [low, high] = [low, high].map(|up| foot + DVec2::Y * up);

                    if at_its_right {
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

            match self.at(column, row) {
                Feel::Slope([left, right]) => {
                    joined.adds(foot + DVec2::new(1.0, right), foot + DVec2::Y * left);
                }

                Feel::Ceiling([left, right]) => joined.adds(
                    foot + DVec2::Y * (1.0 - left),
                    foot + DVec2::new(1.0, 1.0 - right),
                ),

                _ => {}
            }
        }
    }

    fn platforms(&self) -> Vec<Side> {
        let mut platforms = Vec::new();

        for row in 1..self.high - 1 {
            let mut begun = None;

            for column in 1..self.wide {
                let is_one = column < self.wide - 1 && self.at(column, row) == Feel::Platform;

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
        self.boxes(Feel::Whole)
            .into_iter()
            .map(Bulk::Box)
            .chain(self.wedges().map(Bulk::Wedge))
            .collect()
    }

    fn edges(&self) -> Edges {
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
        let mut taken = vec![false; self.feels.len()];
        let mut boxes = Vec::new();

        for [column, row] in self.within() {
            let is_free = |column: usize, row: usize, taken: &[bool]| {
                self.at(column, row) == wanted && !taken[row * self.wide + column]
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
            let corners = match self.at(column, row) {
                Feel::Slope([left, right]) => [[0.0, 0.0], [1.0, 0.0], [1.0, right], [0.0, left]],

                Feel::Ceiling([left, right]) => [
                    [0.0, 1.0 - left],
                    [1.0, 1.0 - right],
                    [1.0, 1.0],
                    [0.0, 1.0],
                ],

                _ => return None,
            };

            let mut wedge: Vec<DVec2> = corners
                .into_iter()
                .map(|corner| foot + DVec2::from(corner))
                .collect();

            wedge.dedup();
            Some(wedge)
        })
    }
}

impl Tiles {
    pub fn felt(&self, feels: &Feels) -> FeltTiles {
        self.felt_within(feels, [0, 0], [self.wide(), self.high()])
    }

    pub fn edges_within(&self, feels: &Feels, from: [usize; 2], to: [usize; 2]) -> Edges {
        Cells::of(self, feels, from, to).edges()
    }

    pub fn ladders_within(
        &self,
        feels: &Feels,
        from: [usize; 2],
        to: [usize; 2],
    ) -> Vec<[DVec2; 2]> {
        Cells::of(self, feels, from, to).boxes(Feel::Ladder)
    }

    pub fn bulks_within(&self, feels: &Feels, from: [usize; 2], to: [usize; 2]) -> Vec<Bulk> {
        Cells::of(self, feels, from, to).bulks()
    }

    pub fn felt_within(&self, feels: &Feels, from: [usize; 2], to: [usize; 2]) -> FeltTiles {
        let cells = Cells::of(self, feels, from, to);
        let Edges {
            levels: mut sides,
            uprights,
            leaning,
            platforms,
        } = cells.edges();

        sides.extend(uprights);
        sides.extend(Joined { sides: leaning }.whole());

        FeltTiles {
            sides,
            bulks: cells.bulks(),
            platforms,
            ladders: cells.boxes(Feel::Ladder),
        }
    }
}
