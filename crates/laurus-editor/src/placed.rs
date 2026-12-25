use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{self, PathBuf},
    sync::Arc,
};

use laurus_asset::files;
use laurus_runtime::Stage;
use laurus_scene::{Differing, Id, Piece};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    document::{Document, Outcome, Unplaced, WhatDiffers},
    over_a_game::is_only_read,
};

const NO_FILE: &str = "The file it is from cannot be found";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stood {
    pub scene: PathBuf,
    pub chosen: Option<Id>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoesInto {
    pub file: PathBuf,
    pub chooses: Option<Id>,
    pub from: Stood,
}

struct Known {
    touched_at: u64,
    differing: Arc<Differing>,
}

struct Whole {
    placed: Id,
    revision: u64,
    differs: Option<Arc<WhatDiffers>>,
}

#[derive(Default)]
struct Looked {
    document: u64,
    known: BTreeMap<Id, Known>,
    whole: Option<Whole>,
}

#[derive(Default)]
pub struct Differed(RefCell<Looked>);

impl Looked {
    fn is_of(&mut self, document: &Document) {
        if self.document != document.serial() {
            *self = Self {
                document: document.serial(),
                ..Self::default()
            };
        }
    }
}

impl Differed {
    pub fn within(&self, document: &Document, placed: &Id) -> Arc<Differing> {
        let mut looked = self.0.borrow_mut();
        let touched_at = document.touched_at(placed);

        looked.is_of(document);

        if let Some(known) = looked.known.get(placed)
            && known.touched_at == touched_at
        {
            return known.differing.clone();
        }

        let differing = Arc::new(document.differing(placed, None).unwrap_or_default());
        let known = Known {
            touched_at,
            differing: differing.clone(),
        };

        looked.known.insert(placed.clone(), known);
        differing
    }

    pub fn from(&self, document: &Document, placed: &Id) -> Option<Arc<WhatDiffers>> {
        let differing = self.within(document, placed);
        let mut looked = self.0.borrow_mut();
        let revision = document.revision();

        if let Some(whole) = &looked.whole
            && whole.placed == *placed
            && whole.revision == revision
        {
            return whole.differs.clone();
        }

        let differs = document.that_differ(placed, differing).map(Arc::new);

        looked.whole = Some(Whole {
            placed: placed.clone(),
            revision,
            differs: differs.clone(),
        });

        differs
    }
}

fn counted(pieces: usize) -> String {
    match pieces {
        1 => "one difference".to_owned(),
        _ => format!("{pieces} differences"),
    }
}

impl Bench {
    pub fn placed_about_the_chosen(&self) -> Option<Id> {
        let document = self.document.as_ref()?;
        let mut all = self.chosen.iter().map(|id| document.placed_about(id));

        let first = all.next()??;

        all.all(|placed| placed.as_ref() == Some(&first))
            .then_some(first)
    }

    pub fn what_differs_about_the_chosen(&self) -> Option<Arc<WhatDiffers>> {
        let placed = self.placed_about_the_chosen()?;

        self.differed.from(self.document.as_ref()?, &placed)
    }

    pub fn differences_chosen(&self) -> Option<(Id, Vec<Piece>)> {
        let differs = self.what_differs_about_the_chosen()?;
        let pieces: Vec<Piece> = self
            .chosen
            .iter()
            .flat_map(|id| differs.pieces_of(id))
            .collect();

        (!pieces.is_empty()).then(|| (differs.placed.clone(), pieces))
    }

    pub fn prefab_chosen(&self) -> Option<(&str, &Id)> {
        let id = self.chosen.first().filter(|_| self.chosen.len() == 1)?;

        Some((self.document.as_ref()?.source_of(id)?, id))
    }

    pub fn one_to_part(&self) -> Option<&Id> {
        let id = self.chosen.first().filter(|_| self.chosen.len() == 1)?;

        self.document.as_ref()?.is_placed(id).then_some(id)
    }

    fn says_what_came_of_it(&self, said: String, outcome: &Outcome) {
        self.messages.say(Level::INFO, said);

        for still in &outcome.still_said {
            self.messages.say(Level::WARN, still.to_string());
        }

        for amiss in &outcome.amiss {
            self.messages.say(Level::WARN, amiss.to_string());
        }
    }

    fn says_it_stays(&self, unplaced: &Unplaced) {
        self.messages.say(
            Level::WARN,
            format!("Everything stays as it is, since {unplaced}"),
        );
    }

    pub fn takes_back_differences(&mut self, placed: &Id, pieces: &[Piece]) {
        let Some(document) = &mut self.document else {
            return;
        };
        let taken = document.takes_back_what_differs(placed, pieces);

        match self.tried(taken) {
            Some(Ok(outcome)) => {
                let said = format!(
                    "Took {} back, so {placed} is there as its prefab says",
                    counted(outcome.pieces)
                );

                self.says_what_came_of_it(said, &outcome);
                self.lets_go_of_what_is_gone();
            }

            Some(Err(unplaced)) => self.says_it_stays(&unplaced),
            None => {}
        }
    }

    pub fn writes_differences_in(&mut self, placed: &Id, pieces: &[Piece], stage: Option<&Stage>) {
        let texts = self.texts_of_the_scripts(stage);
        let Some(document) = &self.document else {
            return;
        };
        let around = match &self.project {
            Some(project) => path::absolute(&project.folder).ok(),
            None => path::absolute(document.path())
                .ok()
                .and_then(|path| path.parent().map(PathBuf::from)),
        };
        let (Some(around), Some(document)) = (around, &mut self.document) else {
            return;
        };

        let entered = document.writes_into_its_prefab(placed, pieces, &texts, &around);

        match self.tried(entered) {
            Some(Ok(entered)) => {
                let file = entered
                    .path
                    .strip_prefix(&around)
                    .unwrap_or(&entered.path)
                    .display();
                let said = format!(
                    "Wrote {} into {file}, which is saved together with the scene",
                    counted(entered.outcome.pieces)
                );

                self.says_what_came_of_it(said, &entered.outcome);
                self.lets_go_of_what_is_gone();
            }

            Some(Err(unplaced)) => self.says_it_stays(&unplaced),
            None => {}
        }
    }

    pub fn parts_from_its_prefab(&mut self, placed: &Id, stage: Option<&Stage>) {
        let texts = self.texts_of_the_scripts(stage);
        let Some(document) = &mut self.document else {
            return;
        };

        match document.parts_from_its_prefab(placed, &texts) {
            Ok(outcome) => {
                let said = format!("{placed} is from no prefab any more, and all of it stays here");

                self.says_what_came_of_it(said, &outcome);
                self.lets_go_of_what_is_gone();
            }

            Err(unplaced) => self.says_it_stays(&unplaced),
        }
    }

    pub fn asks_to_go_into_its_prefab(&mut self) {
        let Some((from, id)) = self.prefab_chosen() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };

        let chooses = document
            .around_whose_source_it_is(id)
            .and_then(|placed| id.as_said_in(&placed));
        let into = document
            .prefabs()
            .path_of(from)
            .ok()
            .filter(|path| files::is_file(path));

        let Some(file) = into else {
            self.messages.say(Level::WARN, format!("{NO_FILE}: {from}"));

            return;
        };

        if is_only_read(&file) {
            self.says_it_stays(&Unplaced::OfAPack { path: file });

            return;
        }

        let from = Stood {
            scene: document.path().to_owned(),
            chosen: Some(id.clone()),
        };

        self.asks.push(Ask::GoInto(Box::new(GoesInto {
            file,
            chooses,
            from,
        })));
    }
}
