use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use laurus_asset::Figure;
use laurus_core::is_named_as_a_figure;
use laurus_runtime::{NamedPart, SceneAtHand, who_names_a_part};
use laurus_scene::{MadeClip, file_of_a_made_clip, folder_of_the_clips_of, name_of_a_made_clip};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    document::Hand,
    dragging::Refused,
    error::{Error, Result},
    filing::Respelled,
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

fn keyed_anew<V>(
    keyed: &mut BTreeMap<String, V>,
    was: &str,
    anew: &str,
) -> std::result::Result<(), ()> {
    if keyed.contains_key(was) && keyed.contains_key(anew) {
        return Err(());
    }

    if let Some(keys) = keyed.remove(was) {
        keyed.insert(anew.to_owned(), keys);
    }

    Ok(())
}

fn renamed_in(
    clip: &MadeClip,
    part: &Part,
    anew: &str,
) -> std::result::Result<Option<MadeClip>, ()> {
    let mut renamed = clip.clone();

    match part {
        Part::Joint(was) => {
            keyed_anew(&mut renamed.joints, was, anew)?;

            if renamed.travels == *was {
                anew.clone_into(&mut renamed.travels);
            }

            renamed.pairs = renamed
                .pairs
                .into_iter()
                .map(|(one, other)| {
                    let of = |name: String| if name == *was { anew.to_owned() } else { name };

                    (of(one), of(other))
                })
                .collect();
        }

        Part::Piece(was) => keyed_anew(&mut renamed.pieces, was, anew)?,
    }

    Ok((renamed != *clip).then_some(renamed))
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

        let renamed = self.renaming_the_part(&part, anew);

        if self.tried(renamed) == Some(true) {
            self.says_which_scripts_still_say(part.name());
            self.figuring.chosen = Some(match part {
                Part::Joint(_) => Part::Joint(anew.to_owned()),
                Part::Piece(_) => Part::Piece(anew.to_owned()),
            });
        }
    }

    fn renaming_the_part(&mut self, part: &Part, anew: &str) -> Result<bool> {
        let Some((file, mut figure)) = self
            .figure_open()
            .map(|(file, figure)| (file.to_owned(), figure.clone()))
        else {
            return Ok(false);
        };

        let is_renamed = match part {
            Part::Joint(name) => figure.renames_a_joint(name, anew),
            Part::Piece(name) => figure.renames_a_piece(name, anew),
        };

        if !is_renamed {
            return Ok(false);
        }

        figure
            .is_sound()
            .map_err(|why| Error::WouldNotHoldTogether { why })?;

        let Some(stands) = self
            .document
            .as_ref()
            .and_then(|document| document.figures().find(|stands| stands.file == file))
        else {
            return Ok(false);
        };

        let clips = self.clips_named_anew((&file, &stands.path), part, anew)?;
        let respelled = match self.scene_named_anew(&stands.path, part, anew)? {
            Ok(respelled) => respelled,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return Ok(false);
            }
        };

        if let Some(document) = &mut self.document {
            document.renames_a_part_of_a_figure(RENAMES_A_PART, (&file, &figure), clips, respelled);
        }

        if self
            .clipping
            .opened
            .as_ref()
            .is_some_and(|opened| opened.model == file)
        {
            self.clipping.chosen = None;
        }

        Ok(true)
    }

    fn scene_named_anew(
        &self,
        figure: &Path,
        part: &Part,
        anew: &str,
    ) -> Result<std::result::Result<Vec<Respelled>, Refused>> {
        let named = match part {
            Part::Joint(name) => NamedPart::Joint(name),
            Part::Piece(name) => NamedPart::Piece(name),
        };
        let (Some(document), Ok(shelves)) = (&self.document, self.shelves()) else {
            return Ok(Ok(Vec::new()));
        };

        let at_hand = SceneAtHand {
            path: document.path(),
            written: document.folded()?,
            laid_out: document.scene(),
        };
        let said = who_names_a_part(
            at_hand,
            (&self.folders, document.registry()),
            (figure, named),
        )
        .map_err(|source| Error::Runtime {
            source: Box::new(source),
        })?;

        Ok(shelves.naming_a_part(document, said, (named, anew)))
    }

    fn clips_named_anew(
        &mut self,
        (file, path): (&str, &Path),
        part: &Part,
        anew: &str,
    ) -> Result<Vec<(String, MadeClip)>> {
        let Some(document) = &mut self.document else {
            return Ok(Vec::new());
        };

        let folder = PathBuf::from(folder_of_the_clips_of(&path.to_string_lossy()));
        let on_disk = fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .filter_map(|entry| Some(entry.ok()?.path()));
        let in_hand = document
            .changed_clips()
            .into_iter()
            .map(|clip| clip.path)
            .filter(|clip| clip.parent() == Some(folder.as_path()));

        let beside: BTreeMap<String, PathBuf> = on_disk
            .chain(in_hand)
            .filter_map(|path| Some((name_of_a_made_clip(&path)?.to_owned(), path)))
            .collect();

        let mut anew_in = Vec::new();

        for (name, path) in beside {
            let key = file_of_a_made_clip(file, &name);

            document.takes_in_a_clip(&key, &path)?;

            let Some(clip) = document.clip(&key) else {
                continue;
            };

            if let Some(renamed) =
                renamed_in(clip, part, anew).map_err(|()| Error::AlreadyKeyed {
                    clip: name,
                    part: anew.to_owned(),
                })?
            {
                anew_in.push((key, renamed));
            }
        }

        Ok(anew_in)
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
