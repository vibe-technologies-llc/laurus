use glam::DVec3;

use super::{Face, Opening, Way, quad};

type Cell = [usize; 3];

const TOO_THIN_TO_BE_LEFT: f64 = 1e-3;

pub struct Walls {
    cuts: [Vec<f64>; 3],
    is_filled: Vec<bool>,
}

fn cut_at(ends: [f64; 2], at: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut cuts: Vec<f64> = at
        .filter(|at| *at > ends[0] + TOO_THIN_TO_BE_LEFT && *at < ends[1] - TOO_THIN_TO_BE_LEFT)
        .collect();

    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|later, before| *later - *before <= TOO_THIN_TO_BE_LEFT);
    cuts.insert(0, ends[0]);
    cuts.push(ends[1]);

    cuts
}

impl Opening {
    fn holds(&self, at: DVec3) -> bool {
        let across = match self.through {
            Way::AlongZ => at.x,
            Way::AlongX => at.z,
        };
        let is_between = |[least, most]: [f64; 2], at: f64| at > least && at < most;

        is_between(self.across, across) && is_between(self.up, at.y)
    }
}

impl Walls {
    pub fn cut(size: DVec3, openings: &[Opening]) -> Self {
        let half = size / 2.0;
        let across = |through: Way| {
            openings
                .iter()
                .filter(move |opening| opening.through == through)
                .flat_map(|opening| opening.across)
        };

        let cuts = [
            cut_at([-half.x, half.x], across(Way::AlongZ)),
            cut_at(
                [0.0, size.y],
                openings.iter().flat_map(|opening| opening.up),
            ),
            cut_at([-half.z, half.z], across(Way::AlongX)),
        ];

        let mut walls = Self {
            cuts,
            is_filled: Vec::new(),
        };

        walls.is_filled = walls
            .cells()
            .map(|cell| {
                let [least, most] = walls.ends(cell, cell);

                let middle = least.midpoint(most);

                !openings.iter().any(|opening| opening.holds(middle))
            })
            .collect();

        walls
    }

    fn sides(&self) -> Cell {
        [0, 1, 2].map(|axis| self.cuts[axis].len() - 1)
    }

    fn cells(&self) -> impl Iterator<Item = Cell> + use<> {
        let sides = self.sides();

        (0..sides[0]).flat_map(move |x| {
            (0..sides[2]).flat_map(move |z| (0..sides[1]).map(move |y| [x, y, z]))
        })
    }

    fn number_of(&self, cell: Cell) -> usize {
        let sides = self.sides();

        (cell[0] * sides[2] + cell[2]) * sides[1] + cell[1]
    }

    fn ends(&self, first: Cell, last: Cell) -> [DVec3; 2] {
        let at = |cell: Cell, beyond: usize| {
            DVec3::from_array([0, 1, 2].map(|axis| self.cuts[axis][cell[axis] + beyond]))
        };

        [at(first, 0), at(last, 1)]
    }

    fn beside(&self, cell: Cell, axis: usize, is_beyond: bool) -> Option<Cell> {
        let mut beside = cell;

        beside[axis] = if is_beyond {
            cell[axis] + 1
        } else {
            cell[axis].checked_sub(1)?
        };

        (beside[axis] < self.sides()[axis]).then_some(beside)
    }

    pub fn faces(&self) -> Vec<Face> {
        let sides = [
            (DVec3::X, DVec3::NEG_Z),
            (DVec3::NEG_X, DVec3::Z),
            (DVec3::Y, DVec3::X),
            (DVec3::NEG_Y, DVec3::X),
            (DVec3::Z, DVec3::X),
            (DVec3::NEG_Z, DVec3::NEG_X),
        ];

        self.cells()
            .filter(|cell| self.is_filled[self.number_of(*cell)])
            .flat_map(|cell| {
                let [least, most] = self.ends(cell, cell);

                let [middle, half] = [least.midpoint(most), (most - least) / 2.0];

                sides
                    .into_iter()
                    .enumerate()
                    .filter(move |(side, _)| {
                        self.beside(cell, side / 2, side % 2 == 0)
                            .is_none_or(|beside| !self.is_filled[self.number_of(beside)])
                    })
                    .map(move |(_, (normal, right))| {
                        let up = normal.cross(right);
                        let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                            .map(|[x, y]| middle + (normal + right * x + up * y) * half);

                        quad(corners, normal, right)
                    })
            })
            .collect()
    }

    pub fn boxes(&self) -> Vec<[DVec3; 2]> {
        let sides = self.sides();
        let mut is_left = self.is_filled.clone();
        let mut boxes = Vec::new();

        for first in self.cells() {
            if !is_left[self.number_of(first)] {
                continue;
            }

            let mut last = first;

            for axis in [1, 2, 0] {
                while last[axis] + 1 < sides[axis] {
                    let mut from = first;
                    let mut to = last;

                    from[axis] = last[axis] + 1;
                    to[axis] = from[axis];

                    if !within(from, to).all(|cell| is_left[self.number_of(cell)]) {
                        break;
                    }

                    last = to;
                }
            }

            for cell in within(first, last) {
                is_left[self.number_of(cell)] = false;
            }

            boxes.push(self.ends(first, last));
        }

        boxes
    }
}

fn within(first: Cell, last: Cell) -> impl Iterator<Item = Cell> {
    (first[0]..=last[0]).flat_map(move |x| {
        (first[2]..=last[2]).flat_map(move |z| (first[1]..=last[1]).map(move |y| [x, y, z]))
    })
}
