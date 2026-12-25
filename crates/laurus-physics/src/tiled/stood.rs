use std::hash::{Hash, Hasher};

use glam::{DVec2, DVec3};
use laurus_scene::{Bulk, Feel, FeltTiles, Filled, Side};
use rapier3d_f64::prelude::{Aabb, Pose};

use super::{BlockAt, Cells, Paving, Tiled};
use crate::{
    form::vector,
    outline::{SHARE_OF_A_TILE_A_PLATFORM_IS_THICK, level_with_platforms},
    physics::wide,
    still::Felt,
};

pub const TILES_ALONG_A_PATCH: usize = 4;
const TILES_LOOKED_AT_PAST_A_REGION: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ground,
    Platforms,
    Ladders,
}

#[derive(Clone)]
pub struct TilesStood {
    pub paving: Paving,
    pub pose: Pose,
    pub region: Aabb,
    pub part: Part,
}

fn around([low, high]: [DVec2; 2]) -> Vec<DVec2> {
    vec![
        low,
        DVec2::new(high.x, low.y),
        high,
        DVec2::new(low.x, high.y),
    ]
}

fn sides_of(piece: &[DVec2]) -> impl Iterator<Item = Side> {
    piece
        .iter()
        .copied()
        .zip(piece.iter().copied().cycle().skip(1))
        .map(|(from, to)| [from, to])
}

fn patch_of(cell: [usize; 2]) -> BlockAt {
    cell.map(|at| at / TILES_ALONG_A_PATCH)
}

impl Paving {
    fn cells_of_no_squares_in(&self, region: &Aabb) -> Cells {
        let many = [self.tiles.wide(), self.tiles.high()];
        let window = [region.mins, region.maxs].map(|at| wide(at).truncate() / self.metres);
        let [from, to] = self.lattice.cells_within(window);
        let past = TILES_LOOKED_AT_PAST_A_REGION as i64;
        let within = |cell: i64, axis: usize| (cell.max(0) as usize).min(many[axis]);

        [
            [0, 1].map(|axis| within(from[axis] - past, axis)),
            [0, 1].map(|axis| within(to[axis] + 1 + past, axis)),
        ]
    }

    fn cells_in(&self, region: &Aabb) -> Cells {
        if !self.lattice.weave().is_square() {
            return self.cells_of_no_squares_in(region);
        }

        let many = [self.tiles.wide(), self.tiles.high()];
        let (least, most) = (
            wide(region.mins) / self.metres,
            wide(region.maxs) / self.metres,
        );

        let low = [least.x, -most.y].map(|at| at.floor().max(0.0) as usize);
        let high = [most.x, -least.y].map(|at| at.ceil().max(0.0) as usize);

        [
            [0, 1].map(|axis| {
                low[axis]
                    .saturating_sub(TILES_LOOKED_AT_PAST_A_REGION)
                    .min(many[axis])
            }),
            [0, 1].map(|axis| {
                high[axis]
                    .saturating_add(TILES_LOOKED_AT_PAST_A_REGION)
                    .min(many[axis])
            }),
        ]
    }

    fn over_whole_ladders(&self, [mut from, mut to]: Cells) -> Cells {
        let rows = from[1]..to[1];
        let goes_on_past = |column: usize| {
            rows.clone().any(|row| {
                [column - 1, column]
                    .iter()
                    .all(|column| self.filled_at([*column, row]) == Filled::As(Feel::Ladder))
            })
        };

        while from[0] > 0 && goes_on_past(from[0]) {
            from[0] -= 1;
        }

        while to[0] > 0 && to[0] < self.tiles.wide() && goes_on_past(to[0]) {
            to[0] += 1;
        }

        [from, to]
    }
}

impl TilesStood {
    fn cells(&self) -> Cells {
        self.paving
            .cells_in(&self.region.transform_by(&self.pose.inverse()))
    }

    fn made_of(&self) -> (Vec<Side>, Vec<Vec<DVec2>>) {
        let Paving {
            tiles,
            feels,
            lattice,
            ..
        } = &self.paving;
        let [from, to] = self.cells();

        let pieces: Vec<Vec<DVec2>> = match self.part {
            Part::Ground => {
                let mut felt = tiles.felt_within(*lattice, feels, from, to);

                level_with_platforms(&mut felt);

                let FeltTiles { sides, bulks, .. } = felt;
                let pieces = bulks
                    .into_iter()
                    .map(|bulk| match bulk {
                        Bulk::Box(ends) => around(ends),
                        Bulk::Wedge(corners) => corners,
                    })
                    .collect();

                return (sides, pieces);
            }

            Part::Platforms => tiles
                .edges_within(lattice.weave(), feels, from, to)
                .platforms
                .into_iter()
                .map(|[right, left]| {
                    around([left - DVec2::Y * SHARE_OF_A_TILE_A_PLATFORM_IS_THICK, right])
                })
                .collect(),

            Part::Ladders => {
                let [from, to] = self.paving.over_whole_ladders([from, to]);

                tiles
                    .ladders_within(feels, from, to)
                    .into_iter()
                    .map(around)
                    .collect()
            }
        };

        (
            pieces.iter().flat_map(|piece| sides_of(piece)).collect(),
            pieces,
        )
    }

    fn in_the_world(&self, at: DVec2, deep: f64) -> DVec3 {
        wide(self.pose * vector((at * self.paving.metres).extend(deep)))
    }

    pub fn each_triangle(&self, told: &mut impl FnMut([DVec3; 3])) {
        self.each_triangle_of(&self.made_of().0, told);
    }

    fn each_triangle_of(&self, sides: &[Side], told: &mut impl FnMut([DVec3; 3])) {
        let half = self.paving.depth.half;

        for [from, to] in sides {
            let [a, b, c, d] = [(from, -half), (to, -half), (to, half), (from, half)]
                .map(|(at, deep)| self.in_the_world(*at, deep));

            told([a, b, c]);
            told([a, c, d]);
        }
    }

    pub fn felt(&self) -> Option<Felt> {
        let (sides, pieces) = self.made_of();
        let mut triangles = Vec::with_capacity(sides.len() * 2);

        self.each_triangle_of(&sides, &mut |corners| triangles.push(corners));

        (!pieces.is_empty()).then(|| Felt {
            triangles,
            filled_with: pieces
                .into_iter()
                .map(|piece| {
                    piece
                        .into_iter()
                        .map(|corner| self.in_the_world(corner, 0.0).truncate())
                        .collect()
                })
                .collect(),
            ..Felt::default()
        })
    }
}

impl Tiled {
    pub(super) fn notes_what_turned(&mut self, cells: &[[usize; 2]]) {
        self.turns += 1;

        for cell in cells {
            let patch = patch_of(*cell);

            self.turned.insert(patch, self.turns);
            self.columns_turned.insert(patch[0], self.turns);
        }
    }

    pub fn as_it_was_within(&self, region: &Aabb, stands: Pose, told: &mut impl Hasher) {
        let [from, to] = self
            .paving
            .cells_in(&region.transform_by(&stands.inverse()));

        if from[0] >= to[0] || from[1] >= to[1] {
            return;
        }

        self.laid_as.hash(told);
        self.paving.metres.to_bits().hash(told);
        stands.translation.to_array().map(f64::to_bits).hash(told);
        stands.rotation.to_array().map(f64::to_bits).hash(told);

        let (first, last) = (patch_of(from), patch_of(to.map(|past| past - 1)));

        if from[1] == 0 && to[1] == self.paving.tiles.high() {
            for turned in self.columns_turned.range(first[0]..=last[0]) {
                turned.hash(told);
            }

            return;
        }

        for column in first[0]..=last[0] {
            for turned in self.turned.range([column, first[1]]..=[column, last[1]]) {
                turned.hash(told);
            }
        }
    }
}
