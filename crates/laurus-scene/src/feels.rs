#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use crate::{
    error::{Error, Result},
    kinds::{Kinds, may_name_a_kind},
    parts::Tilemap,
    runs::{Run, run_of},
};

pub const MOST_TILES_FELT: usize = 1 << 16;
const OPEN: &str = "open";
const WHOLE: &str = "whole";
const PLATFORM: &str = "platform";
const LADDER: &str = "ladder";
const SLOPE: &str = "slope";
const CEILING: &str = "ceiling";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Feel {
    Open,
    #[default]
    Whole,
    Platform,
    Ladder,
    Slope([f64; 2]),
    Ceiling([f64; 2]),
}

#[derive(Clone, Debug, PartialEq)]
enum Named {
    Run(Run),
    Kind(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamesNoKind {
    pub line: usize,
    pub word: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feels {
    lines: Vec<(Feel, Vec<Named>)>,
    passed_over: Vec<NamesNoKind>,
    by_kind: BTreeMap<u32, Feel>,
    of_tiles: BTreeMap<u32, Feel>,
}

fn share(line: usize, word: Option<&&str>) -> Result<f64> {
    word.and_then(|word| word.parse::<f64>().ok())
        .filter(|share| (0.0..=1.0).contains(share))
        .ok_or(Error::NotASlope { line })
}

fn shares<'a>(line: usize, words: &'a [&'a str]) -> Result<([f64; 2], &'a [&'a str])> {
    let shares = [share(line, words.first())?, share(line, words.get(1))?];

    Ok((shares, &words[2..]))
}

impl Feel {
    fn read<'a>(line: usize, words: &'a [&'a str]) -> Result<(Self, &'a [&'a str])> {
        let Some((name, rest)) = words.split_first() else {
            return Err(Error::NotAFeel {
                line,
                word: String::new(),
            });
        };

        match *name {
            OPEN => Ok((Self::Open, rest)),
            WHOLE => Ok((Self::Whole, rest)),
            PLATFORM => Ok((Self::Platform, rest)),
            LADDER => Ok((Self::Ladder, rest)),
            SLOPE => shares(line, rest).map(|(shares, rest)| (Self::Slope(shares), rest)),
            CEILING => shares(line, rest).map(|(shares, rest)| (Self::Ceiling(shares), rest)),

            word => Err(Error::NotAFeel {
                line,
                word: word.to_owned(),
            }),
        }
    }

    #[must_use]
    pub const fn is_for_every_grid(self) -> bool {
        matches!(self, Self::Open | Self::Whole)
    }

    #[must_use]
    pub fn as_it_is_felt(self) -> Self {
        match self {
            Self::Slope([0.0, 0.0]) | Self::Ceiling([0.0, 0.0]) => Self::Open,
            Self::Slope([1.0, 1.0]) | Self::Ceiling([1.0, 1.0]) => Self::Whole,
            felt => felt,
        }
    }
}

impl fmt::Display for Feel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open => formatter.write_str(OPEN),
            Self::Whole => formatter.write_str(WHOLE),
            Self::Platform => formatter.write_str(PLATFORM),
            Self::Ladder => formatter.write_str(LADDER),
            Self::Slope([left, right]) => write!(formatter, "{SLOPE} {left} {right}"),
            Self::Ceiling([left, right]) => write!(formatter, "{CEILING} {left} {right}"),
        }
    }
}

impl fmt::Display for NamesNoKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { line, word } = self;

        write!(
            formatter,
            "{word} in line {line} of how a tilemap feels is none of its kinds and is passed over"
        )
    }
}

impl fmt::Display for Named {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Run(run) => run.fmt(formatter),
            Self::Kind(name) => formatter.write_str(name),
        }
    }
}

impl Named {
    const fn run(&self) -> Option<Run> {
        match self {
            Self::Run(run) => Some(*run),
            Self::Kind(_) => None,
        }
    }

    fn is_kind(&self, kind: &str) -> bool {
        matches!(self, Self::Kind(name) if name == kind)
    }
}

fn without(named: &[Named], tile: u32) -> Vec<Named> {
    named
        .iter()
        .flat_map(|names| match names {
            Named::Run(run) => run.without(tile).map(Named::Run).collect(),
            Named::Kind(_) => vec![names.clone()],
        })
        .collect()
}

fn adds(named: &mut Vec<Named>, tile: u32) {
    let touches = |names: &Named| {
        names.run().is_some_and(|run| {
            run.rises()
                && (run.to.checked_add(1) == Some(tile) || tile.checked_add(1) == Some(run.from))
        })
    };
    let lies_past_it = |names: &Named| names.run().is_some_and(|run| run.from.min(run.to) > tile);

    let at = named
        .iter()
        .position(touches)
        .or_else(|| named.iter().position(lies_past_it))
        .unwrap_or(named.len());
    let joined = named
        .iter()
        .filter(|names| touches(names))
        .filter_map(Named::run)
        .fold(Run::one(tile), |joined, run| Run {
            from: joined.from.min(run.from),
            to: joined.to.max(run.to),
        });

    named.retain(|names| !touches(names));
    named.insert(at, Named::Run(joined));
}

impl Feels {
    pub fn read(text: &str, kinds: &Kinds) -> Result<Self> {
        let mut lines = Vec::new();
        let mut passed_over = Vec::new();
        let mut by_number = BTreeMap::new();
        let mut by_kind = BTreeMap::new();

        for (line, said) in (1..).zip(text.lines()) {
            let words: Vec<&str> = said.split_whitespace().collect();

            if words.is_empty() {
                continue;
            }

            let word = words[0];
            let (feel, words) = Feel::read(line, &words)?;

            if !kinds.weave().is_square() && !feel.is_for_every_grid() {
                return Err(Error::FeltBySquaresAlone {
                    line,
                    word: word.to_owned(),
                    grid: kinds.weave().name(),
                });
            }

            let mut named = Vec::with_capacity(words.len());

            for word in words {
                let (names, felt) = match run_of(word) {
                    Some(run) => (Named::Run(run), &mut by_number),
                    None => (Named::Kind((*word).to_owned()), &mut by_kind),
                };
                let tiles: Vec<u32> = match &names {
                    Named::Run(run) if run.count() > MOST_TILES_FELT => {
                        return Err(Error::TooManyTilesFelt {
                            most: MOST_TILES_FELT,
                        });
                    }

                    Named::Run(run) => run.each().collect(),

                    Named::Kind(name) if !may_name_a_kind(name) => {
                        return Err(Error::NoTileOrKind {
                            line,
                            word: name.clone(),
                        });
                    }

                    Named::Kind(name) => match kinds.named(name).and_then(|kind| kinds.at(kind)) {
                        Some(kind) => kind.numbers().into_iter().collect(),

                        None => {
                            passed_over.push(NamesNoKind {
                                line,
                                word: name.clone(),
                            });

                            Vec::new()
                        }
                    },
                };

                for tile in tiles {
                    if felt.insert(tile, feel).is_some() {
                        return Err(Error::TileFeltTwice { tile });
                    }
                }

                if felt.len().max(passed_over.len()) > MOST_TILES_FELT {
                    return Err(Error::TooManyTilesFelt {
                        most: MOST_TILES_FELT,
                    });
                }

                named.push(names);
            }

            lines.push((feel, named));
        }

        let mut of_tiles = by_kind.clone();

        of_tiles.extend(by_number);

        Ok(Self {
            lines,
            passed_over,
            by_kind,
            of_tiles,
        })
    }

    pub fn of(tilemap: &Tilemap) -> Result<Self> {
        if tilemap.feels.trim().is_empty() {
            return Ok(Self::default());
        }

        Self::read(&tilemap.feels, &Kinds::of(tilemap)?)
    }

    pub fn written(&self) -> String {
        self.lines
            .iter()
            .map(|(feel, named)| {
                let names: String = named.iter().map(|name| format!(" {name}")).collect();

                format!("{feel}{names}\n")
            })
            .collect()
    }

    pub fn felt_as(&self, kinds: &Kinds, tile: u32, feel: Feel) -> Result<Self> {
        if self.of_tile(tile) == feel {
            return Ok(self.clone());
        }

        let by_its_kind = self.by_kind.get(&tile).copied().unwrap_or_default();
        let mut lines = self.with_lines(|_, named| without(named, tile));

        if feel != by_its_kind {
            match lines.iter_mut().find(|(said, _)| *said == feel) {
                Some((_, named)) => adds(named, tile),
                None => lines.push((feel, vec![Named::Run(Run::one(tile))])),
            }
        }

        Self::said_in(lines, kinds)
    }

    fn said_in(lines: Vec<(Feel, Vec<Named>)>, kinds: &Kinds) -> Result<Self> {
        let said = Self {
            lines,
            ..Self::default()
        };

        Self::read(&said.written(), kinds)
    }

    pub fn with_a_kind_renamed(&self, [from, to]: [&str; 2], after: &Kinds) -> Result<Self> {
        if !self.names(from) {
            return Self::read(&self.written(), after);
        }

        let lines = self.with_lines(|_, named| {
            named
                .iter()
                .filter(|names| !names.is_kind(to))
                .map(|names| {
                    if names.is_kind(from) {
                        Named::Kind(to.to_owned())
                    } else {
                        names.clone()
                    }
                })
                .collect()
        });

        Self::said_in(lines, after)
    }

    pub fn without_a_kind(&self, kinds: &Kinds, at: usize) -> Result<Self> {
        let Some(gone) = kinds.at(at) else {
            return Ok(self.clone());
        };

        let by_number: BTreeSet<u32> = self
            .lines
            .iter()
            .flat_map(|(_, named)| named)
            .filter_map(Named::run)
            .flat_map(Run::each)
            .collect();
        let tiles = || gone.numbers().into_iter();

        let lines = self.with_lines(|feel, named| {
            let mut left: Vec<Named> = named
                .iter()
                .filter(|names| !names.is_kind(gone.name()))
                .cloned()
                .collect();

            if feel == Feel::Whole {
                return tiles().fold(left, |left, tile| without(&left, tile));
            }

            if left.len() < named.len() {
                for tile in tiles().filter(|tile| !by_number.contains(tile)) {
                    adds(&mut left, tile);
                }
            }

            left
        });

        Self::said_in(lines, &kinds.without(at))
    }

    fn names(&self, kind: &str) -> bool {
        self.lines
            .iter()
            .flat_map(|(_, named)| named)
            .any(|names| names.is_kind(kind))
    }

    fn with_lines(&self, left: impl Fn(Feel, &[Named]) -> Vec<Named>) -> Vec<(Feel, Vec<Named>)> {
        self.lines
            .iter()
            .map(|(feel, named)| (*feel, named, left(*feel, named)))
            .filter(|(_, named, left)| named.is_empty() || !left.is_empty())
            .map(|(feel, _, left)| (feel, left))
            .collect()
    }

    pub fn passed_over(&self) -> &[NamesNoKind] {
        &self.passed_over
    }

    pub fn of_tile(&self, tile: u32) -> Feel {
        self.of_tiles.get(&tile).copied().unwrap_or_default()
    }
}
