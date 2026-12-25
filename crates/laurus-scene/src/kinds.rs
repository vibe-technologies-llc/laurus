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
    lattice::Weave,
    parts::Tilemap,
    tiles::{Tile, Tiles},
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
    Tile(Option<Tile>),
    Kind(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileKind {
    name: String,
    laid_out: Option<LaidOut>,
    joins: BTreeSet<String>,
    marked: BTreeMap<Tile, Joins>,
    tiles: BTreeMap<Tile, Joins>,
    heeds_corners: bool,
    weave: Weave,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    weave: Weave,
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

fn may_be_given(name: &str, line: usize) -> Result<()> {
    if !may_name_a_kind(name) {
        return Err(Error::NotAKind { line });
    }

    if Tile::read(name).is_some() {
        return Err(Error::KindNamedLikeATile {
            name: name.to_owned(),
        });
    }

    Ok(())
}

fn number(line: usize, word: Option<&&str>) -> Result<u32> {
    word.and_then(|word| word.parse().ok())
        .ok_or(Error::LaidOutFromNowhere { line })
}

fn marked(weave: Weave, line: usize, word: &str) -> Result<(Tile, Joins)> {
    let not_a_mark = || Error::NotAMark {
        line,
        word: word.to_owned(),
    };
    let tile = |said: &str| Tile::read(said).ok_or_else(not_a_mark);

    match word.split_once(BEFORE_ITS_SIDES) {
        None => Ok((tile(word)?, None)),

        Some((said, sides)) => {
            let tile = tile(said)?;
            let named = Sides::named(sides).ok_or_else(not_a_mark)?;
            let sides = named.as_they_can_be(weave);

            if weave.is_of_hexagons() && named != Sides::ALL && named != sides {
                return Err(Error::NoSideOfTheGrid {
                    line,
                    word: word.to_owned(),
                    grid: weave.name(),
                });
            }

            Ok((tile, Some(sides)))
        }
    }
}

impl TileKind {
    fn made(
        weave: Weave,
        name: String,
        laid_out: Option<LaidOut>,
        joins: BTreeSet<String>,
        marked: BTreeMap<Tile, Joins>,
    ) -> Self {
        let mut tiles: BTreeMap<Tile, Joins> = laid_out
            .map(|laid| laid.layout.tiles(weave, laid.first, laid.across))
            .into_iter()
            .flatten()
            .filter_map(|(number, sides)| Some((Tile::plain(number)?, Some(sides))))
            .collect();

        tiles.extend(marked.iter().map(|(tile, joins)| (*tile, *joins)));

        let heeds_corners =
            weave.is_of_hexagons() || tiles.values().flatten().any(|sides| sides.has_a_corner());

        Self {
            name,
            laid_out,
            joins,
            marked,
            tiles,
            heeds_corners,
            weave,
        }
    }

    fn read(weave: Weave, line: usize, text: &str) -> Result<Self> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let Some((name, words)) = words
            .split_first()
            .filter(|(name, _)| may_name_a_kind(name))
        else {
            return Err(Error::NotAKind { line });
        };

        if let Some(layout) = words.first().and_then(|word| Layout::named(word))
            && !layout.is_of(weave)
        {
            return Err(Error::LayoutOfAnotherGrid {
                line,
                layout: layout.name(),
                grid: weave.name(),
            });
        }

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
            .map(|word| marked(weave, line, word))
            .collect::<Result<_>>()?;

        Ok(Self::made(
            weave,
            (*name).to_owned(),
            laid_out,
            joins,
            marked,
        ))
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

    pub fn tiles(&self) -> impl Iterator<Item = (Tile, Option<Sides>)> {
        self.tiles.iter().map(|(tile, joins)| (*tile, *joins))
    }

    pub fn numbers(&self) -> BTreeSet<u32> {
        self.tiles.keys().map(|tile| tile.number()).collect()
    }

    pub fn holds(&self, number: u32) -> bool {
        Tile::plain(number).is_some_and(|plain| {
            self.tiles
                .range(plain..)
                .next()
                .is_some_and(|(tile, _)| tile.number() == number)
        })
    }

    pub fn sides_of(&self, number: u32) -> Option<Sides> {
        self.sides_as_it_lies(Tile::plain(number)?)
    }

    fn sides_as_it_lies(&self, tile: Tile) -> Option<Sides> {
        self.tiles.get(&tile).copied().flatten()
    }

    pub fn is_named_like_a_tile(&self) -> bool {
        Tile::read(&self.name).is_some()
    }

    fn strays(&self, sides: Sides, around: Sides) -> u32 {
        let wanted = if self.heeds_corners {
            around
        } else {
            around.edges()
        };

        sides.strays_from(wanted, self.weave)
    }

    fn least_strayed(&self, around: Sides) -> Option<(u32, Tile)> {
        self.tiles()
            .filter_map(|(tile, sides)| Some((self.strays(sides?, around), tile)))
            .min()
    }

    fn fits(&self, tile: Tile, around: Sides) -> bool {
        self.sides_as_it_lies(tile).is_some_and(|sides| {
            self.least_strayed(around)
                .is_some_and(|(least, _)| self.strays(sides, around) == least)
        })
    }

    pub fn tile_among(&self, around: Sides, already: Option<Tile>) -> Option<Tile> {
        already
            .filter(|tile| self.fits(*tile, around))
            .or_else(|| self.least_strayed(around).map(|(_, tile)| tile))
            .or_else(|| self.tiles.keys().next().copied())
    }

    pub fn looks_like(&self) -> Option<Tile> {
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

                Some(sides) => {
                    let sides = sides.written_on(self.weave);

                    write!(text, " {tile}{BEFORE_ITS_SIDES}{sides}").ok()
                }
            };
        }

        text.push('\n');
    }
}

impl Kinds {
    fn of_all(weave: Weave, all: Vec<TileKind>) -> Result<Self> {
        if all.len() > MOST_KINDS {
            return Err(Error::TooManyKinds { most: MOST_KINDS });
        }

        let mut whose = BTreeMap::new();
        let mut marked_in_all = 0;
        let mut names = BTreeSet::new();

        for (at, kind) in all.iter().enumerate() {
            if !names.insert(kind.name.as_str()) {
                return Err(Error::KindTwice {
                    name: kind.name.clone(),
                });
            }

            for number in kind.numbers() {
                if let Some(other) = whose.insert(number, at) {
                    return Err(Error::TileOfTwoKinds {
                        tile: number,
                        one: all[other].name.clone(),
                        other: kind.name.clone(),
                    });
                }
            }

            marked_in_all += kind.tiles.len();

            if marked_in_all > MOST_TILES_OF_KINDS {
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

        Ok(Self {
            weave,
            all,
            joined,
            whose,
        })
    }

    pub fn read(text: &str) -> Result<Self> {
        Self::read_on(Weave::Square, text)
    }

    pub fn read_on(weave: Weave, text: &str) -> Result<Self> {
        let all = (1..)
            .zip(text.lines())
            .filter(|(_, said)| !said.trim().is_empty())
            .take(MOST_KINDS + 1)
            .map(|(line, said)| TileKind::read(weave, line, said))
            .collect::<Result<_>>()?;

        Self::of_all(weave, all)
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        Self::read_on(Weave::of_or_square(tilemap), &tilemap.kinds)
    }

    pub const fn weave(&self) -> Weave {
        self.weave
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

    pub fn are_alike(&self, one: Option<Tile>, other: Option<Tile>) -> bool {
        one == other
            || one
                .zip(other)
                .and_then(|(one, other)| {
                    self.kind_of(one.number()).zip(self.kind_of(other.number()))
                })
                .is_some_and(|(one, other)| one == other)
    }

    pub fn with_a_kind(&self, name: &str, laid_out: Option<LaidOut>) -> Result<Self> {
        may_be_given(name, self.all.len() + 1)?;

        let mut all = self.all.clone();

        all.push(TileKind::made(
            self.weave,
            name.to_owned(),
            laid_out,
            BTreeSet::new(),
            BTreeMap::new(),
        ));

        Self::of_all(self.weave, all)
    }

    pub fn without(&self, at: usize) -> Self {
        let mut all = self.all.clone();

        if at < all.len() {
            let gone = all.remove(at);

            for kind in &mut all {
                kind.joins.remove(&gone.name);
            }
        }

        Self::of_all(self.weave, all).unwrap_or_default()
    }

    pub fn renamed(&self, at: usize, name: &str) -> Result<Self> {
        may_be_given(name, at + 1)?;

        let mut all = self.all.clone();

        if let Some(kind) = all.get_mut(at) {
            let before = mem::replace(&mut kind.name, name.to_owned());

            for kind in &mut all {
                if kind.joins.remove(&before) {
                    kind.joins.insert(name.to_owned());
                }
            }
        }

        Self::of_all(self.weave, all)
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

        Self::of_all(self.weave, all).unwrap_or_default()
    }

    pub fn marks(&self, at: usize, number: u32, joins: Option<Sides>) -> Result<Self> {
        self.with_marks(at, |marked, _| {
            if let Some(tile) = Tile::plain(number) {
                marked.insert(tile, joins.map(|sides| sides.as_they_can_be(self.weave)));
            }
        })
    }

    pub fn lets_go_of(&self, at: usize, number: u32) -> Result<Self> {
        self.with_marks(at, |marked, laid_out| {
            let is_laid_out = laid_out.is_some_and(|laid| {
                laid.layout
                    .tiles(self.weave, laid.first, laid.across)
                    .iter()
                    .any(|(laid, _)| *laid == number)
            });

            if is_laid_out && let Some(laid) = laid_out.take() {
                let tiles = laid.layout.tiles(self.weave, laid.first, laid.across);

                for (laid, sides) in tiles {
                    if let Some(laid) = Tile::plain(laid) {
                        marked.entry(laid).or_insert(Some(sides));
                    }
                }
            }

            marked.retain(|tile, _| tile.number() != number);
        })
    }

    fn with_marks(
        &self,
        at: usize,
        changes: impl FnOnce(&mut BTreeMap<Tile, Joins>, &mut Option<LaidOut>),
    ) -> Result<Self> {
        let mut all = self.all.clone();

        if let Some(kind) = all.get_mut(at) {
            let mut marked = kind.marked.clone();
            let mut laid_out = kind.laid_out;

            changes(&mut marked, &mut laid_out);
            *kind = TileKind::made(
                self.weave,
                kind.name.clone(),
                laid_out,
                kind.joins.clone(),
                marked,
            );
        }

        Self::of_all(self.weave, all)
    }

    fn around(&self, tiles: &Tiles, [column, row]: Cell, kind: usize) -> Sides {
        self.weave
            .around()
            .iter()
            .filter(|side| {
                beside(self.weave, [column, row], **side)
                    .and_then(|[column, row]| tiles.number_at(column, row))
                    .and_then(|number| self.kind_of(number))
                    .is_some_and(|other| self.joins(kind, other))
            })
            .fold(Sides::ALONE, |sides, side| sides.with(*side))
            .as_they_can_be(self.weave)
    }

    fn goes_by_the_rules(&self, tiles: &Tiles, cell: Cell) -> Option<(Cell, usize)> {
        let tile = tiles.at(cell[0], cell[1])?;
        let kind = self.kind_of(tile.number())?;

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
                    tiles.lay(*cell, *tile);
                }

                Painted::Kind(kind) => {
                    let Some(paints) = self.all.get(*kind) else {
                        continue;
                    };
                    let is_of_it = tiles
                        .number_at(column, row)
                        .is_some_and(|number| paints.holds(number));

                    if !is_of_it {
                        tiles.lay(*cell, paints.looks_like());
                    }

                    chosen.push((*cell, *kind));
                }
            }
        }

        let laid: Vec<(Cell, Option<Tile>)> = chosen
            .into_iter()
            .map(|(cell, kind)| {
                let already = tiles.at(cell[0], cell[1]);
                let around = self.around(tiles, cell, kind);

                (cell, self.all[kind].tile_among(around, already))
            })
            .collect();

        for (cell, tile) in laid {
            tiles.lay(cell, tile);
        }
    }

    fn follow(&self, tiles: &Tiles, painted: &[(Cell, Painted)]) -> Vec<(Cell, usize)> {
        let mut cells: Vec<Cell> = painted.iter().map(|(cell, _)| *cell).collect();

        cells.sort_unstable();

        let mut around: Vec<Cell> = cells
            .iter()
            .flat_map(|cell| {
                self.weave
                    .around()
                    .iter()
                    .filter_map(|side| beside(self.weave, *cell, *side))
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

fn beside(weave: Weave, cell: Cell, side: Sides) -> Option<Cell> {
    let [column, row] = weave.beside(cell.map(|at| at as i64), side);

    Some([usize::try_from(column).ok()?, usize::try_from(row).ok()?])
}
