use std::path::Path;

use laurus_asset::Figure;
use laurus_core::is_named_as_a_figure;
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    document::Hand,
    error::Error,
    moving::MODEL,
};

const FILE: &str = "file";
pub const CHANGES_A_FIGURE: &str = "change a figure";
pub const RENAMES_A_PART: &str = "rename a part of a figure";
pub const ADDS_A_JOINT: &str = "add a joint";
pub const REMOVES_A_JOINT: &str = "remove a joint";

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Part {
    Joint(String),
    Piece(String),
}

#[derive(Debug, Default)]
pub struct Figuring {
    pub open: Option<String>,
    pub chosen: Option<Part>,
    pub moves_alone: bool,
    begun: Option<(Hand, Figure)>,
}

impl Part {
    pub fn name(&self) -> &str {
        match self {
            Self::Joint(name) | Self::Piece(name) => name,
        }
    }

    fn is_of(&self, figure: &Figure) -> bool {
        match self {
            Self::Joint(name) => figure.joints.contains_key(name),
            Self::Piece(name) => figure.pieces.contains_key(name),
        }
    }
}

pub fn is_a_figure(file: &str) -> bool {
    is_named_as_a_figure(Path::new(file))
}

impl Figuring {
    fn began_with(&mut self, hand: Hand, now: &Figure) -> Figure {
        match &self.begun {
            Some((of, begun)) if *of == hand => begun.clone(),

            _ => {
                self.begun = Some((hand, now.clone()));

                now.clone()
            }
        }
    }
}

impl Bench {
    pub fn opens_a_figure(&mut self, file: &str) {
        let Some(stands) = self.stands_of(file) else {
            self.tried::<()>(Err(Error::NoSuchFigure {
                file: file.to_owned(),
            }));

            return;
        };
        let taken_in = self
            .document
            .as_mut()
            .map(|document| document.takes_in_a_figure(&stands));

        if let Some(taken_in) = taken_in
            && self.tried(taken_in).is_some()
        {
            self.key = None;
            self.closes_what_is_shown_of_a_file();
            self.figuring = Figuring {
                open: Some(stands.file),
                ..Figuring::default()
            };
        }
    }

    pub fn figure_open(&self) -> Option<(&str, &Figure)> {
        let file = self.figuring.open.as_deref()?;

        Some((file, self.document.as_ref()?.figure(file)?))
    }

    pub fn part_of_the_figure(&self) -> Option<&Part> {
        let (_, figure) = self.figure_open()?;

        self.figuring
            .chosen
            .as_ref()
            .filter(|part| part.is_of(figure))
    }

    pub fn changes_the_figure(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        with: impl FnOnce(&mut Figure),
    ) -> bool {
        let Some((file, now)) = self
            .figure_open()
            .map(|(file, figure)| (file.to_owned(), figure.clone()))
        else {
            return false;
        };

        let mut changed = match hand {
            Some(hand) => self.figuring.began_with(hand, &now),
            None => now.clone(),
        };

        with(&mut changed);

        if changed == now {
            return false;
        }

        if let Err(why) = changed.is_sound() {
            self.tried::<()>(Err(Error::WouldNotHoldTogether { why }));

            return false;
        }

        if let Some(document) = &mut self.document {
            document.has_a_figure_say(named, hand, &file, &changed);
        }

        true
    }

    pub fn renames_the_part(&mut self, anew: &str) {
        let Some(part) = self.part_of_the_figure().cloned() else {
            return;
        };

        let is_renamed = self.changes_the_figure(RENAMES_A_PART, None, |figure| {
            match &part {
                Part::Joint(name) => figure.renames_a_joint(name, anew),
                Part::Piece(name) => figure.renames_a_piece(name, anew),
            };
        });

        if is_renamed {
            self.figuring.chosen = Some(match part {
                Part::Joint(_) => Part::Joint(anew.to_owned()),
                Part::Piece(_) => Part::Piece(anew.to_owned()),
            });
        }
    }

    pub fn says_a_figure_is_not_shown(&mut self, file: String, source: laurus_runtime::Error) {
        self.tried::<()>(Err(Error::FigureNotShown {
            file,
            source: Box::new(source),
        }));
    }

    pub fn adds_a_joint(&mut self) {
        let under = match self.part_of_the_figure() {
            Some(Part::Joint(joint)) => Some(joint.clone()),
            _ => None,
        };
        let mut added = None;

        self.changes_the_figure(ADDS_A_JOINT, None, |figure| {
            added = figure.adds_a_joint_under(under.as_deref());
        });

        self.figuring.chosen = added.map(Part::Joint).or(self.figuring.chosen.take());
    }

    pub fn makes_a_figure_of(&mut self, picture: &str) {
        let place = self.shelves().and_then(|shelves| {
            let (drawn, figure) = shelves.figure_beside(picture)?;

            Ok((drawn, figure, shelves))
        });

        let (drawn, path, shelves) = match place {
            Ok(place) => place,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };
        let figure = Figure::of_a_picture(&drawn).map_err(|source| Error::NoFigureOf {
            picture: drawn,
            source,
        });

        if let Some(figure) = self.tried(figure) {
            let made = self.makes_a_file_of_its_own(Ok((path, shelves)), &figure);

            self.asks.extend(made.map(Ask::OpenFigure));
        }
    }

    pub fn figure_of_the_chosen(&self) -> Option<String> {
        let only = self.chosen.first().filter(|_| self.chosen.len() == 1)?;
        let file = self
            .document
            .as_ref()?
            .scene()
            .entities
            .get(only)?
            .parts
            .get(MODEL)?
            .get(FILE)?
            .as_str()?;

        is_a_figure(file).then(|| file.to_owned())
    }
}

#[cfg(test)]
mod tests;
