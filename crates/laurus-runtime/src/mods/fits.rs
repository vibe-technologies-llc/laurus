use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use laurus_scene::{Modifies, Release};

use super::found::Found;
use crate::export::words_of;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftOut {
    Unreadable,
    ForAnotherGame {
        game: String,
    },
    ForOtherReleases {
        lowest: Option<Release>,
        highest: Option<Release>,
    },
    TurnedOnAs {
        release: String,
    },
    Lacks {
        needs: String,
    },
    CannotBeWith {
        other: String,
    },
    KeptTheGameFromOpening,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameIs {
    pub key: String,
    pub release: Option<Release>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub found: Found,
    pub is_on: bool,
    pub left_out: Option<LeftOut>,
}

impl fmt::Display for LeftOut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable => formatter.write_str("it cannot be read"),
            Self::ForAnotherGame { game } => write!(formatter, "it is for {game}"),

            Self::ForOtherReleases { lowest, highest } => {
                formatter.write_str("it is for other releases of the game")?;

                if let Some(lowest) = lowest {
                    write!(formatter, ", from {lowest}")?;
                }

                if let Some(highest) = highest {
                    write!(formatter, ", up to {highest}")?;
                }

                Ok(())
            }

            Self::TurnedOnAs { release } => {
                write!(
                    formatter,
                    "it was turned on as release {release} and is another now"
                )
            }

            Self::Lacks { needs } => write!(formatter, "it needs {needs}, which is not played"),
            Self::CannotBeWith { other } => write!(formatter, "it cannot be with {other}"),

            Self::KeptTheGameFromOpening => {
                formatter.write_str("the game did not open with its mods the last time")
            }
        }
    }
}

pub(super) fn unfit(modifies: Option<&Modifies>, game: &GameIs) -> Option<LeftOut> {
    let Some(modifies) = modifies else {
        return Some(LeftOut::Unreadable);
    };

    if words_of(&modifies.game) != game.key {
        return Some(LeftOut::ForAnotherGame {
            game: modifies.game.clone(),
        });
    }

    let (lowest, highest) = (&modifies.from_release, &modifies.to_release);

    let suits = game
        .release
        .as_ref()
        .is_none_or(|release| release.lies_between(lowest.as_ref(), highest.as_ref()));

    (!suits).then(|| LeftOut::ForOtherReleases {
        lowest: lowest.clone(),
        highest: highest.clone(),
    })
}

fn names(listed: &[String], key: &str) -> bool {
    listed.iter().any(|name| words_of(name) == key)
}

impl Row {
    pub const fn is_played(&self) -> bool {
        self.is_on && self.left_out.is_none()
    }

    fn cannot_be_with(&self, other: &Self) -> bool {
        let says = |one: &Self, other: &Self| {
            one.found
                .modifies
                .as_ref()
                .is_some_and(|modifies| names(&modifies.cannot_be_with, &other.found.key))
        };

        says(self, other) || says(other, self)
    }

    fn lacks(&self, played: &BTreeSet<String>) -> Option<String> {
        self.found
            .modifies
            .as_ref()?
            .needs
            .iter()
            .find(|name| !played.contains(&words_of(name)))
            .cloned()
    }
}

fn first_that_lacks(rows: &[Row]) -> Option<(usize, LeftOut)> {
    let played: BTreeSet<String> = rows
        .iter()
        .filter(|row| row.is_played())
        .map(|row| row.found.key.clone())
        .collect();

    rows.iter()
        .enumerate()
        .filter(|(_, row)| row.is_played())
        .find_map(|(at, row)| {
            Some((
                at,
                LeftOut::Lacks {
                    needs: row.lacks(&played)?,
                },
            ))
        })
}

fn first_at_odds(rows: &[Row]) -> Option<(usize, LeftOut)> {
    let played: BTreeMap<usize, &Row> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.is_played())
        .collect();

    played.iter().find_map(|(at, row)| {
        let (_, other) = played
            .range(..at)
            .find(|(_, earlier)| earlier.cannot_be_with(row))?;

        Some((
            *at,
            LeftOut::CannotBeWith {
                other: other.found.named.name.clone(),
            },
        ))
    })
}

pub fn left_out_by_what_they_say(rows: &mut [Row], game: &GameIs, has_failed: bool) {
    for row in &mut *rows {
        let failed = (has_failed && row.is_on).then_some(LeftOut::KeptTheGameFromOpening);

        row.left_out = unfit(row.found.modifies.as_ref(), game)
            .or_else(|| row.left_out.take())
            .or(failed);
    }

    while let Some((at, left_out)) = first_that_lacks(rows).or_else(|| first_at_odds(rows)) {
        rows[at].left_out = Some(left_out);
    }
}
