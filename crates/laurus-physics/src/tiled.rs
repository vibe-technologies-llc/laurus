mod edges;
pub mod pooled;
pub mod stood;
#[cfg(test)]
mod tests;
pub mod touched;

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use laurus_core::span;
use laurus_scene::{Edges, Feel, Feels, Filled, Lattice, Tilemap, Tiles};
use rapier3d_f64::prelude::{ColliderHandle, InteractionGroups, Pose, RigidBodyHandle};
use rayon::prelude::*;

use self::{
    edges::{Begun, Runs},
    pooled::Columns,
};
use crate::{
    outline::{Depth, feels_of, tiles_of},
    parts::Solid,
    plane::{Plane, extruded},
    sorting::{Fitted, Serves},
};

const TILES_ALONG_A_BLOCK: usize = 64;
const PART_PAINTED_BY_PARTS: usize = 8;

pub type BlockAt = [usize; 2];
type Cells = [[usize; 2]; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct MadeOf {
    pub solid: Solid,
    pub scale: f32,
    pub plane: Option<Plane>,
    pub body: Option<RigidBodyHandle>,
    metres: f32,
    lattice: Lattice,
    feels: String,
    kinds: String,
    is_a_fluid: bool,
}

#[derive(Clone)]
pub struct Paving {
    tiles: Tiles,
    feels: Arc<Feels>,
    lattice: Lattice,
    metres: f64,
    depth: Depth,
}

pub struct Tiled {
    pub made_of: MadeOf,
    pub within: Pose,
    pub paving: Paving,
    pub laid_as: u64,
    pub meets: InteractionGroups,
    runs: Runs,
    water: Option<Columns>,
    turns: u64,
    turned: BTreeMap<BlockAt, u64>,
    columns_turned: BTreeMap<usize, u64>,
    pub blocks: BTreeMap<BlockAt, Vec<(Pose, ColliderHandle)>>,
}

impl MadeOf {
    pub fn new(
        (solid, is_a_fluid): (&Solid, bool),
        tilemap: &Tilemap,
        scale: f32,
        plane: Option<Plane>,
        body: Option<RigidBodyHandle>,
    ) -> Self {
        Self {
            solid: solid.clone(),
            scale,
            plane,
            body,
            metres: tilemap.metres,
            lattice: Lattice::of(tilemap),
            feels: tilemap.feels.clone(),
            kinds: tilemap.kinds.clone(),
            is_a_fluid,
        }
    }

    pub fn is_still(
        &self,
        (solid, is_a_fluid): (&Solid, bool),
        tilemap: &Tilemap,
        scale: f32,
        plane: Option<Plane>,
        body: Option<RigidBodyHandle>,
    ) -> bool {
        self.scale == scale
            && self.is_a_fluid == is_a_fluid
            && self.plane == plane
            && self.body == body
            && self.metres == tilemap.metres
            && self.lattice == Lattice::of(tilemap)
            && self.solid == *solid
            && self.feels == tilemap.feels
            && self.kinds == tilemap.kinds
    }

    pub const fn lets_through(&self) -> bool {
        self.is_a_fluid || self.solid.lets_through
    }

    pub const fn is_a_pool_of_no_squares(&self) -> bool {
        self.is_a_fluid && !self.lattice.weave().is_square()
    }
}

impl Paving {
    pub fn of(solid: &Solid, tilemap: &Tilemap, scale: f64, is_in_a_plane: bool) -> Option<Self> {
        let tiles = tiles_of(tilemap)?;
        let lattice = Lattice::of(tilemap);
        let metres = f64::from(tilemap.metres) * scale;
        let written = solid.size[2] * scale / 2.0;

        let half = if is_in_a_plane {
            let [least, most] = lattice.bounds([tiles.wide(), tiles.high()]);

            written.max((most - least).max_element() * metres / 2.0)
        } else {
            written
        };

        Some(Self {
            tiles,
            feels: Arc::new(feels_of(tilemap)),
            lattice,
            metres,
            depth: Depth { half, written },
        })
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_bare_within([0, 0], [usize::MAX, usize::MAX])
    }

    fn every_block(&self) -> Vec<BlockAt> {
        let along = |cells: usize| cells.div_ceil(TILES_ALONG_A_BLOCK);

        (0..along(self.tiles.high()))
            .flat_map(|down| (0..along(self.tiles.wide())).map(move |across| [across, down]))
            .filter(|block| {
                let [from, to] = cells_of(*block);

                !self.tiles.is_bare_within(from, to)
            })
            .collect()
    }

    fn edges_of(&self, [from, to]: Cells) -> Edges {
        let to = [to[0].min(self.tiles.wide()), to[1].min(self.tiles.high())];

        self.tiles
            .edges_within(self.lattice.weave(), &self.feels, from, to)
    }

    fn filled_at(&self, [column, row]: [usize; 2]) -> Filled {
        self.tiles.at(column, row).map_or(Filled::NOTHING, |tile| {
            Filled::of(
                self.feels.of_tile(tile.number()).as_it_is_felt(),
                tile.lie(),
            )
        })
    }

    fn filled(&self, block: BlockAt) -> Vec<Fitted> {
        let [from, to] = cells_of(block);
        let to = [to[0].min(self.tiles.wide()), to[1].min(self.tiles.high())];

        if self.tiles.is_bare_within(from, to) {
            return Vec::new();
        }

        self.depth
            .filled(
                &self.tiles.bulks_within(self.lattice, &self.feels, from, to),
                self.metres,
            )
            .collect()
    }

    fn shapes(&self, block: BlockAt, begun: Begun) -> Vec<Fitted> {
        let [from, to] = cells_of(block);

        let ladders = if self.tiles.is_bare_within(from, to) {
            Vec::new()
        } else {
            self.tiles.ladders_within(
                &self.feels,
                from,
                [to[0].min(self.tiles.wide()), to[1].min(self.tiles.high())],
            )
        };

        let Begun {
            mut sides,
            beyond,
            platforms,
        } = begun;

        for corner in sides.iter_mut().flatten() {
            *corner = self.lattice.laid(*corner) * self.metres;
        }

        let outline = (!sides.is_empty())
            .then(|| extruded(&sides, &beyond, self.depth.half))
            .flatten()
            .map(|shape| self.depth.fitted(Pose::IDENTITY, shape, Serves::Solid));

        outline
            .into_iter()
            .chain(self.depth.passed(&platforms, &ladders, self.metres))
            .collect()
    }

    pub fn is_of_the_size_of(&self, tiles: &Tiles) -> bool {
        self.tiles.is_of_the_size_of(tiles)
    }
}

fn cells_of(block: BlockAt) -> Cells {
    [
        block.map(|at| at * TILES_ALONG_A_BLOCK),
        block.map(|at| (at + 1) * TILES_ALONG_A_BLOCK),
    ]
}

fn block_of([column, row]: [usize; 2]) -> BlockAt {
    [column / TILES_ALONG_A_BLOCK, row / TILES_ALONG_A_BLOCK]
}

fn felt_by(cells: &[[usize; 2]]) -> BTreeMap<BlockAt, Cells> {
    let mut felt: BTreeMap<BlockAt, Cells> = BTreeMap::new();

    for near in cells.chunk_by(|one, other| block_of(*one) == block_of(*other)) {
        let [least, most] = near
            .iter()
            .fold([[usize::MAX; 2], [0; 2]], |[least, most], cell| {
                [
                    [0, 1].map(|axis| least[axis].min(cell[axis].saturating_sub(1))),
                    [0, 1].map(|axis| most[axis].max(cell[axis] + 1)),
                ]
            });

        let (first, last) = (block_of(least), block_of(most));

        for down in first[1]..=last[1] {
            for across in first[0]..=last[0] {
                let [begins, ends] = cells_of([across, down]);

                let [from, to] = felt.entry([across, down]).or_insert([ends, begins]);

                for axis in 0..2 {
                    from[axis] = from[axis].min(least[axis].max(begins[axis]));
                    to[axis] = to[axis].max((most[axis] + 1).min(ends[axis]));
                }
            }
        }
    }

    felt
}

impl Tiled {
    pub fn new(
        made_of: MadeOf,
        within: Pose,
        paving: Paving,
        meets: InteractionGroups,
        laid_as: u64,
    ) -> Self {
        let water = (made_of.is_a_fluid && !made_of.is_a_pool_of_no_squares())
            .then(|| Columns::of(&paving));

        let with_sides = if made_of.lets_through() {
            Vec::new()
        } else {
            paving.every_block()
        };
        let edges: Vec<Edges> = with_sides
            .into_par_iter()
            .map_init(
                || span("follow the edges of tiles"),
                |_, block| paving.edges_of(cells_of(block)),
            )
            .collect();

        Self {
            made_of,
            within,
            laid_as,
            meets,
            runs: Runs::of(paving.lattice.weave(), &edges),
            water,
            turns: 0,
            turned: BTreeMap::new(),
            columns_turned: BTreeMap::new(),
            paving,
            blocks: BTreeMap::new(),
        }
    }

    pub fn every_block(&self) -> BTreeSet<BlockAt> {
        self.paving
            .every_block()
            .into_iter()
            .chain(self.runs.blocks())
            .collect()
    }

    pub fn made(&self, blocks: &BTreeSet<BlockAt>) -> Vec<(BlockAt, Vec<Fitted>)> {
        if self.made_of.is_a_pool_of_no_squares() {
            return blocks.iter().map(|block| (*block, Vec::new())).collect();
        }

        blocks
            .par_iter()
            .map_init(
                || span("make blocks of tiles solid"),
                |_, block| {
                    if self.made_of.lets_through() {
                        return (*block, self.paving.filled(*block));
                    }

                    let begun = self.runs.begun_in(*block, |at| {
                        self.paving.lattice.laid(at) * self.paving.metres
                    });

                    (*block, self.paving.shapes(*block, begun))
                },
            )
            .collect()
    }

    pub fn painted(&mut self, tiles: Tiles) -> Option<BTreeSet<BlockAt>> {
        let before = self.paving.clone();
        let after = Paving {
            tiles,
            ..before.clone()
        };

        let cells: Vec<[usize; 2]> = after
            .tiles
            .cells_unlike(&before.tiles)
            .into_iter()
            .filter(|cell| after.filled_at(*cell) != before.filled_at(*cell))
            .collect();

        if cells.len() > after.tiles.wide() * after.tiles.high() / PART_PAINTED_BY_PARTS {
            return None;
        }

        if self.made_of.lets_through() {
            if let Some(water) = &mut self.water {
                water.turn(&after, &cells);
            }

            self.paving = after;

            return Some(cells.into_iter().map(block_of).collect());
        }

        let climbed = cells.iter().filter(|cell| {
            [&before, &after]
                .iter()
                .any(|paving| paving.filled_at(**cell) == Filled::As(Feel::Ladder))
        });
        let mut blocks: BTreeSet<BlockAt> = climbed.copied().map(block_of).collect();

        for cells in felt_by(&cells).into_values() {
            self.runs
                .turns(&before.edges_of(cells), &after.edges_of(cells));
        }

        blocks.extend(self.runs.takes_what_changed());

        self.notes_what_turned(&cells);
        self.paving = after;
        Some(blocks)
    }

    pub fn solids(&self) -> impl Iterator<Item = (Pose, ColliderHandle)> {
        self.blocks.values().flatten().copied()
    }
}
