mod entering;
mod parting;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::PathBuf,
    sync::Arc,
};

use laurus_scene::{Amiss, Differing, Id, Piece, Said, Scene};

use super::{Document, Editing, StillSaid};
use crate::error::{Error, Result};

const TAKES_BACK: &str = "take back what differs";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unplaced {
    FromNoPrefab { id: Id },
    NothingDiffers { placed: Id },
    GivenByAPrefab { id: Id, placed: Id },
    IsARegion { id: Id },
    NamesOutside { asking: Id, named: Id },
    HangsOutside { id: Id, from: Id },
    StandsByOneOutside { id: Id, by: Id },
    ChangesWhatIsNotThere { id: Id },
    HasOneCalledSo { id: Id },
    TooLong { id: Id },
    TooMany { most: usize },
    MistakenBy { asking: Id },
    MistakenByTheScene,
    OfAPack { path: PathBuf },
    OutsideTheProject { path: PathBuf },
    WouldLookOtherwise { id: Id },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub pieces: usize,
    pub still_said: BTreeSet<StillSaid>,
    pub amiss: Vec<Amiss>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entered {
    pub path: PathBuf,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WhatDiffers {
    pub placed: Id,
    pub file: String,
    pub differing: Arc<Differing>,
    pub added: BTreeSet<Id>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Touched {
    pub(super) all: u64,
    within: BTreeMap<String, u64>,
}

pub(super) struct LaidOut {
    pub(super) scene: Scene,
    pub(super) amiss: Vec<Amiss>,
}

impl fmt::Display for Unplaced {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FromNoPrefab { id } => write!(formatter, "{id} is from no prefab"),

            Self::NothingDiffers { placed } => {
                write!(
                    formatter,
                    "nothing chosen in {placed} differs from its prefab"
                )
            }

            Self::GivenByAPrefab { id, placed } => write!(
                formatter,
                "{id} is given by the prefab {placed} places, which has to be parted from first"
            ),

            Self::IsARegion { id } => write!(
                formatter,
                "{id} is a region, which has to be from a file; take its region off first"
            ),

            Self::NamesOutside { asking, named } => write!(
                formatter,
                "{asking} names {named}, which is not inside the prefab"
            ),

            Self::HangsOutside { id, from } => write!(
                formatter,
                "{id} hangs from {from}, which is not inside the prefab"
            ),

            Self::StandsByOneOutside { id, by } => write!(
                formatter,
                "{id} stands in order by {by}, which is not inside the prefab"
            ),

            Self::ChangesWhatIsNotThere { id } => {
                write!(formatter, "the prefab no longer has {id}")
            }

            Self::HasOneCalledSo { id } => {
                write!(formatter, "the prefab has one called {id} already")
            }

            Self::TooLong { id } => write!(formatter, "the ID of {id} would be too long"),

            Self::TooMany { most } => {
                write!(formatter, "more than {most} entities would get another ID")
            }

            Self::MistakenBy { asking } => {
                write!(formatter, "what {asking} names could not be said any more")
            }

            Self::MistakenByTheScene => {
                formatter.write_str("what the scene names could not be said any more")
            }

            Self::OfAPack { path } => write!(
                formatter,
                "{} is of a pack, which is never written",
                path.display()
            ),

            Self::OutsideTheProject { path } => {
                write!(formatter, "{} is not in the project", path.display())
            }

            Self::WouldLookOtherwise { id } => {
                write!(formatter, "{id} would not be as it is now")
            }
        }
    }
}

fn outermost(id: &Id) -> &str {
    id.as_str().split('/').next().unwrap_or(id.as_str())
}

impl Touched {
    pub(super) fn are<'a>(&mut self, ids: impl IntoIterator<Item = &'a Id>, revision: u64) {
        for id in ids {
            match self.within.get_mut(outermost(id)) {
                Some(at) => *at = revision,
                None => _ = self.within.insert(outermost(id).to_owned(), revision),
            }
        }
    }

    fn at(&self, placed: &Id) -> u64 {
        self.within
            .get(outermost(placed))
            .copied()
            .unwrap_or_default()
            .max(self.all)
    }
}

impl WhatDiffers {
    pub fn is_nothing(&self) -> bool {
        self.differing.is_empty() && self.added.is_empty()
    }

    pub fn pieces_of(&self, id: &Id) -> Vec<Piece> {
        if *id == self.placed {
            return (!self.is_nothing())
                .then_some(Piece::Everything)
                .into_iter()
                .collect();
        }

        self.differing
            .keys()
            .filter(|differs| *differs == id || differs.is_in(id))
            .chain(self.added.get(id))
            .cloned()
            .map(Piece::Entity)
            .collect()
    }
}

fn runtime(source: laurus_runtime::Error) -> Error {
    Error::Runtime {
        source: Box::new(source),
    }
}

fn refused<T>(unplaced: Unplaced) -> Result<std::result::Result<T, Unplaced>> {
    Ok(Err(unplaced))
}

pub(super) fn news(before: &[Amiss], after: Vec<Amiss>) -> Vec<Amiss> {
    after
        .into_iter()
        .filter(|amiss| !before.contains(amiss))
        .collect()
}

impl Editing<'_> {
    pub(super) fn becomes_as(&mut self, before: &Scene, after: Scene) {
        let gone: Vec<Id> = before
            .entities
            .keys()
            .filter(|id| !after.entities.contains_key(*id))
            .cloned()
            .collect();
        let gone_strays: Vec<Id> = before
            .strays
            .keys()
            .filter(|id| !after.strays.contains_key(*id))
            .cloned()
            .collect();

        for id in gone {
            self.take(&id);
        }

        for id in gone_strays {
            self.stray_becomes(&id, None);
        }

        for (id, written) in after.entities {
            if before.entities.get(&id) != Some(&written) {
                self.put(&id, written);
            }
        }

        for (id, stray) in after.strays {
            if before.strays.get(&id) != Some(&stray) {
                self.stray_becomes(&id, Some(stray));
            }
        }

        if before.whole != after.whole {
            *self.whole() = after.whole;
        }
    }
}

impl Document {
    pub fn placed_about(&self, id: &Id) -> Option<Id> {
        let mut at = Some(id);
        let mut left = self.scene.entities.len();

        while let Some(id) = at
            && left > 0
        {
            if let Some(placed) = self.scene.outermost_placed(id) {
                return Some(placed);
            }

            left -= 1;
            at = self.parent(id);
        }

        None
    }

    pub fn source_of(&self, id: &Id) -> Option<&str> {
        let placed = self.around_whose_source_it_is(id)?;

        self.scene.entities.get(&placed)?.from.as_deref()
    }

    pub fn touched_at(&self, placed: &Id) -> u64 {
        self.touched.at(placed)
    }

    pub fn differing(&self, placed: &Id, only: Option<&Id>) -> Result<Differing> {
        self.prefabs
            .differing(&self.scene, placed, only, &self.registry)
            .map_err(runtime)
    }

    pub fn is_placed(&self, id: &Id) -> bool {
        self.scene.is_placed(id)
    }

    pub fn around_whose_source_it_is(&self, id: &Id) -> Option<Id> {
        [id.clone()]
            .into_iter()
            .chain(id.around())
            .find(|id| self.is_placed(id))
    }

    pub fn that_differ(&self, placed: &Id, differing: Arc<Differing>) -> Option<WhatDiffers> {
        let written = self
            .scene
            .entities
            .get(placed)
            .filter(|_| !placed.is_inside())?;

        Some(WhatDiffers {
            placed: placed.clone(),
            file: written.from.clone()?,
            differing,
            added: self.scene.added_to(placed),
        })
    }

    pub fn what_differs(&self, placed: &Id) -> Result<Option<WhatDiffers>> {
        let differing = Arc::new(self.differing(placed, None)?);

        Ok(self.that_differ(placed, differing))
    }

    pub(super) fn laid_out(&mut self, folded: &Scene) -> Result<LaidOut> {
        let laid_out = self
            .prefabs
            .laid_out_from(folded, &self.registry)
            .map_err(runtime)?;

        Ok(LaidOut {
            scene: laid_out.scene,
            amiss: laid_out.amiss,
        })
    }

    fn with_what_goes_along(&self, differs: &WhatDiffers, pieces: &[Piece]) -> Vec<Piece> {
        let stands_inside = |outer: &Id| {
            differs
                .differing
                .keys()
                .filter(|id| id.is_in(outer) && self.scene.entities.contains_key(*id))
                .cloned()
                .map(Piece::Entity)
                .collect::<Vec<_>>()
        };
        let is_from_elsewhere = |id: &Id| {
            differs
                .differing
                .get(id)
                .is_some_and(|differs| differs.says().contains(&Said::From))
        };
        let added = |id: &Id| {
            self.scene
                .with_all_below(id)
                .into_iter()
                .map(Piece::Entity)
                .collect::<Vec<_>>()
        };

        pieces
            .iter()
            .flat_map(|piece| match piece {
                Piece::Everything => {
                    let added = differs.added.iter().flat_map(added);

                    [Piece::Everything].into_iter().chain(added).collect()
                }

                Piece::Entity(id) if differs.added.contains(id) => added(id),
                Piece::Entity(id) if !id.is_in(&differs.placed) => Vec::new(),

                Piece::Entity(id) | Piece::Of(id, Said::From) if is_from_elsewhere(id) => {
                    let mut all = stands_inside(id);

                    all.push(piece.clone());
                    all
                }

                Piece::Entity(_) | Piece::Of(..) => vec![piece.clone()],
            })
            .collect()
    }

    pub fn takes_back_what_differs(
        &mut self,
        placed: &Id,
        pieces: &[Piece],
    ) -> Result<std::result::Result<Outcome, Unplaced>> {
        let Some(differs) = self.what_differs(placed)? else {
            return refused(Unplaced::FromNoPrefab { id: placed.clone() });
        };
        let pieces = self.with_what_goes_along(&differs, pieces);

        let folded = self
            .prefabs
            .folded(&self.scene, &self.registry)
            .map_err(runtime)?;
        let mut rest = folded.clone();

        let taken = rest.moves_out(placed, &pieces);

        if taken.is_empty() {
            return refused(Unplaced::NothingDiffers {
                placed: placed.clone(),
            });
        }

        let before = self.laid_out(&folded)?;
        let after = self.laid_out(&rest)?;

        self.edit(TAKES_BACK, None, |editing| {
            editing.becomes_as(&before.scene, after.scene);
        });

        Ok(Ok(Outcome {
            pieces: taken.len(),
            still_said: BTreeSet::new(),
            amiss: news(&before.amiss, after.amiss),
        }))
    }
}
