mod layout;
mod sides;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    mem,
};

pub use self::{layout::Layout, sides::Sides};
use crate::{
    error::{Error, Result},
    parts::Tilemap,
    tiles::Tiles,
};

pub const MOST_KINDS: usize = 256;
pub const MOST_TILES_OF_KINDS: usize = 1 << 14;
const BEFORE_ITS_SIDES: char = ':';
const BEFORE_A_KIND_IT_JOINS: char = '+';

pub type Cell = [usize; 2];
type Joins = Option<Sides>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaidOut {
    pub layout: Layout,
    pub first: u32,
    pub across: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painted {
    Tile(Option<u32>),
    Kind(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileKind {
    name: String,
    laid_out: Option<LaidOut>,
    joins: BTreeSet<String>,
    marked: BTreeMap<u32, Joins>,
    tiles: BTreeMap<u32, Joins>,
    heeds_corners: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    all: Vec<TileKind>,
    joined: Vec<BTreeSet<usize>>,
    whose: BTreeMap<u32, usize>,
}

pub fn may_name_a_kind(name: &str) -> bool {
    name != crate::tiles::NO_TILE
        && !name.is_empty()
        && !name.contains(|letter: char| letter.is_whitespace() || letter == BEFORE_ITS_SIDES)
        && name.parse::<u32>().is_err()
}

fn number(line: usize, word: Option<&&str>) -> Result<u32> {
    word.and_then(|word| word.parse().ok())
        .ok_or(Error::LaidOutFromNowhere { line })
}

fn marked(line: usize, word: &str) -> Result<(u32, Joins)> {
    let not_a_mark = || Error::NotAMark {
        line,
        word: word.to_owned(),
    };
    let tile = |said: &str| said.parse::<u32>().map_err(|_| not_a_mark());

    match word.split_once(BEFORE_ITS_SIDES) {
        None => Ok((tile(word)?, None)),
        Some((said, sides)) => Ok((
            tile(said)?,
            Some(Sides::named(sides).ok_or_else(not_a_mark)?),
        )),
    }
}

impl TileKind {
    fn made(
        name: String,
        laid_out: Option<LaidOut>,
        joins: BTreeSet<String>,
        marked: BTreeMap<u32, Joins>,
    ) -> Self {
        let mut tiles: BTreeMap<u32, Joins> = laid_out
            .map(|laid| laid.layout.tiles(laid.first, laid.across))
            .into_iter()
            .flatten()
            .map(|(tile, sides)| (tile, Some(sides)))
            .collect();

        tiles.extend(marked.iter().map(|(tile, joins)| (*tile, *joins)));

        let heeds_corners = tiles.values().flatten().any(|sides| sides.has_a_corner());

        Self {
            name,
            laid_out,
            joins,
            marked,
            tiles,
            heeds_corners,
        }
    }

    fn read(line: usize, text: &str) -> Result<Self> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let Some((name, words)) = words
            .split_first()
            .filter(|(name, _)| may_name_a_kind(name))
        else {
            return Err(Error::NotAKind { line });
        };

        let (laid_out, words) = match words.first().and_then(|word| Layout::named(word)) {
            None => (None, words),

            Some(layout) if layout.is_a_block() => (
                Some(LaidOut {
                    layout,
                    first: number(line, words.get(1))?,
                    across: number(line, words.get(2))?,
                }),
                &words[3..],
            ),

            Some(layout) => (
                Some(LaidOut {
                    layout,
                    first: number(line, words.get(1))?,
                    across: 0,
                }),
                &words[2..],
            ),
        };
        let (joins, words): (Vec<&str>, Vec<&str>) = words
            .iter()
            .partition(|word| word.starts_with(BEFORE_A_KIND_IT_JOINS));
        let joins = joins
            .iter()
            .map(|word| {
                word.strip_prefix(BEFORE_A_KIND_IT_JOINS)
                    .filter(|other| may_name_a_kind(other))
                    .map(str::to_owned)
                    .ok_or_else(|| Error::NotAMark {
                        line,
                        word: (*word).to_owned(),
                    })
            })
            .collect::<Result<_>>()?;
        let marked = words
            .iter()
            .map(|word| marked(line, word))
            .collect::<Result<_>>()?;

        Ok(Self::made((*name).to_owned(), laid_out, joins, marked))
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub const fn laid_out(&self) -> Option<LaidOut> {
        self.laid_out
    }

    pub fn joins(&self) -> impl Iterator<Item = &str> {
        self.joins.iter().map(String::as_str)
    }

    pub fn tiles(&self) -> impl Iterator<Item = (u32, Option<Sides>)> {
        self.tiles.iter().map(|(tile, joins)| (*tile, *joins))
    }

    pub fn holds(&self, tile: u32) -> bool {
        self.tiles.contains_key(&tile)
    }

    pub fn sides_of(&self, tile: u32) -> Option<Sides> {
        self.tiles.get(&tile).copied().flatten()
    }

    fn strays(&self, sides: Sides, around: Sides) -> u32 {
        let wanted = if self.heeds_corners {
            around
        } else {
            around.edges()
        };

        sides.strays_from(wanted)
    }

    fn least_strayed(&self, around: Sides) -> Option<(u32, u32)> {
        self.tiles()
            .filter_map(|(tile, sides)| Some((self.strays(sides?, around), tile)))
            .min()
    }

    fn fits(&self, tile: u32, around: Sides) -> bool {
        self.sides_of(tile).is_some_and(|sides| {
            self.least_strayed(around)
                .is_some_and(|(least, _)| self.strays(sides, around) == least)
        })
    }

    pub fn tile_among(&self, around: Sides, already: Option<u32>) -> Option<u32> {
        already
            .filter(|tile| self.fits(*tile, around))
            .or_else(|| self.least_strayed(around).map(|(_, tile)| tile))
            .or_else(|| self.tiles.keys().next().copied())
    }

    pub fn looks_like(&self) -> Option<u32> {
        self.tile_among(Sides::ALONE, None)
    }

    fn write(&self, text: &mut String) {
        text.push_str(&self.name);

        if let Some(LaidOut {
            layout,
            first,
            across,
        }) = self.laid_out
        {
            write!(text, " {} {first}", layout.name()).ok();

            if layout.is_a_block() {
                write!(text, " {across}").ok();
            }
        }

        for other in &self.joins {
            write!(text, " {BEFORE_A_KIND_IT_JOINS}{other}").ok();
        }

        for (tile, joins) in &self.marked {
            match joins {
                None => write!(text, " {tile}").ok(),
                Some(sides) => write!(text, " {tile}{BEFORE_ITS_SIDES}{sides}").ok(),
            };
        }

        text.push('\n');
    }
}

impl Kinds {
    fn of_all(all: Vec<TileKind>) -> Result<Self> {
        if all.len() > MOST_KINDS {
            return Err(Error::TooManyKinds { most: MOST_KINDS });
        }

        let mut whose = BTreeMap::new();
        let mut names = BTreeSet::new();

        for (at, kind) in all.iter().enumerate() {
            if !names.insert(kind.name.as_str()) {
                return Err(Error::KindTwice {
                    name: kind.name.clone(),
                });
            }

            for tile in kind.tiles.keys() {
                if let Some(other) = whose.insert(*tile, at) {
                    return Err(Error::TileOfTwoKinds {
                        tile: *tile,
                        one: all[other].name.clone(),
                        other: kind.name.clone(),
                    });
                }
            }

            if whose.len() > MOST_TILES_OF_KINDS {
                return Err(Error::TooManyTilesOfKinds {
                    most: MOST_TILES_OF_KINDS,
                });
            }
        }

        let joined = all
            .iter()
            .enumerate()
            .map(|(at, kind)| {
                kind.joins
                    .iter()
                    .map(|name| {
                        all.iter()
                            .position(|other| other.name == *name)
                            .ok_or_else(|| Error::JoinsNoKind {
                                name: kind.name.clone(),
                                other: name.clone(),
                            })
                    })
                    .chain([Ok(at)])
                    .collect::<Result<_>>()
            })
            .collect::<Result<_>>()?;

        Ok(Self { all, joined, whose })
    }

    pub fn read(text: &str) -> Result<Self> {
        let all = (1..)
            .zip(text.lines())
            .filter(|(_, said)| !said.trim().is_empty())
            .take(MOST_KINDS + 1)
            .map(|(line, said)| TileKind::read(line, said))
            .collect::<Result<_>>()?;

        Self::of_all(all)
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        Self::read(&tilemap.kinds)
    }

    pub fn written(&self) -> String {
        let mut text = String::new();

        for kind in &self.all {
            kind.write(&mut text);
        }

        text
    }

    pub fn iter(&self) -> impl Iterator<Item = &TileKind> {
        self.all.iter()
    }

    pub const fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn at(&self, at: usize) -> Option<&TileKind> {
        self.all.get(at)
    }

    pub fn named(&self, name: &str) -> Option<usize> {
        self.all.iter().position(|kind| kind.name == name)
    }

    pub fn kind_of(&self, tile: u32) -> Option<usize> {
        self.whose.get(&tile).copied()
    }

    pub fn are_alike(&self, one: Option<u32>, other: Option<u32>) -> bool {
        one == other
            || one
                .zip(other)
                .and_then(|(one, other)| self.kind_of(one).zip(self.kind_of(other)))
                .is_some_and(|(one, other)| one == other)
    }

    pub fn with_a_kind(&self, name: &str, laid_out: Option<LaidOut>) -> Result<Self> {
        if !may_name_a_kind(name) {
            return Err(Error::NotAKind {
                line: self.all.len() + 1,
            });
        }

        let mut all = self.all.clone();

        all.push(TileKind::made(
            name.to_owned(),
            laid_out,
            BTreeSet::new(),
            BTreeMap::new(),
        ));

        Self::of_all(all)
    }

    pub fn without(&self, at: usize) -> Self {
        let mut all = self.all.clone();

        if at < all.len() {
            let gone = all.remove(at);

            for kind in &mut all {
                kind.joins.remove(&gone.name);
            }
        }

        Self::of_all(all).unwrap_or_default()
    }

    pub fn renamed(&self, at: usize, name: &str) -> Result<Self> {
        if !may_name_a_kind(name) {
            return Err(Error::NotAKind { line: at + 1 });
        }

        let mut all = self.all.clone();

        if let Some(kind) = all.get_mut(at) {
            let before = mem::replace(&mut kind.name, name.to_owned());

            for kind in &mut all {
                if kind.joins.remove(&before) {
                    kind.joins.insert(name.to_owned());
                }
            }
        }

        Self::of_all(all)
    }

    pub fn joins(&self, at: usize, other: usize) -> bool {
        self.joined
            .get(at)
            .is_some_and(|joined| joined.contains(&other))
    }

    #[must_use]
    pub fn joining(&self, at: usize, other: usize, joins: bool) -> Self {
        let mut all = self.all.clone();

        if at != other
            && let Some(name) = self.at(other).map(|other| other.name.clone())
            && let Some(kind) = all.get_mut(at)
        {
            if joins {
                kind.joins.insert(name);
            } else {
                kind.joins.remove(&name);
            }
        }

        Self::of_all(all).unwrap_or_default()
    }

    pub fn marks(&self, at: usize, tile: u32, joins: Option<Sides>) -> Result<Self> {
        self.with_marks(at, |marked, _| {
            marked.insert(tile, joins.map(Sides::without_loose_corners));
        })
    }

    pub fn lets_go_of(&self, at: usize, tile: u32) -> Result<Self> {
        self.with_marks(at, |marked, laid_out| {
            let is_laid_out = laid_out.is_some_and(|laid| {
                laid.layout
                    .tiles(laid.first, laid.across)
                    .iter()
                    .any(|(laid, _)| *laid == tile)
            });

            if is_laid_out && let Some(laid) = laid_out.take() {
                for (laid, sides) in laid.layout.tiles(laid.first, laid.across) {
                    marked.entry(laid).or_insert(Some(sides));
                }
            }

            marked.remove(&tile);
        })
    }

    fn with_marks(
        &self,
        at: usize,
        changes: impl FnOnce(&mut BTreeMap<u32, Joins>, &mut Option<LaidOut>),
    ) -> Result<Self> {
        let mut all = self.all.clone();

        if let Some(kind) = all.get_mut(at) {
            let mut marked = kind.marked.clone();
            let mut laid_out = kind.laid_out;

            changes(&mut marked, &mut laid_out);
            *kind = TileKind::made(kind.name.clone(), laid_out, kind.joins.clone(), marked);
        }

        Self::of_all(all)
    }

    fn around(&self, tiles: &Tiles, [column, row]: Cell, kind: usize) -> Sides {
        Sides::AROUND
            .into_iter()
            .filter(|away| {
                beside([column, row], *away)
                    .and_then(|[column, row]| tiles.at(column, row))
                    .and_then(|tile| self.kind_of(tile))
                    .is_some_and(|other| self.joins(kind, other))
            })
            .fold(Sides::ALONE, |sides, away| sides.with(Sides::toward(away)))
            .without_loose_corners()
    }

    fn goes_by_the_rules(&self, tiles: &Tiles, cell: Cell) -> Option<(Cell, usize)> {
        let tile = tiles.at(cell[0], cell[1])?;
        let kind = self.kind_of(tile)?;

        self.all[kind]
            .fits(tile, self.around(tiles, cell, kind))
            .then_some((cell, kind))
    }

    pub fn paints(&self, tiles: &mut Tiles, painted: &[(Cell, Painted)]) {
        let mut chosen = if self.is_empty() {
            Vec::new()
        } else {
            self.follow(tiles, painted)
        };

        for (cell, what) in painted {
            let [column, row] = *cell;

            match what {
                Painted::Tile(tile) => {
                    tiles.put(*cell, *tile);
                }

                Painted::Kind(kind) => {
                    let Some(paints) = self.all.get(*kind) else {
                        continue;
                    };
                    let is_of_it = tiles.at(column, row).is_some_and(|tile| paints.holds(tile));

                    if !is_of_it {
                        tiles.put(*cell, paints.looks_like());
                    }

                    chosen.push((*cell, *kind));
                }
            }
        }

        let laid: Vec<(Cell, Option<u32>)> = chosen
            .into_iter()
            .map(|(cell, kind)| {
                let already = tiles.at(cell[0], cell[1]);
                let around = self.around(tiles, cell, kind);

                (cell, self.all[kind].tile_among(around, already))
            })
            .collect();

        for (cell, tile) in laid {
            tiles.put(cell, tile);
        }
    }

    fn follow(&self, tiles: &Tiles, painted: &[(Cell, Painted)]) -> Vec<(Cell, usize)> {
        let mut cells: Vec<Cell> = painted.iter().map(|(cell, _)| *cell).collect();

        cells.sort_unstable();

        let mut around: Vec<Cell> = cells
            .iter()
            .flat_map(|cell| {
                Sides::AROUND
                    .into_iter()
                    .filter_map(|away| beside(*cell, away))
            })
            .filter(|cell| cells.binary_search(cell).is_err())
            .collect();

        around.sort_unstable();
        around.dedup();

        around
            .into_iter()
            .filter_map(|cell| self.goes_by_the_rules(tiles, cell))
            .collect()
    }
}

fn beside([column, row]: Cell, [across, down]: [i64; 2]) -> Option<Cell> {
    let moved = |at: usize, by: i64| at.checked_add_signed(isize::try_from(by).ok()?);

    Some([moved(column, across)?, moved(row, down)?])
}
