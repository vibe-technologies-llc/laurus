use std::collections::BTreeMap;

use glam::{DVec2, DVec3, Vec3};
use laurus_core::Grid;
use laurus_scene::{At, Lattice, Lie, Standing, Tile, Tilemap, Tiles};

use super::tiled::{Chunks, Cut, Seen, TILES_A_CHUNK, Tileset, chunks_of, cut_of, tiles_in};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Woven {
    lattice: Lattice,
    metres: f64,
    high: f64,
}

pub struct Rank {
    pub rank: Option<i64>,
    tiles: Vec<Laid>,
}

struct Laid {
    cell: [usize; 2],
    counted: u32,
    tile: Tile,
}

impl Rank {
    pub fn first_of(&self, is_one: impl Fn(u32) -> bool) -> u32 {
        self.tiles
            .iter()
            .find(|laid| is_one(laid.tile.number()))
            .map_or(0, |laid| laid.counted)
    }
}

fn least_and_most(corners: impl Iterator<Item = DVec2>) -> [DVec2; 2] {
    corners.fold(
        [DVec2::INFINITY, DVec2::NEG_INFINITY],
        |[least, most], corner| [least.min(corner), most.max(corner)],
    )
}

impl Woven {
    pub fn of(tilemap: &Tilemap) -> Option<Self> {
        let lattice = Lattice::of(tilemap);

        (!lattice.weave().is_square()).then(|| Self {
            lattice,
            metres: f64::from(tilemap.metres),
            high: lattice.high_of_a_picture(tilemap),
        })
    }

    pub fn rises(&self) -> bool {
        self.high > self.lattice.high()
    }

    fn rise(&self) -> f64 {
        (self.high - self.lattice.high()).max(0.0)
    }

    fn within(&self, standing: &Standing, at: DVec3) -> DVec2 {
        let back = standing.turned.inverse().as_dmat3();

        (back * (at - standing.at)).truncate() / self.metres
    }

    fn window_of(&self, standing: &Standing, seen: &Seen) -> [DVec2; 2] {
        let corners = seen.corners();
        let [least, most] = least_and_most(
            corners
                .into_iter()
                .map(|corner| self.within(standing, corner)),
        );

        [least - DVec2::Y * self.rise(), most]
    }

    pub fn seen_in(&self, tiles: &Tiles, standing: &Standing, seen: &Seen) -> Chunks {
        let many = chunks_of(tiles);
        let past_the_outline = DVec2::Y * self.lattice.high() * 0.5;
        let [least, most] = self.window_of(standing, seen);

        let [from, to] = self
            .lattice
            .cells_within([least - past_the_outline, most + past_the_outline]);
        let chunk = |cell: i64, axis: usize| {
            cell.div_euclid(i64::from(TILES_A_CHUNK))
                .clamp(0, i64::from(many[axis])) as u32
        };

        Chunks {
            from: [0, 1].map(|axis| chunk(from[axis], axis)),
            to: [0, 1].map(|axis| chunk(to[axis] + i64::from(TILES_A_CHUNK), axis)),
        }
    }

    pub fn ranks_seen_in(&self, standing: &Standing, seen: &Seen) -> [i64; 2] {
        let [least, most] = self.window_of(standing, seen);

        self.lattice.ranks_between(least.y, most.y)
    }

    pub fn rank_at(&self, standing: &Standing, at: DVec3) -> i64 {
        self.lattice
            .weave()
            .rank(self.lattice.cell_at(self.within(standing, at)))
    }

    pub fn chunk_stood(&self, standing: &Standing, [across, down]: [u32; 2]) -> DVec3 {
        let first = [across, down].map(|chunk| i64::from(chunk) * i64::from(TILES_A_CHUNK));
        let away = self.lattice.origin(first) * self.metres;

        standing.at + standing.turned.as_dmat3() * away.extend(0.0)
    }

    pub fn reach(&self, tiles: &Tiles) -> [Vec3; 2] {
        let [least, most] = self.lattice.bounds([tiles.wide(), tiles.high()]);

        [least, most + DVec2::Y * self.rise()]
            .map(|corner| (corner * self.metres).extend(0.0).as_vec3())
    }

    fn quad_of(&self, cell: At) -> [DVec2; 2] {
        let foot = self.lattice.foot(cell);

        [foot, foot + DVec2::new(1.0, self.high)]
    }

    fn grid(&self) -> Grid {
        let last = i64::from(TILES_A_CHUNK) - 1;
        let around = (0..=last)
            .flat_map(|along| [[along, 0], [along, last], [0, along], [last, along]])
            .flat_map(|cell| self.quad_of(cell));
        let [least, most] = least_and_most(around).map(|corner| corner * self.metres);

        Grid {
            centre: least.midpoint(most).extend(0.0).as_vec3().to_array(),
            half: ((most - least).max_element() * 0.5) as f32,
        }
    }

    pub fn lies_in_vain(&self, lie: Lie) -> bool {
        !self.lattice.weave().lays(lie)
    }

    pub fn ranks_of(&self, tiles: &Tiles, chunk: [u32; 2]) -> Vec<Rank> {
        let [first_column, first_row] = chunk.map(|chunk| (chunk * TILES_A_CHUNK) as usize);
        let mut ranks: BTreeMap<Option<i64>, Vec<Laid>> = BTreeMap::new();

        for (cell, tile) in tiles_in(tiles, chunk) {
            let [column, row] = [first_column + cell[0], first_row + cell[1]];

            let rank = self
                .rises()
                .then(|| self.lattice.weave().rank([column as i64, row as i64]));

            ranks.entry(rank).or_default().push(Laid {
                cell,
                counted: (row * tiles.wide() + column) as u32,
                tile,
            });
        }

        ranks
            .into_iter()
            .map(|(rank, tiles)| Rank { rank, tiles })
            .collect()
    }

    pub fn cut(
        &self,
        rank: &Rank,
        tileset: Tileset,
        shown: impl Fn(u32) -> Option<u32>,
    ) -> Option<Cut> {
        let each = rank.tiles.iter().map(|Laid { cell, tile, .. }| {
            let quad = self
                .quad_of(cell.map(|at| at as i64))
                .map(|corner| (corner * self.metres).as_vec2().to_array());

            (quad, tile.lying(self.lattice.weave().laid(tile.lie())))
        });

        cut_of(each, self.grid(), tileset, shown)
    }
}

#[cfg(test)]
mod tests;
