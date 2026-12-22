use std::sync::Arc;

use crate::{
    packed::{Packs, Unpacked, Unpacking},
    tiles::{Block, CELLS_ALONG_A_BLOCK, CELLS_IN_A_BLOCK, EMPTY, MOST_TILES, Tiles, blocks_along},
};

pub const MOST_BLOCKS_LAID_AT_ONCE: usize = MOST_TILES / CELLS_IN_A_BLOCK;
const BLOCKS_WHOSE_PLACES_WEIGH_AS_ONE: usize = 4096;
const LEAST_CELLS_OF_A_RUN: usize = 3;
const NO_MORE_RUNS: u8 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub bytes: usize,
    pub blocks: usize,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unlaid {
    #[error("its bytes are none that were written")]
    Unpacking {
        #[from]
        source: Unpacking,
    },
    #[error("a grid {wide} wide and {high} high is none")]
    NoSuchSize { wide: u64, high: u64 },
    #[error("cells are laid in a grid that was never told")]
    NoGridToLayThemIn,
    #[error("cells past the last of a grid are laid")]
    PastTheGrid,
    #[error("cells past the last of a block are laid")]
    PastTheBlock,
    #[error("{0} is no tile")]
    NotATile(u64),
    #[error("more than {most} blocks of cells are laid at once")]
    TooMany { most: usize },
}

type Result<T> = std::result::Result<T, Unlaid>;

impl Room {
    pub const ENDLESS: Self = Self {
        bytes: usize::MAX,
        blocks: usize::MAX,
    };

    const fn is_left_for(self, bytes: usize) -> bool {
        self.blocks > 0 && bytes < self.bytes
    }

    const fn is_taken_by(&mut self, bytes: usize, blocks: usize) {
        self.bytes = self.bytes.saturating_sub(bytes);
        self.blocks = self.blocks.saturating_sub(blocks);
    }
}

const fn packed(tile: Option<u32>) -> u64 {
    match tile {
        None => 0,
        Some(tile) => tile as u64 + 1,
    }
}

fn unpacked(tile: u64) -> Result<Option<u32>> {
    tile.checked_sub(1)
        .map(|tile| u32::try_from(tile).map_err(|_| Unlaid::NotATile(tile)))
        .transpose()
}

fn length_of_a_run(laid: &[(usize, Option<u32>)]) -> usize {
    let Some((first, tile)) = laid.first() else {
        return 0;
    };

    laid.iter()
        .enumerate()
        .take_while(|(along, (cell, held))| *cell == first + along && held == tile)
        .count()
}

fn length_of_what_is_no_run(laid: &[(usize, Option<u32>)]) -> usize {
    let mut along = 0;

    while along < laid.len() && laid[along].0 == laid[0].0 + along {
        let run = length_of_a_run(&laid[along..]);

        if run >= LEAST_CELLS_OF_A_RUN {
            break;
        }

        along += run;
    }

    along
}

fn block_packed(before: &Block, after: &Block, [wide, high]: [usize; 2], into: &mut Vec<u8>) {
    let unlike: Vec<(usize, Option<u32>)> = (0..high)
        .flat_map(|row| {
            let along = row * CELLS_ALONG_A_BLOCK..row * CELLS_ALONG_A_BLOCK + wide;

            before[along.clone()]
                .iter()
                .zip(&after[along])
                .enumerate()
                .filter_map(move |(column, (was, is))| {
                    (was != is).then_some((row * wide + column, *is))
                })
        })
        .collect();
    let mut laid = unlike.as_slice();
    let mut reached = 0;

    while let Some((first, tile)) = laid.first() {
        let run = length_of_a_run(laid);
        let is_a_run = run >= LEAST_CELLS_OF_A_RUN;

        let cells = if is_a_run {
            run
        } else {
            length_of_what_is_no_run(laid)
        };

        into.pack_count((cells as u64) << 1 | u64::from(is_a_run));
        into.pack_count((first - reached) as u64);

        if is_a_run {
            into.pack_count(packed(*tile));
        } else {
            for (_, tile) in &laid[..cells] {
                into.pack_count(packed(*tile));
            }
        }

        reached = first + cells;
        laid = &laid[cells..];
    }

    into.push(NO_MORE_RUNS);
}

fn block_unpacked(
    into: &mut Block,
    [wide, high]: [usize; 2],
    bytes: &mut Unpacked<'_>,
) -> Result<()> {
    let mut reached = 0;

    loop {
        let run = bytes.count()?;

        if run == u64::from(NO_MORE_RUNS) {
            return Ok(());
        }

        let cells = usize::try_from(run >> 1).map_err(|_| Unlaid::PastTheBlock)?;
        let first = usize::try_from(bytes.count()?)
            .ok()
            .and_then(|passed| passed.checked_add(reached))
            .ok_or(Unlaid::PastTheBlock)?;

        let past = first
            .checked_add(cells)
            .filter(|past| *past <= wide * high)
            .ok_or(Unlaid::PastTheBlock)?;
        let is_a_run = run & 1 == 1;
        let mut tile = None;

        for (along, cell) in (first..past).enumerate() {
            if along == 0 || !is_a_run {
                tile = unpacked(bytes.count()?)?;
            }

            into[cell / wide * CELLS_ALONG_A_BLOCK + cell % wide] = tile;
        }

        reached = past;
    }
}

impl Tiles {
    fn weighs_beside_its_blocks(&self) -> usize {
        self.blocks.len() / BLOCKS_WHOSE_PLACES_WEIGH_AS_ONE + 1
    }

    pub(crate) fn blocks_laid(&self) -> usize {
        let laid = self
            .blocks
            .iter()
            .filter(|block| !Arc::ptr_eq(block, &EMPTY))
            .count();

        laid + self.weighs_beside_its_blocks()
    }

    fn cells_of(&self, block: usize) -> [usize; 2] {
        let along = blocks_along(self.wide);
        let left = |cells: usize, block: usize| {
            (cells - block * CELLS_ALONG_A_BLOCK).min(CELLS_ALONG_A_BLOCK)
        };

        [
            left(self.wide, block % along),
            left(self.high, block / along),
        ]
    }

    pub(crate) fn resized(&self, wide: usize, high: usize) -> Self {
        let mut resized = Self::empty(wide, high);
        let along = blocks_along(wide);
        let blocks = Arc::make_mut(&mut resized.blocks);

        for (at, block) in blocks.iter_mut().enumerate() {
            if let Some(held) = self.block(at % along, at / along) {
                *block = Arc::clone(held);
            }
        }

        for at in 0..resized.blocks.len() {
            resized.lets_go_of_what_lies_past(at);
        }

        resized
    }

    fn lets_go_of_what_lies_past(&mut self, block: usize) {
        let [wide, high] = self.cells_of(block);

        let lies_past =
            |cell: usize| cell % CELLS_ALONG_A_BLOCK >= wide || cell / CELLS_ALONG_A_BLOCK >= high;
        let holds_any = self.blocks[block]
            .iter()
            .enumerate()
            .any(|(cell, tile)| tile.is_some() && lies_past(cell));

        if !holds_any {
            return;
        }

        let block = &mut Arc::make_mut(&mut self.blocks)[block];

        for (cell, tile) in Arc::make_mut(block).iter_mut().enumerate() {
            if lies_past(cell) {
                *tile = None;
            }
        }
    }

    pub(crate) fn cells_packed(
        &self,
        before: &Self,
        room: &mut Room,
        into: &mut Vec<u8>,
    ) -> Option<Self> {
        let mut laid = Vec::new();
        let mut count = 0;
        let mut past = 0;
        let mut told = None;

        room.is_taken_by(0, self.weighs_beside_its_blocks());

        for (at, (was, is)) in before.blocks.iter().zip(self.blocks.iter()).enumerate() {
            if Arc::ptr_eq(was, is) || was == is {
                continue;
            }

            if count > 0 && !room.is_left_for(laid.len()) {
                told = Some(at);

                break;
            }

            laid.pack_count((at - past) as u64);
            block_packed(was, is, self.cells_of(at), &mut laid);
            room.is_taken_by(0, 1);
            count += 1;
            past = at + 1;
        }

        room.is_taken_by(laid.len(), 0);
        into.pack_count(count);
        into.extend_from_slice(&laid);

        told.map(|told| {
            let blocks = self.blocks[..told].iter().chain(&before.blocks[told..]);

            Self {
                blocks: Arc::new(blocks.cloned().collect()),
                ..*self
            }
        })
    }

    pub(crate) fn cells_unpacked(
        mut self,
        bytes: &mut Unpacked<'_>,
        room: &mut Room,
    ) -> Result<Self> {
        let weighs = self.weighs_beside_its_blocks();
        let count = bytes.count()?;
        let mut past = 0;

        if weighs > room.blocks {
            return Err(Unlaid::TooMany {
                most: MOST_BLOCKS_LAID_AT_ONCE,
            });
        }

        room.is_taken_by(0, weighs);

        for _ in 0..count {
            let at = usize::try_from(bytes.count()?)
                .ok()
                .and_then(|passed| passed.checked_add(past))
                .filter(|at| *at < self.blocks.len())
                .ok_or(Unlaid::PastTheGrid)?;

            if room.blocks == 0 {
                return Err(Unlaid::TooMany {
                    most: MOST_BLOCKS_LAID_AT_ONCE,
                });
            }

            let cells = self.cells_of(at);
            let block = &mut Arc::make_mut(&mut self.blocks)[at];

            room.is_taken_by(0, 1);
            block_unpacked(Arc::make_mut(block), cells, bytes)?;

            if block.iter().all(Option::is_none) {
                *block = Arc::clone(&EMPTY);
            }

            past = at + 1;
        }

        Ok(self)
    }

    pub(crate) fn size_unpacked(
        before: Option<&Self>,
        bytes: &mut Unpacked<'_>,
        room: &mut Room,
    ) -> Result<Self> {
        let [wide, high] = [bytes.count()?, bytes.count()?];

        let sides = [wide, high].map(|side| usize::try_from(side).ok().filter(|side| *side > 0));

        let [Some(across), Some(down)] = sides else {
            return Err(Unlaid::NoSuchSize { wide, high });
        };

        if across.saturating_mul(down) > MOST_TILES {
            return Err(Unlaid::NoSuchSize { wide, high });
        }

        let blocks = blocks_along(across) * blocks_along(down);

        if blocks / BLOCKS_WHOSE_PLACES_WEIGH_AS_ONE >= room.blocks {
            return Err(Unlaid::TooMany {
                most: MOST_BLOCKS_LAID_AT_ONCE,
            });
        }

        Ok(before.map_or_else(
            || Self::empty(across, down),
            |before| before.resized(across, down),
        ))
    }
}

#[cfg(test)]
mod tests;
