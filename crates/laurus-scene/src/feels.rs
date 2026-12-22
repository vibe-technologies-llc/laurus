#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, fmt};

use crate::{
    error::{Error, Result},
    kinds::Kinds,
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feels {
    lines: Vec<(Feel, Vec<Named>)>,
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

impl fmt::Display for Named {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Run(run) => run.fmt(formatter),
            Self::Kind(name) => formatter.write_str(name),
        }
    }
}

impl Feels {
    pub fn read(text: &str, kinds: &Kinds) -> Result<Self> {
        let mut lines = Vec::new();
        let mut by_number = BTreeMap::new();
        let mut by_kind = BTreeMap::new();

        for (line, said) in (1..).zip(text.lines()) {
            let words: Vec<&str> = said.split_whitespace().collect();

            if words.is_empty() {
                continue;
            }

            let (feel, words) = Feel::read(line, &words)?;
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

                    Named::Kind(name) => kinds
                        .named(name)
                        .and_then(|kind| kinds.at(kind))
                        .ok_or_else(|| Error::NoTileOrKind {
                            line,
                            word: name.clone(),
                        })?
                        .tiles()
                        .map(|(tile, _)| tile)
                        .collect(),
                };

                for tile in tiles {
                    if felt.insert(tile, feel).is_some() {
                        return Err(Error::TileFeltTwice { tile });
                    }
                }

                if felt.len() > MOST_TILES_FELT {
                    return Err(Error::TooManyTilesFelt {
                        most: MOST_TILES_FELT,
                    });
                }

                named.push(names);
            }

            lines.push((feel, named));
        }

        let mut of_tiles = by_kind;

        of_tiles.extend(by_number);

        Ok(Self { lines, of_tiles })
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

    pub fn of_tile(&self, tile: u32) -> Feel {
        self.of_tiles.get(&tile).copied().unwrap_or_default()
    }
}
