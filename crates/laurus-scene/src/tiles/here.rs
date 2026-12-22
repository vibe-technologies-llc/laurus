use std::{collections::BTreeMap, sync::Arc};

use crate::tiles::{Block, CELLS_IN_A_BLOCK, Tiles, WrittenTiles};

const CELLS_OF_A_WORD: usize = u64::BITS as usize;
const WORDS_OF_A_BLOCK: usize = CELLS_IN_A_BLOCK / CELLS_OF_A_WORD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cells([u64; WORDS_OF_A_BLOCK]);

#[derive(Clone, Debug)]
struct Layer {
    at: f64,
    cells: Cells,
}

#[derive(Clone, Debug)]
struct PaintedBlock {
    left: Arc<Block>,
    told_then: Arc<Block>,
    layers: Vec<Layer>,
}

#[derive(Clone, Debug)]
struct LaidWhole {
    at: f64,
    left: WrittenTiles,
    told_then: Option<WrittenTiles>,
}

#[derive(Clone, Debug, Default)]
pub struct PaintedHere {
    blocks: BTreeMap<usize, PaintedBlock>,
    whole: Option<LaidWhole>,
}

impl Cells {
    const NONE: Self = Self([0; WORDS_OF_A_BLOCK]);

    fn that(holds: impl Fn(usize) -> bool) -> Self {
        let mut cells = Self::NONE;

        for (word, bits) in cells.0.iter_mut().enumerate() {
            for bit in 0..CELLS_OF_A_WORD {
                *bits |= u64::from(holds(word * CELLS_OF_A_WORD + bit)) << bit;
            }
        }

        cells
    }

    fn unlike(one: &Arc<Block>, other: &Arc<Block>) -> Self {
        if Arc::ptr_eq(one, other) {
            Self::NONE
        } else {
            Self::that(|cell| one[cell] != other[cell])
        }
    }

    fn with(self, other: Self, taken: impl Fn(u64, u64) -> u64) -> Self {
        Self(std::array::from_fn(|word| {
            taken(self.0[word], other.0[word])
        }))
    }

    fn and(self, other: Self) -> Self {
        self.with(other, |one, other| one & other)
    }

    fn or(self, other: Self) -> Self {
        self.with(other, |one, other| one | other)
    }

    fn but(self, other: Self) -> Self {
        self.with(other, |one, other| one & !other)
    }

    fn is_empty(&self) -> bool {
        *self == Self::NONE
    }

    fn each(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(word, bits)| {
            (0..CELLS_OF_A_WORD)
                .filter(move |bit| bits >> bit & 1 == 1)
                .map(move |bit| word * CELLS_OF_A_WORD + bit)
        })
    }
}

fn taken_over(into: &mut Arc<Block>, from: &Block, cells: Cells) {
    if cells.is_empty() {
        return;
    }

    let into = Arc::make_mut(into);

    for cell in cells.each() {
        into[cell] = from[cell];
    }
}

impl PaintedBlock {
    fn waiting(&self) -> Cells {
        self.layers
            .iter()
            .fold(Cells::NONE, |all, layer| all.or(layer.cells))
    }

    fn keeps(&mut self, cells: Cells) {
        self.layers.retain_mut(|layer| {
            layer.cells = layer.cells.and(cells);

            !layer.cells.is_empty()
        });
    }

    fn is_painted(&mut self, here: &Arc<Block>, told: &Arc<Block>, at: f64) {
        let waiting = self.waiting();
        let unlike = Cells::unlike(here, told);

        let painted = unlike.but(waiting.but(Cells::unlike(here, &self.left)));

        taken_over(&mut self.told_then, told, painted.but(waiting));
        self.keeps(unlike.but(painted));

        if !painted.is_empty() {
            self.layers.push(Layer { at, cells: painted });
        }

        self.left = Arc::clone(here);
    }
}

fn of_one_size(here: &WrittenTiles, told: &WrittenTiles) -> Option<[Tiles; 2]> {
    let both = [here.grid().ok()?, told.grid().ok()?];

    both[0].is_of_the_size_of(&both[1]).then_some(both)
}

impl PaintedHere {
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.whole.is_none()
    }

    pub fn is_painted(&mut self, here: &WrittenTiles, told: Option<&WrittenTiles>, at: f64) {
        let Some([here, told]) = told.and_then(|told| of_one_size(here, told)) else {
            self.blocks.clear();

            let told_then = self
                .whole
                .take()
                .map_or_else(|| told.cloned(), |whole| whole.told_then);

            self.whole = Some(LaidWhole {
                at,
                left: here.clone(),
                told_then,
            });

            return;
        };

        self.whole = None;

        for (block, (here, told)) in here.blocks.iter().zip(told.blocks.iter()).enumerate() {
            if let Some(painted) = self.blocks.get_mut(&block) {
                painted.is_painted(here, told, at);

                continue;
            }

            let cells = Cells::unlike(here, told);

            if !cells.is_empty() {
                self.blocks.insert(
                    block,
                    PaintedBlock {
                        left: Arc::clone(here),
                        told_then: Arc::clone(told),
                        layers: vec![Layer { at, cells }],
                    },
                );
            }
        }

        self.blocks.retain(|_, block| !block.layers.is_empty());
    }

    pub fn stays_over(&mut self, here: &WrittenTiles, told: &WrittenTiles) -> Option<WrittenTiles> {
        if let Some(whole) = &mut self.whole {
            let told_then = whole.told_then.get_or_insert_with(|| told.clone());
            let has_the_host_said_nothing_new = told_then.lies_as(told);

            return (has_the_host_said_nothing_new && !here.lies_as(told)).then(|| here.clone());
        }

        if self.blocks.is_empty() {
            return None;
        }

        let Some([here, mut told]) = of_one_size(here, told) else {
            self.blocks.clear();

            return None;
        };

        let mut stays = false;

        self.blocks.retain(|at, painted| {
            let (Some(here), Some(told)) = (
                here.blocks.get(*at),
                Arc::make_mut(&mut told.blocks).get_mut(*at),
            ) else {
                return false;
            };

            painted.keeps(Cells::that(|cell| painted.told_then[cell] == told[cell]));

            let waiting = painted.waiting();

            stays |= !waiting.is_empty();
            taken_over(told, here, waiting);

            !waiting.is_empty()
        });

        stays.then(|| told.into())
    }

    pub fn goes_back(
        &mut self,
        here: &WrittenTiles,
        told: Option<&WrittenTiles>,
        until: f64,
    ) -> Option<WrittenTiles> {
        if let Some(whole) = self.whole.take_if(|whole| whole.at <= until) {
            return told
                .filter(|told| whole.left.lies_as(here) && !here.lies_as(told))
                .cloned();
        }

        let is_due = |layer: &Layer| layer.at <= until;

        if !self
            .blocks
            .values()
            .any(|block| block.layers.iter().any(is_due))
        {
            return None;
        }

        let Some([mut here, told]) = told.and_then(|told| of_one_size(here, told)) else {
            self.blocks.clear();

            return None;
        };

        let mut goes_back = false;

        self.blocks.retain(|at, painted| {
            let due = painted
                .layers
                .extract_if(.., |layer| is_due(layer))
                .fold(Cells::NONE, |all, layer| all.or(layer.cells));
            let (Some(now), Some(told)) = (here.blocks.get(*at), told.blocks.get(*at)) else {
                return false;
            };

            let due = due
                .but(Cells::unlike(now, &painted.left))
                .and(Cells::unlike(now, told));

            if !due.is_empty() {
                goes_back = true;
                taken_over(&mut Arc::make_mut(&mut here.blocks)[*at], told, due);
            }

            !painted.layers.is_empty()
        });

        goes_back.then(|| here.into())
    }
}

#[cfg(test)]
mod tests;
