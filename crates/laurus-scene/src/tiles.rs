mod here;
mod laid;
#[cfg(test)]
mod tests;
mod told;
mod written;

use std::{
    fmt::Write,
    sync::{Arc, LazyLock},
};

pub use self::{
    here::PaintedHere,
    laid::{Lie, Tile},
    told::{MOST_BLOCKS_LAID_AT_ONCE, Room, Unlaid},
    written::WrittenTiles,
};
use crate::{
    error::{Error, Result},
    parts::Tilemap,
};

pub const MOST_TILES: usize = 1 << 24;
pub const NO_TILE: &str = ".";
const CELLS_ALONG_A_BLOCK: usize = 64;

const CELLS_IN_A_BLOCK: usize = CELLS_ALONG_A_BLOCK * CELLS_ALONG_A_BLOCK;

type Block = [Option<Tile>; CELLS_IN_A_BLOCK];

static EMPTY: LazyLock<Arc<Block>> = LazyLock::new(|| Arc::new([None; CELLS_IN_A_BLOCK]));

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tiles {
    wide: usize,
    high: usize,
    blocks: Arc<Vec<Arc<Block>>>,
}

const fn within_a_block(column: usize, row: usize) -> usize {
    row % CELLS_ALONG_A_BLOCK * CELLS_ALONG_A_BLOCK + column % CELLS_ALONG_A_BLOCK
}

fn blocks_along(cells: usize) -> usize {
    cells.div_ceil(CELLS_ALONG_A_BLOCK)
}

fn block_of<'a>(rows: impl Iterator<Item = &'a [Option<Tile>]>, from: usize) -> Arc<Block> {
    let mut block = [None; CELLS_IN_A_BLOCK];
    let mut holds_any = false;

    for (into, row) in block.chunks_mut(CELLS_ALONG_A_BLOCK).zip(rows) {
        let held = row.get(from..).unwrap_or_default();

        for (into, tile) in into.iter_mut().zip(held) {
            *into = *tile;
            holds_any |= tile.is_some();
        }
    }

    if holds_any {
        Arc::new(block)
    } else {
        Arc::clone(&EMPTY)
    }
}

impl Tiles {
    pub(crate) fn empty(wide: usize, high: usize) -> Self {
        Self {
            wide,
            high,
            blocks: Arc::new(vec![
                Arc::clone(&EMPTY);
                blocks_along(wide) * blocks_along(high)
            ]),
        }
    }

    pub fn read(text: &str) -> Result<Self> {
        let rows: Vec<Vec<Option<Tile>>> = text
            .trim_matches(|letter: char| letter == '\n' || letter == '\r')
            .lines()
            .enumerate()
            .map(|(row, line)| {
                line.split_whitespace()
                    .enumerate()
                    .map(|(column, word)| match word {
                        NO_TILE => Ok(None),
                        word => Tile::read(word).map(Some).ok_or_else(|| Error::NotATile {
                            row: row + 1,
                            column: column + 1,
                            word: word.to_owned(),
                        }),
                    })
                    .collect()
            })
            .collect::<Result<_>>()?;

        let wide = rows.iter().map(Vec::len).max().unwrap_or(0);

        if wide.saturating_mul(rows.len()) > MOST_TILES {
            return Err(Error::TooManyTiles { most: MOST_TILES });
        }

        if wide == 0 {
            return Ok(Self::default());
        }

        let blocks = rows
            .chunks(CELLS_ALONG_A_BLOCK)
            .flat_map(|rows| {
                (0..wide)
                    .step_by(CELLS_ALONG_A_BLOCK)
                    .map(move |from| block_of(rows.iter().map(Vec::as_slice), from))
            })
            .collect();

        Ok(Self {
            wide,
            high: rows.len(),
            blocks: Arc::new(blocks),
        })
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        tilemap.tiles.grid()
    }

    pub const fn wide(&self) -> usize {
        self.wide
    }

    pub const fn high(&self) -> usize {
        self.high
    }

    fn block_at(&self, column: usize, row: usize) -> usize {
        row / CELLS_ALONG_A_BLOCK * blocks_along(self.wide) + column / CELLS_ALONG_A_BLOCK
    }

    fn block(&self, across: usize, down: usize) -> Option<&Arc<Block>> {
        let blocks = blocks_along(self.wide);

        (across < blocks)
            .then(|| self.blocks.get(down * blocks + across))
            .flatten()
    }

    pub fn number_at(&self, column: usize, row: usize) -> Option<u32> {
        self.at(column, row).map(Tile::number)
    }

    pub fn at(&self, column: usize, row: usize) -> Option<Tile> {
        if column >= self.wide || row >= self.high {
            return None;
        }

        self.blocks[self.block_at(column, row)][within_a_block(column, row)]
    }

    pub fn holds(&self, [column, row]: [i64; 2]) -> bool {
        let within = |at: i64, size: usize| usize::try_from(at).is_ok_and(|at| at < size);

        within(column, self.wide) && within(row, self.high)
    }

    pub fn put(&mut self, cell: [usize; 2], number: Option<u32>) -> bool {
        match number.map(Tile::plain) {
            None => self.lay(cell, None),
            Some(Some(tile)) => self.lay(cell, Some(tile)),
            Some(None) => false,
        }
    }

    pub fn lay(&mut self, [column, row]: [usize; 2], tile: Option<Tile>) -> bool {
        if column >= self.wide || row >= self.high || self.at(column, row) == tile {
            return false;
        }

        let block = self.block_at(column, row);
        let blocks = Arc::make_mut(&mut self.blocks);

        Arc::make_mut(&mut blocks[block])[within_a_block(column, row)] = tile;

        true
    }

    pub fn is_of_the_size_of(&self, other: &Self) -> bool {
        [self.wide, self.high] == [other.wide, other.high]
    }

    pub fn is_alike_within(&self, other: &Self, from: [usize; 2], to: [usize; 2]) -> bool {
        if Arc::ptr_eq(&self.blocks, &other.blocks) {
            return true;
        }

        let blocks =
            |axis: usize| from[axis] / CELLS_ALONG_A_BLOCK..to[axis].div_ceil(CELLS_ALONG_A_BLOCK);
        let cells = |axis: usize, block: usize| {
            let first = block * CELLS_ALONG_A_BLOCK;

            from[axis].max(first)..to[axis].min(first + CELLS_ALONG_A_BLOCK)
        };
        let shares_the_block = |across: usize, down: usize| {
            self.block(across, down)
                .zip(other.block(across, down))
                .is_some_and(|(one, other)| Arc::ptr_eq(one, other))
        };

        blocks(1).all(|down| {
            blocks(0).all(|across| {
                shares_the_block(across, down)
                    || cells(1, down).all(|row| {
                        cells(0, across).all(|column| self.at(column, row) == other.at(column, row))
                    })
            })
        })
    }

    pub fn is_bare_within(&self, from: [usize; 2], to: [usize; 2]) -> bool {
        let to = [to[0].min(self.wide), to[1].min(self.high)];
        let blocks =
            |axis: usize| from[axis] / CELLS_ALONG_A_BLOCK..to[axis].div_ceil(CELLS_ALONG_A_BLOCK);

        blocks(1).all(|down| {
            blocks(0).all(|across| {
                self.block(across, down)
                    .is_none_or(|block| Arc::ptr_eq(block, &EMPTY))
            })
        })
    }

    pub fn cells_unlike(&self, other: &Self) -> Vec<[usize; 2]> {
        if !self.is_of_the_size_of(other) || Arc::ptr_eq(&self.blocks, &other.blocks) {
            return Vec::new();
        }

        let along = blocks_along(self.wide);

        self.blocks
            .iter()
            .zip(other.blocks.iter())
            .enumerate()
            .filter(|(_, (one, other))| !Arc::ptr_eq(one, other))
            .flat_map(|(at, (one, other))| {
                let first = [at % along, at / along].map(|block| block * CELLS_ALONG_A_BLOCK);

                one.iter()
                    .zip(other.iter())
                    .enumerate()
                    .filter(|(_, (one, other))| one != other)
                    .map(move |(cell, _)| {
                        [
                            first[0] + cell % CELLS_ALONG_A_BLOCK,
                            first[1] + cell / CELLS_ALONG_A_BLOCK,
                        ]
                    })
            })
            .collect()
    }

    fn row(&self, row: usize) -> impl Iterator<Item = Option<Tile>> + '_ {
        let blocks = blocks_along(self.wide);
        let first = row / CELLS_ALONG_A_BLOCK * blocks;
        let from = within_a_block(0, row);

        self.blocks[first..first + blocks]
            .iter()
            .flat_map(move |block| block[from..from + CELLS_ALONG_A_BLOCK].iter().copied())
            .take(self.wide)
    }

    pub fn grown_to_hold(&mut self, least: [i64; 2], most: [i64; 2]) -> Result<[i64; 2]> {
        let size = [self.wide, self.high].map(|side| i64::try_from(side).unwrap_or(i64::MAX));
        let is_empty = self.wide == 0;

        let from: [i64; 2] = std::array::from_fn(|axis| {
            if is_empty {
                least[axis]
            } else {
                least[axis].min(0)
            }
        });
        let to: [i64; 2] = std::array::from_fn(|axis| {
            if is_empty {
                most[axis]
            } else {
                most[axis].max(size[axis] - 1)
            }
        });

        let sides: [usize; 2] = std::array::from_fn(|axis| {
            to[axis]
                .checked_sub(from[axis])
                .and_then(|apart| apart.checked_add(1))
                .and_then(|side| usize::try_from(side).ok())
                .unwrap_or(usize::MAX)
        });

        if sides[0].saturating_mul(sides[1]) > MOST_TILES {
            return Err(Error::TooManyTiles { most: MOST_TILES });
        }

        if !is_empty && sides == [self.wide, self.high] {
            return Ok([0, 0]);
        }

        let [wide, high] = sides;
        let [across, down] = [0, 1].map(|axis| usize::try_from(-from[axis]).unwrap_or(0));

        let mut grown = Self::empty(wide, high);

        for row in 0..self.high {
            for (column, tile) in self.row(row).enumerate() {
                grown.lay([column + across, row + down], tile);
            }
        }

        *self = grown;

        Ok(from)
    }

    pub fn written(&self) -> String {
        let mut text = String::new();

        for row in 0..self.high {
            for (column, tile) in self.row(row).enumerate() {
                if column > 0 {
                    text.push(' ');
                }

                match tile {
                    Some(tile) => write!(text, "{tile}").unwrap_or_default(),
                    None => text.push_str(NO_TILE),
                }
            }

            text.push('\n');
        }

        text
    }
}
