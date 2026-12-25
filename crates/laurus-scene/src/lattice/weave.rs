use glam::DVec2;

use super::{HEXAGONS, HEXAGONS_FLAT, ISOMETRIC, SQUARE};
use crate::{
    error::{Error, Result},
    kinds::Sides,
    parts::Tilemap,
    tiles::Lie,
};

pub type At = [i64; 2];

const FARTHEST_CELL: f64 = 1e12;
const BETWEEN_ROWS_OF_HEXAGONS: f64 = 0.75;
const HIGH_OF_A_POINT: f64 = 0.25;
const MOVED_BY: f64 = 0.5;
const MOST_STEPS_OF_A_LINE: i64 = 4096;
const OFF_WHAT_LIES_EVENLY_BETWEEN: [f64; 2] = [1e-6, 2e-6];

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weave {
    #[default]
    Square,
    Isometric,
    Hexagons,
    HexagonsFlat,
}

const fn swapped([one, other]: At) -> At {
    [other, one]
}

const fn half(row: i64) -> i64 {
    row.div_euclid(2)
}

fn moved_by(row: i64) -> f64 {
    if row.rem_euclid(2) == 0 {
        0.0
    } else {
        MOVED_BY
    }
}

const fn straightened([column, row]: At) -> At {
    [column - half(row), row]
}

const fn staggered([along, row]: At) -> At {
    [along + half(row), row]
}

#[inline]
fn as_a_cell(along: f64) -> i64 {
    along.floor().clamp(-FARTHEST_CELL, FARTHEST_CELL) as i64
}

fn hexagon_over(across: f64, down: f64) -> At {
    let row = as_a_cell(down / BETWEEN_ROWS_OF_HEXAGONS);
    let into_the_row = down - row as f64 * BETWEEN_ROWS_OF_HEXAGONS;
    let in_a_row = |row: i64| as_a_cell(across - moved_by(row));

    let column = in_a_row(row);
    let along = across - moved_by(row) - column as f64;
    let begins = HIGH_OF_A_POINT - HIGH_OF_A_POINT * 2.0 * along.min(1.0 - along);

    if into_the_row >= begins {
        [column, row]
    } else {
        [in_a_row(row - 1), row - 1]
    }
}

fn hexagons_between([from, to]: [f64; 2], [top, foot]: [f64; 2]) -> [At; 2] {
    let whole = |at: f64| at.clamp(-FARTHEST_CELL, FARTHEST_CELL) as i64;

    [
        [
            whole((from - 1.0 - MOVED_BY).ceil()),
            whole(((top - 1.0) / BETWEEN_ROWS_OF_HEXAGONS).ceil()),
        ],
        [
            whole(to.floor()),
            whole((foot / BETWEEN_ROWS_OF_HEXAGONS).floor()),
        ],
    ]
}

fn hexagon_nearest([along, row]: [f64; 2]) -> At {
    let third = -along - row;
    let rounded = [along, row, third].map(f64::round);

    let [off_along, off_row, off_third] = [
        (rounded[0] - along).abs(),
        (rounded[1] - row).abs(),
        (rounded[2] - third).abs(),
    ];

    let nearest = if off_along > off_row && off_along > off_third {
        [-rounded[1] - rounded[2], rounded[1]]
    } else if off_row > off_third {
        [rounded[0], -rounded[0] - rounded[2]]
    } else {
        [rounded[0], rounded[1]]
    };

    nearest.map(|at| at as i64)
}

fn share_of(step: i64, steps: i64) -> f64 {
    if steps == 0 {
        0.0
    } else {
        step as f64 / steps as f64
    }
}

fn squares_from(from: At, to: At) -> Vec<At> {
    let steps = (to[0] - from[0])
        .abs()
        .max((to[1] - from[1]).abs())
        .min(MOST_STEPS_OF_A_LINE);

    (0..=steps)
        .map(|step| {
            let share = share_of(step, steps);

            [0, 1].map(|axis| {
                let along = (to[axis] - from[axis]) as f64 * share;

                from[axis] + along.round() as i64
            })
        })
        .collect()
}

fn hexagons_from(from: At, to: At) -> Vec<At> {
    let (from, to) = (straightened(from), straightened(to));

    let [along, down] = [to[0] - from[0], to[1] - from[1]];

    let apart = (along.abs() + down.abs() + (along + down).abs()) / 2;

    let steps = apart.min(MOST_STEPS_OF_A_LINE);

    (0..=steps)
        .map(|step| {
            let share = share_of(step, steps);
            let away = [0, 1].map(|axis| {
                [along, down][axis] as f64 * share + OFF_WHAT_LIES_EVENLY_BETWEEN[axis]
            });
            let nearest = hexagon_nearest(away);

            staggered([from[0] + nearest[0], from[1] + nearest[1]])
        })
        .collect()
}

impl Weave {
    pub const ALL: [Self; 4] = [
        Self::Square,
        Self::Isometric,
        Self::Hexagons,
        Self::HexagonsFlat,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Square => SQUARE,
            Self::Isometric => ISOMETRIC,
            Self::Hexagons => HEXAGONS,
            Self::HexagonsFlat => HEXAGONS_FLAT,
        }
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|weave| weave.name() == tilemap.grid)
            .ok_or_else(|| Error::NoGridOfTiles {
                word: tilemap.grid.clone(),
            })
    }

    pub(crate) fn of_or_square(tilemap: &Tilemap) -> Self {
        Self::of(tilemap).unwrap_or_default()
    }

    pub const fn is_square(self) -> bool {
        matches!(self, Self::Square)
    }

    pub const fn is_of_hexagons(self) -> bool {
        matches!(self, Self::Hexagons | Self::HexagonsFlat)
    }

    pub fn lays(self, lie: Lie) -> bool {
        self.is_square() || lie.quarters() == 0
    }

    #[must_use]
    pub fn laid(self, lie: Lie) -> Lie {
        if self.lays(lie) { lie } else { Lie::AS_IT_IS }
    }

    pub const fn sides(self) -> &'static [Sides] {
        match self {
            Self::Square | Self::Isometric => &[Sides::S, Sides::E, Sides::N, Sides::W],

            Self::Hexagons => &[
                Sides::SE,
                Sides::E,
                Sides::NE,
                Sides::NW,
                Sides::W,
                Sides::SW,
            ],

            Self::HexagonsFlat => &[
                Sides::NE,
                Sides::N,
                Sides::NW,
                Sides::SW,
                Sides::S,
                Sides::SE,
            ],
        }
    }

    pub const fn around(self) -> &'static [Sides] {
        match self {
            Self::Square | Self::Isometric => &Sides::EACH,
            Self::Hexagons | Self::HexagonsFlat => self.sides(),
        }
    }

    pub fn beside(self, cell: At, side: Sides) -> At {
        let along = |[across, down]: At| {
            let [column, row] = straightened(cell);

            staggered([column + across, row + down])
        };

        match self {
            Self::Square | Self::Isometric => {
                let [across, down] = side.away();

                [cell[0] + across, cell[1] + down]
            }

            Self::Hexagons => along(match side {
                Sides::E => [1, 0],
                Sides::SE => [0, 1],
                Sides::SW => [-1, 1],
                Sides::W => [-1, 0],
                Sides::NW => [0, -1],
                Sides::NE => [1, -1],
                _ => [0, 0],
            }),

            Self::HexagonsFlat => swapped(Self::Hexagons.beside(swapped(cell), side.swapped())),
        }
    }

    pub fn side_shown_toward(self, away: At) -> Option<Sides> {
        let side = match self {
            Self::Square | Self::Hexagons | Self::HexagonsFlat => Sides::toward(away),
            Self::Isometric => Sides::toward(away).an_eighth_back(),
        };

        self.around().contains(&side).then_some(side)
    }

    pub(super) fn corner(self, cell: At, corner: usize) -> DVec2 {
        let from = self.origin_of(cell);
        let [across, down] = match self {
            Self::Square | Self::Isometric => {
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]][corner % 4]
            }

            Self::Hexagons => [
                [0.5, 1.0],
                [1.0, 0.75],
                [1.0, 0.25],
                [0.5, 0.0],
                [0.0, 0.25],
                [0.0, 0.75],
            ][corner % 6],

            Self::HexagonsFlat => [
                [1.0, 0.5],
                [0.75, 0.0],
                [0.25, 0.0],
                [0.0, 0.5],
                [0.25, 1.0],
                [0.75, 1.0],
            ][corner % 6],
        };

        from + DVec2::new(across, -down)
    }

    pub fn side_of(self, cell: At, side: usize) -> [DVec2; 2] {
        [self.corner(cell, side), self.corner(cell, side + 1)]
    }

    fn origin_of(self, [column, row]: At) -> DVec2 {
        let [across, down] = [column, row].map(|at| at as f64);

        match self {
            Self::Square | Self::Isometric => DVec2::new(across, -down),

            Self::Hexagons => DVec2::new(across + moved_by(row), -down * BETWEEN_ROWS_OF_HEXAGONS),

            Self::HexagonsFlat => {
                DVec2::new(across * BETWEEN_ROWS_OF_HEXAGONS, -down - moved_by(column))
            }
        }
    }

    pub(super) fn origin(self, cell: At) -> DVec2 {
        self.origin_of(cell)
    }

    pub(super) fn middle(self, cell: At) -> DVec2 {
        self.origin_of(cell) + DVec2::new(0.5, -0.5)
    }

    #[inline]
    pub fn cell_over(self, over_the_cells: DVec2) -> At {
        let [across, down] = [over_the_cells.x, -over_the_cells.y];

        match self {
            Self::Square | Self::Isometric => [across, down].map(as_a_cell),
            Self::Hexagons => hexagon_over(across, down),
            Self::HexagonsFlat => swapped(hexagon_over(down, across)),
        }
    }

    pub(super) fn cells_within(self, [least, most]: [DVec2; 2]) -> [At; 2] {
        let (across, down) = ([least.x, most.x], [-most.y, -least.y]);

        match self {
            Self::Square | Self::Isometric => {
                [[across[0], down[0]], [across[1], down[1]]].map(|corner| corner.map(as_a_cell))
            }

            Self::Hexagons => hexagons_between(across, down),
            Self::HexagonsFlat => hexagons_between(down, across).map(swapped),
        }
    }

    pub(super) fn bounds(self, [wide, high]: [usize; 2]) -> [DVec2; 2] {
        if wide == 0 || high == 0 {
            return [DVec2::ZERO; 2];
        }

        let staggered = |along: usize, rows: usize| {
            [
                along as f64 + if rows > 1 { MOVED_BY } else { 0.0 },
                (rows - 1) as f64 * BETWEEN_ROWS_OF_HEXAGONS + 1.0,
            ]
        };
        let [across, down] = match self {
            Self::Square | Self::Isometric => [wide as f64, high as f64],
            Self::Hexagons => staggered(wide, high),

            Self::HexagonsFlat => {
                let [down, across] = staggered(high, wide);

                [across, down]
            }
        };

        [DVec2::new(0.0, -down), DVec2::new(across, 0.0)]
    }

    pub const fn rank(self, [column, row]: At) -> i64 {
        match self {
            Self::Square | Self::Hexagons => row,
            Self::Isometric => column + row,
            Self::HexagonsFlat => 2 * row + column.rem_euclid(2),
        }
    }

    pub(super) const fn share_of_a_cell_between_ranks(self) -> f64 {
        match self {
            Self::Square => 1.0,
            Self::Isometric | Self::HexagonsFlat => 0.5,
            Self::Hexagons => BETWEEN_ROWS_OF_HEXAGONS,
        }
    }

    pub fn carried(self, cell: At, from: At, to: At) -> At {
        let moved =
            |cell: At, from: At, to: At| [cell[0] - from[0] + to[0], cell[1] - from[1] + to[1]];

        match self {
            Self::Square | Self::Isometric => moved(cell, from, to),

            Self::Hexagons => staggered(moved(
                straightened(cell),
                straightened(from),
                straightened(to),
            )),

            Self::HexagonsFlat => {
                swapped(Self::Hexagons.carried(swapped(cell), swapped(from), swapped(to)))
            }
        }
    }

    pub fn line(self, from: At, to: At) -> Vec<At> {
        match self {
            Self::Square | Self::Isometric => squares_from(from, to),
            Self::Hexagons => hexagons_from(from, to),

            Self::HexagonsFlat => hexagons_from(swapped(from), swapped(to))
                .into_iter()
                .map(swapped)
                .collect(),
        }
    }

    pub const fn may_grow_from(self, [column, row]: At) -> At {
        match self {
            Self::Square | Self::Isometric => [column, row],
            Self::Hexagons => [column, 2 * half(row)],
            Self::HexagonsFlat => [2 * half(column), row],
        }
    }

    pub const fn size_mirrored(self, [wide, high]: [usize; 2]) -> [usize; 2] {
        match self {
            Self::Isometric => [high, wide],
            Self::Square | Self::Hexagons | Self::HexagonsFlat => [wide, high],
        }
    }

    pub const fn mirrored_from(self, [column, row]: [usize; 2], wide: usize) -> [usize; 2] {
        match self {
            Self::Isometric => [row, column],
            Self::Square | Self::Hexagons | Self::HexagonsFlat => [wide - 1 - column, row],
        }
    }

    pub const fn begins_mirrored(self, [column, row]: At, wide: i64) -> At {
        match self {
            Self::Square | Self::Isometric => [column, row],
            Self::Hexagons => [column, row + 1],
            Self::HexagonsFlat => [column + wide - 1, row],
        }
    }
}
