use std::fmt;

use laurus_runtime::Stage;
use laurus_scene::{Id, Standing};

use crate::document::{Document, Hand, Stood};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    LooksBack,
    StandsAtAMark,
    PlaysAnotherScene,
}

impl fmt::Display for Wait {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LooksBack => write!(
                formatter,
                "Nothing can be changed at an earlier moment: go back to the run first"
            ),

            Self::StandsAtAMark => write!(formatter, "Not while the game stands at a mark"),

            Self::PlaysAnotherScene => {
                write!(formatter, "Not while the game plays another scene")
            }
        }
    }
}

pub fn waits(plays: bool, stage: &Stage) -> Option<Wait> {
    if !plays {
        None
    } else if stage.looks_back() {
        Some(Wait::LooksBack)
    } else if stage.stands_still().is_some() {
        Some(Wait::StandsAtAMark)
    } else {
        (!stage.plays_what_is_edited()).then_some(Wait::PlaysAnotherScene)
    }
}

pub fn as_it_stands(document: &Document, stage: &Stage, id: &Id) -> Standing {
    stage
        .standing_of(id)
        .unwrap_or_else(|| document.standing(id))
}

pub fn writes_what_stands_in_the_game(
    document: &mut Document,
    (named, hand): (&'static str, Hand),
    stood: &[Stood],
    to: &[Stood],
) {
    let moved: Vec<_> = to
        .iter()
        .filter_map(|to| {
            let from = stood.iter().find(|from| from.id == to.id)?;

            Some((document.takes_hold_of(from.clone())?, to.at))
        })
        .collect();

    document.stands_in_the_game(named, hand, moved);
}

#[cfg(test)]
mod tests;
