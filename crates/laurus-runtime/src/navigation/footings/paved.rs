use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

use glam::{DMat3, DVec2, DVec3};
use laurus_navigation::Seen;
use laurus_scene::{Feel, Feels, Kinds, Lattice, Standing, Tilemap, Tiles};

use super::patches::Patches;

const FELT_UNDER_THE_FEET: f64 = 0.05;

#[derive(Clone)]
pub struct Paved {
    written: Tilemap,
    standing: Standing,
    is_solid: bool,
    lattice: Lattice,
    kinds: Arc<Kinds>,
    feels: Arc<Feels>,
    tiles: Tiles,
    back: DMat3,
    patches: Patches,
}

fn written_as_before(one: &Tilemap, other: &Tilemap) -> bool {
    one.kinds == other.kinds
        && one.feels == other.feels
        && one.metres == other.metres
        && one.grid == other.grid
        && one.metres_high == other.metres_high
        && one.layer == other.layer
}

fn read_or_none<T: Default>(read: laurus_scene::Result<T>) -> T {
    read.inspect_err(|error| {
        tracing::warn!(
            error = error as &dyn std::error::Error,
            "a tilemap that makes no sense is of no kind of ground"
        );
    })
    .unwrap_or_default()
}

impl Paved {
    pub fn now(
        before: Option<Self>,
        tilemap: &Tilemap,
        standing: &Standing,
        is_solid: bool,
    ) -> Self {
        let lies_as_before = before.as_ref().is_some_and(|before| {
            before.standing == *standing
                && before.is_solid == is_solid
                && written_as_before(&before.written, tilemap)
        });

        match before {
            Some(before)
                if lies_as_before && before.written.tiles.is_the_same_as(&tilemap.tiles) =>
            {
                before
            }

            Some(mut before) if lies_as_before => {
                before.is_painted_as(tilemap);
                before
            }

            before => {
                let mut patches = before.map(|before| before.patches).unwrap_or_default();
                let scale = f64::from(standing.scale()).max(f64::MIN_POSITIVE);

                patches.turned_whole();

                Self {
                    written: tilemap.clone(),
                    standing: *standing,
                    is_solid,
                    lattice: Lattice::of(tilemap),
                    kinds: Arc::new(read_or_none(Kinds::of(tilemap))),
                    feels: Arc::new(read_or_none(Feels::of(tilemap))),
                    tiles: read_or_none(Tiles::of(tilemap)),
                    back: standing.turned.as_dmat3().transpose() * (scale * scale).recip(),
                    patches,
                }
            }
        }
    }

    fn is_painted_as(&mut self, tilemap: &Tilemap) {
        let tiles = read_or_none(Tiles::of(tilemap));

        if tiles.is_of_the_size_of(&self.tiles) {
            let kind_in = |tiles: &Tiles, [column, row]: [usize; 2]| {
                tiles
                    .number_at(column, row)
                    .and_then(|tile| self.kinds.kind_of(tile))
            };

            for cell in tiles.cells_unlike(&self.tiles) {
                if kind_in(&tiles, cell) != kind_in(&self.tiles, cell) {
                    let at = cell.map(|along| along as u32);

                    self.patches.turned_within(at, at);
                }
            }
        } else {
            self.patches.turned_whole();
        }

        self.tiles = tiles;
        self.written.tiles = tilemap.tiles.clone();
    }

    pub fn layer(&self) -> i32 {
        self.written.layer
    }

    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.kinds.iter().map(|kind| kind.name())
    }

    fn within(&self, place: DVec3) -> DVec2 {
        let within = self.back * (place.with_z(self.standing.at.z) - self.standing.at);
        let metres = f64::from(self.written.metres).max(f64::MIN_POSITIVE);

        within.truncate() / metres
    }

    fn cell_of(&self, place: DVec3) -> [f64; 2] {
        let within = self.within(place);

        if self.lattice.weave().is_square() {
            [within.x, -within.y].map(f64::floor)
        } else {
            self.lattice.cell_at(within).map(|along| along as f64)
        }
    }

    fn cells_between(&self, seen: Seen, least: DVec3, most: DVec3) -> Option<[[u32; 2]; 2]> {
        let corners = match seen {
            Seen::FromTheSide => return self.columns_between(least, most),

            Seen::InDepth | Seen::FromAbove => [
                [least.x, least.z],
                [most.x, least.z],
                [most.x, most.z],
                [least.x, most.z],
            ],
        }
        .map(|[x, z]| seen.stood_up(DVec3::new(x, 0.0, z)));

        if !self.lattice.weave().is_square() {
            return self.cells_of_no_squares_between(corners);
        }

        let corners = corners.map(|corner| self.cell_of(corner));
        let reach = |axis: usize| {
            let along = corners.iter().map(|corner| corner[axis]);

            self.held(
                axis,
                [
                    along.clone().fold(f64::INFINITY, f64::min),
                    along.fold(f64::NEG_INFINITY, f64::max),
                ],
            )
        };
        let ([left, right], [top, foot]) = (reach(0)?, reach(1)?);

        Some([[left, top], [right, foot]])
    }

    fn cells_of_no_squares_between(&self, corners: [DVec3; 4]) -> Option<[[u32; 2]; 2]> {
        let corners = corners.map(|corner| self.within(corner));
        let [from, to] = self.lattice.cells_within([
            corners.into_iter().fold(DVec2::INFINITY, DVec2::min),
            corners.into_iter().fold(DVec2::NEG_INFINITY, DVec2::max),
        ]);

        let held = |axis: usize| self.held(axis, [from[axis] as f64, to[axis] as f64]);
        let ([left, right], [top, foot]) = (held(0)?, held(1)?);

        Some([[left, top], [right, foot]])
    }

    fn held(&self, axis: usize, [low, high]: [f64; 2]) -> Option<[u32; 2]> {
        let many = [self.tiles.wide(), self.tiles.high()][axis] as f64;

        (high >= 0.0 && low < many).then(|| [low, high].map(|at| at.clamp(0.0, many - 1.0) as u32))
    }

    fn columns_between(&self, least: DVec3, most: DVec3) -> Option<[[u32; 2]; 2]> {
        let is_upright =
            self.lattice.weave().is_square() && self.back.x_axis.y.abs() < f64::EPSILON;
        let reach = if is_upright {
            let ends = [least.x, most.x].map(|x| self.cell_of(self.standing.at.with_x(x))[0]);

            [ends[0].min(ends[1]), ends[0].max(ends[1])]
        } else {
            [0.0, f64::INFINITY]
        };
        let ([left, right], [top, foot]) = (self.held(0, reach)?, self.held(1, [0.0, f64::MAX])?);

        Some([[left, top], [right, foot]])
    }

    pub fn is_met_by(&self, seen: Seen, least: DVec3, most: DVec3) -> bool {
        self.cells_between(seen, least, most).is_some()
    }

    pub fn kind_at(&self, seen: Seen, place: DVec3) -> Option<usize> {
        let is_from_the_side = seen == Seen::FromTheSide;

        if is_from_the_side && !self.is_solid {
            return None;
        }

        let felt_at = if is_from_the_side {
            place - DVec3::Y * FELT_UNDER_THE_FEET
        } else {
            place
        };
        let [column, row] = self.cell_of(felt_at);

        if column < 0.0 || row < 0.0 {
            return None;
        }

        let tile = self.tiles.number_at(column as usize, row as usize)?;

        if is_from_the_side && self.feels.of_tile(tile).as_it_is_felt() == Feel::Open {
            return None;
        }

        self.kinds.kind_of(tile)
    }

    pub fn sign(&self, seen: Seen, least: DVec3, most: DVec3, hasher: &mut impl Hasher) {
        for along in [self.standing.at, self.back.x_axis, self.back.y_axis] {
            along.to_array().map(f64::to_bits).hash(hasher);
        }

        self.layer().hash(hasher);

        if let Some([low, high]) = self.cells_between(seen, least, most) {
            self.patches.sign(low, high, hasher);
        }
    }
}

#[cfg(test)]
mod tests;
