use std::fs;

use laurus_scene::Id;
use tracing::Level;

use crate::{
    bench::Bench,
    document::{Document, Made, Taken},
    dragging::Refused,
    error::Error,
    filing::{self, Shelves},
    rooms::{Cuts, stretching::Stretching, wall_of},
};

#[derive(Debug, thiserror::Error)]
pub enum Unmodeled {
    #[error("{0}")]
    Filing(Refused),
    #[error(transparent)]
    Saving(#[from] Error),
    #[error("{into} stays as it is, since the scene would read another file by that name")]
    ReadByAnother { into: Id },
}

impl From<Refused> for Unmodeled {
    fn from(refused: Refused) -> Self {
        Self::Filing(refused)
    }
}

pub fn model_of_blocks(
    document: &mut Document,
    shelves: &Shelves,
    taken: &Taken,
) -> Result<String, Unmodeled> {
    let into = &taken.into;
    let like = into.as_str().rsplit('/').next().unwrap_or(into.as_str());
    let path = shelves.model_in(like)?;
    let bytes = document.as_a_model(taken);

    filing::makes_a_model(&path, &bytes)?;

    let Some(file) = shelves
        .named_by_the_scene(&path)
        .filter(|file| shelves.path_of(file).as_ref() == Some(&path))
    else {
        fs::remove_file(&path).ok();

        return Err(Unmodeled::ReadByAnother { into: into.clone() });
    };

    let name = shelves.name_in_the_project(&path);

    document.is_a_model_instead(taken, &file);
    document.has_made(Made::of(name, path, bytes));

    Ok(file)
}

impl Bench {
    pub fn blocks_that_may_be_a_model(&self) -> Option<Taken> {
        self.document
            .as_ref()
            .filter(|_| !self.plays && !self.chosen.is_empty())?
            .blocks_among(&self.chosen, self.foremost.as_ref())
    }

    pub fn has_a_wall_chosen(&self) -> bool {
        !self.plays
            && self
                .document
                .as_ref()
                .zip(self.foremost.as_ref())
                .is_some_and(|(document, id)| wall_of(document, id).is_some())
    }

    pub fn cuts_a_doorway(&mut self) {
        self.another_gesture();

        let hand = self.hand();
        let metres = self.steps.metres;
        let Some((document, id)) = self.document.as_mut().zip(self.foremost.as_ref()) else {
            return;
        };

        let Some(wall) = wall_of(document, id) else {
            return;
        };

        if let Some(stays) = self.kept_back.why_it_stays(document, &wall.id) {
            self.messages.say(Level::WARN, stays.to_string());

            return;
        }

        let cut = Stretching::cut(
            document,
            (hand, metres),
            (Cuts::Doorway, &wall),
            (wall.middle(), None),
        );

        document.lets_go();

        if let Some(cut) = cut {
            self.choose(cut.id(), false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn makes_a_model_of_its_blocks(&mut self) {
        let Some(taken) = self.blocks_that_may_be_a_model() else {
            return;
        };
        let into = &taken.into;
        let shelves = match self.shelves() {
            Ok(shelves) => shelves,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };
        let Some(document) = self.document.as_mut() else {
            return;
        };

        let made = model_of_blocks(document, &shelves, &taken);

        self.files.look_again();
        self.versions.looks_again();

        let file = match made {
            Ok(file) => file,

            Err(Unmodeled::Saving(error)) => {
                self.tried::<()>(Err(error));

                return;
            }

            Err(unmodeled) => {
                self.messages.say(Level::WARN, unmodeled.to_string());

                return;
            }
        };

        let made_of = match taken.blocks() {
            1 => "its block".to_owned(),
            blocks => format!("{blocks} blocks"),
        };

        self.messages.say(
            Level::INFO,
            format!("{into} is the model {file}, in place of {made_of}"),
        );
        self.choose(into, false);
    }
}
