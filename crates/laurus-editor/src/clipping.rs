mod keying;
mod opened;
mod posing;
mod swapping;

use std::{
    mem,
    path::{self, Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use laurus_asset::files;
use laurus_runtime::Stage;
use laurus_scene::{
    Channel, Id, Keys, MadeClip, file_of_a_made_clip, folder_of_the_clips_of, may_name_a_clip,
    name_of_a_made_clip,
};
use tracing::Level;

pub use self::{
    keying::{
        Beneath, adds_a_mark, changes_a_mark, copied_from, eases_keys, is_added_or_not,
        keeps_the_other_channels, keys_shown, moment_of, moves_keys, moves_to, pastes_keys,
        removes_a_mark, removes_keys, sets_a_key, sets_a_weight, smooths_keys, stands_kept,
        takes_otherwise, value_keyed, value_shown, weight_shown, writes_a_channel,
    },
    opened::{Row, Sheet, names_made_of, shapes_of, stands_with_joints},
    posing::{Kept, Posed},
    swapping::{pictures_of, swaps_a_picture, swaps_an_order, wears_at, wears_on},
};
use crate::{
    bench::Bench,
    document::{Document, Hand},
    dragging::Refused,
    error::Result,
    filing::{Respelled, respell_a_clip},
};

pub const SETS_KEYS: &str = "set keys";
pub const MOVES_KEYS: &str = "move keys";
pub const EASES_KEYS: &str = "ease keys";
pub const REMOVES_KEYS: &str = "remove keys";
pub const PASTES_KEYS: &str = "paste keys";
pub const SMOOTHS_KEYS: &str = "smooth keys";
pub const BENDS_KEYS: &str = "bend keys";
pub const ADDS_A_KEY: &str = "add a key";
pub const CHANGES_A_CLIP: &str = "change a clip";
pub const MARKS_A_CLIP: &str = "mark a clip";
const MAKES_A_CLIP: &str = "make a clip";
const REMOVES_A_CLIP: &str = "remove a clip";
const RENAMES_A_CLIP: &str = "rename a clip";
const SECONDS_OF_A_NEW_ONE: f64 = 1.0;
const A_NEW_ONE: &str = "clip";
const MILLISECONDS: f64 = 1000.0;
const MOST_TURNS: u32 = 10_000;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    All,
    Joint(String),
    Piece(String),
    Shape(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    Keys { whose: Whose, at: u32 },
    Mark(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub model: String,
    pub clip: String,
}

#[derive(Debug, Default)]
pub struct Clipping {
    pub of: Option<Id>,
    pub model: String,
    pub opened: Option<Opened>,
    pub at: f64,
    pub stands: bool,
    pub plays: bool,
    pub joint: Option<String>,
    pub piece: Option<String>,
    pub shape: Option<String>,
    pub chosen: Option<Chosen>,
    pub channel_shown: Option<Channel>,
    is_shown: bool,
    was_shown: bool,
    begun: Option<(Hand, Arc<MadeClip>)>,
    pasted: Option<MadeClip>,
}

pub fn thousandths(seconds: f64) -> u32 {
    (seconds.max(0.0) * MILLISECONDS).round() as u32
}

pub fn in_seconds(thousandths: u32) -> f64 {
    f64::from(thousandths) / MILLISECONDS
}

impl Opened {
    pub fn file(&self) -> String {
        file_of_a_made_clip(&self.model, &self.clip)
    }
}

impl Clipping {
    pub fn is_looked_at(&mut self) {
        self.is_shown = true;
    }

    pub fn begins_a_frame(&mut self) {
        self.was_shown = mem::take(&mut self.is_shown);
    }

    pub fn lets_go(&mut self) {
        self.stands = false;
        self.plays = false;
        self.chosen = None;
        self.begun = None;
    }

    pub fn opens(&mut self, clip: &str) {
        self.opened = Some(Opened {
            model: self.model.clone(),
            clip: clip.to_owned(),
        });
        self.at = 0.0;
        self.lets_go();
        self.stands = true;
    }

    pub fn stands_on(&mut self, whose: &Whose) {
        match whose {
            Whose::All => {}

            Whose::Joint(joint) => {
                self.stands_on_nothing();
                self.joint = Some(joint.clone());
            }

            Whose::Piece(piece) => {
                self.stands_on_nothing();
                self.piece = Some(piece.clone());
            }

            Whose::Shape(shape) => {
                self.stands_on_nothing();
                self.shape = Some(shape.clone());
            }
        }
    }

    pub fn whose_keys_are_set(&self) -> Option<Whose> {
        let of_a_joint = self.joint.clone().map(Whose::Joint);

        of_a_joint
            .or_else(|| self.piece.clone().map(Whose::Piece))
            .or_else(|| self.shape.clone().map(Whose::Shape))
    }

    pub fn stands_on_nothing(&mut self) {
        self.joint = None;
        self.piece = None;
        self.shape = None;
    }

    pub fn is_stood_on(&self, whose: &Whose) -> bool {
        match whose {
            Whose::All => false,
            Whose::Joint(joint) => self.joint.as_ref() == Some(joint),
            Whose::Piece(piece) => self.piece.as_ref() == Some(piece),
            Whose::Shape(shape) => self.shape.as_ref() == Some(shape),
        }
    }

    fn follows_whose(&mut self, whose: Option<(Id, String)>) {
        let is_another = whose
            .as_ref()
            .is_none_or(|(id, model)| self.of.as_ref() != Some(id) || self.model != *model);

        if is_another {
            let (of, model) = whose.unzip();

            self.of = of;
            self.model = model.unwrap_or_default();
            self.opened = None;
            self.stands_on_nothing();
            self.at = 0.0;
            self.lets_go();
        }
    }

    fn follows_what_there_is(&mut self, document: &Document, stage: &Stage) {
        let names = names_made_of(document, stage, &self.model);
        let is_there = |clip: &str| names.iter().any(|named| named.name == clip);

        if self
            .opened
            .as_ref()
            .is_none_or(|opened| !is_there(&opened.clip))
        {
            self.lets_go();
            self.opened = names.first().map(|first| Opened {
                model: self.model.clone(),
                clip: first.name.clone(),
            });
        }
    }

    fn goes_on(&mut self, lasts: f64, passed: Duration) {
        if self.plays && lasts > 0.0 {
            self.at = (self.at + passed.as_secs_f64()).rem_euclid(lasts);
        }

        self.at = self.at.clamp(0.0, lasts.max(0.0));
    }

    pub fn shown(&self) -> Option<(&Id, &str, f32)> {
        let opened = self.opened.as_ref()?;

        (self.is_shown && self.stands).then_some((
            self.of.as_ref()?,
            opened.clip.as_str(),
            self.at as f32,
        ))
    }

    fn began_with(&mut self, hand: Hand, now: &Arc<MadeClip>) -> Arc<MadeClip> {
        match &self.begun {
            Some((of, begun)) if *of == hand => Arc::clone(begun),

            _ => {
                self.begun = Some((hand, Arc::clone(now)));

                Arc::clone(now)
            }
        }
    }
}

impl Bench {
    pub fn follows_the_clips(&mut self, stage: &Stage, passed: Duration) {
        let Some(document) = &mut self.document else {
            self.clipping.follows_whose(None);

            return;
        };

        let whose = [self.moves.whose(), self.foremost.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|id| Some((id.clone(), stands_with_joints(document, stage, id)?)));

        self.clipping.follows_whose(whose);

        if self.plays || !self.clipping.is_shown {
            self.clipping.lets_go();
        }

        self.clipping.follows_what_there_is(document, stage);

        let Some(opened) = self.clipping.opened.clone() else {
            return;
        };

        if let Some(path) = self.path_of_a_clip(&opened)
            && let Some(document) = &mut self.document
            && !opened::is_broken(stage, &opened)
        {
            document.takes_in_a_clip(&opened.file(), &path).ok();
        }

        if let Some(sheet) = Sheet::of(self, stage) {
            self.clipping.goes_on(sheet.lasts, passed);
        }

        if let Some(copied) = self.clipping.pasted.take() {
            self.puts_down_what_was_copied(stage, &copied);
        }
    }

    fn puts_down_what_was_copied(&mut self, stage: &Stage, copied: &MadeClip) {
        let at = self.clipping.at;
        let beneath = self.beneath_the_keys(stage);

        self.changes_the_clip(PASTES_KEYS, |clip| {
            pastes_keys(clip, copied, at, beneath.as_ref());
        });
        self.clipping.stands = true;
    }

    pub fn beneath_the_keys(&self, stage: &Stage) -> Option<Beneath> {
        let (_, clip) = self.clip_opened()?;

        Beneath::of(stage.clips_of(&self.clipping.model)?, &clip)
    }

    fn path_of_a_clip(&self, opened: &Opened) -> Option<PathBuf> {
        let roots = self.where_scripts_are()?;

        if let Ok(found) = roots.found(&opened.file()) {
            return Some(found);
        }

        let model = roots.found(&opened.model).ok()?;
        let folder = folder_of_the_clips_of(&opened.model);
        let (_, folder) = folder.rsplit_once('/').unwrap_or(("", &folder));
        let file = opened.file();
        let (_, name) = file.rsplit_once('/')?;

        Some(model.with_file_name(folder).join(name))
    }

    pub fn opens_a_clip_file(&mut self, file: &str, stage: Option<&Stage>) -> bool {
        let found = self.model_that_has(file, stage);

        let Some((id, model, clip)) = found else {
            self.messages.say(
                Level::WARN,
                format!("No model in this scene has the clips of {file}"),
            );

            return false;
        };

        self.choose(&id, false);
        self.clipping.follows_whose(Some((id, model)));
        self.clipping.opens(&clip);

        true
    }

    fn model_that_has(&self, file: &str, stage: Option<&Stage>) -> Option<(Id, String, String)> {
        let path = self.shelves().ok()?.path_of(file)?;
        let clip = name_of_a_made_clip(&path)?.to_owned();
        let document = self.document.as_ref()?;
        let stage = stage?;

        document.scene().entities.keys().find_map(|id| {
            let model = stands_with_joints(document, stage, id)?;
            let opened = Opened {
                model: model.clone(),
                clip: clip.clone(),
            };
            let found = self.path_of_a_clip(&opened)?;
            let is_it = path::absolute(found).ok() == path::absolute(&path).ok();

            is_it.then(|| (id.clone(), model, clip.clone()))
        })
    }

    pub fn makes_a_clip(&mut self, stage: &Stage, like: Option<&str>, clip: MadeClip) {
        let model = self.clipping.model.clone();
        let Some(document) = &self.document else {
            return;
        };

        let names = names_made_of(document, stage, &model);
        let came = stage
            .clips_of(&model)
            .map(|clips| Arc::clone(clips.as_it_came()));
        let is_free = |name: &String| {
            names.iter().all(|named| named.name != *name)
                && came
                    .as_ref()
                    .is_none_or(|came| came.clip_named(name).is_none())
        };
        let like = like.unwrap_or(A_NEW_ONE);

        let free = [like.to_owned()]
            .into_iter()
            .chain((2..MOST_TURNS).map(|turn| format!("{like} {turn}")))
            .find(is_free);

        if let Some(clip_named) = free {
            let made = self.puts_a_clip(MAKES_A_CLIP, (None, &clip_named), clip, &[]);

            if self.tried(made).is_some() {
                self.clipping.opens(&clip_named);
            }
        }
    }

    pub fn makes_a_clip_from_nothing(&mut self, stage: &Stage) {
        self.makes_a_clip(stage, None, MadeClip::from_nothing(SECONDS_OF_A_NEW_ONE));
    }

    fn puts_a_clip(
        &mut self,
        named: &'static str,
        (before, name): (Option<&str>, &str),
        clip: MadeClip,
        respelled: &[Respelled],
    ) -> Result<()> {
        let opened = |clip: &str| Opened {
            model: self.clipping.model.clone(),
            clip: clip.to_owned(),
        };
        let becomes = opened(name);
        let before = before.map(opened);
        let path = self.path_of_a_clip(&becomes);

        if let (Some(path), Some(document)) = (path, &mut self.document) {
            document.takes_in_a_clip(&becomes.file(), &path)?;
            document.edit(named, None, |editing| {
                if let Some(before) = before {
                    editing.clip(&before.file(), None);
                }

                editing.clip(&becomes.file(), Some(Arc::new(clip)));
                editing.respell(respelled);
            });
        }

        Ok(())
    }

    fn clip_opened(&self) -> Option<(String, Arc<MadeClip>)> {
        let file = self.clipping.opened.as_ref()?.file();
        let clip = Arc::clone(self.document.as_ref()?.clip(&file)?);

        Some((file, clip))
    }

    pub fn renames_the_clip(&mut self, name: &str) {
        let Some((opened, (_, clip))) = self.clipping.opened.clone().zip(self.clip_opened()) else {
            return;
        };

        if name == opened.clip {
            return;
        }

        if !may_name_a_clip(name) {
            self.messages.say(
                Level::WARN,
                Refused::NoFileCalledThat(name.to_owned()).to_string(),
            );

            return;
        }

        let becomes = Opened {
            model: opened.model.clone(),
            clip: name.to_owned(),
        };

        let Some((from, to)) = self
            .path_of_a_clip(&opened)
            .zip(self.path_of_a_clip(&becomes))
        else {
            return;
        };

        let Some(document) = &self.document else {
            return;
        };

        let is_taken = document.clip(&becomes.file()).is_some()
            || (!document.holds_clip(&becomes.file()) && files::is_file(&to));

        if is_taken {
            self.messages.say(
                Level::WARN,
                Refused::NameIsTaken(becomes.file()).to_string(),
            );

            return;
        }

        let Some(said) = self.tried(self.who_names_this_clip(&from, &opened.clip)) else {
            return;
        };
        let folder = self
            .project
            .as_ref()
            .map(|project| project.folder.as_path())
            .or_else(|| document.path().parent())
            .unwrap_or(Path::new("."));

        let respelled = match respell_a_clip(folder, document, said, [&opened.clip, name]) {
            Ok(respelled) => respelled,

            Err(Refused::NamedBy(file)) => {
                let refused = Refused::NamedWhereTheFilesPaneFollows(file);

                self.messages.say(Level::WARN, refused.to_string());

                return;
            }

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };

        let renamed = self.puts_a_clip(
            RENAMES_A_CLIP,
            (Some(&opened.clip), name),
            MadeClip::clone(&clip),
            &respelled,
        );

        if self.tried(renamed).is_some() {
            let at = self.clipping.at;

            self.clipping.opens(name);
            self.clipping.at = at;
            self.says_which_scripts_still_say(&opened.clip);
        }
    }

    pub fn removes_the_clip(&mut self) {
        if let Some((file, _)) = self.clip_opened()
            && let Some(document) = &mut self.document
        {
            document.edit(REMOVES_A_CLIP, None, |editing| editing.clip(&file, None));
        }
    }

    pub fn changes_the_clip(
        &mut self,
        named: &'static str,
        with: impl FnOnce(&mut MadeClip),
    ) -> bool {
        let Some((file, before)) = self.clip_opened() else {
            return false;
        };

        self.puts_what_changed(named, None, (&file, &before, &before), with)
    }

    pub fn changes_the_clip_by_hand(
        &mut self,
        named: &'static str,
        with: impl FnOnce(&mut MadeClip),
    ) -> bool {
        let hand = self.hand();
        let Some((file, now)) = self.clip_opened() else {
            return false;
        };

        let begun = self.clipping.began_with(hand, &now);

        self.puts_what_changed(named, Some(hand), (&file, &begun, &now), with)
    }

    fn puts_what_changed(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        (file, from, now): (&str, &MadeClip, &MadeClip),
        with: impl FnOnce(&mut MadeClip),
    ) -> bool {
        let mut changed = from.clone();

        with(&mut changed);

        if changed == *now {
            return false;
        }

        if let Some(document) = &mut self.document {
            document.edit(named, hand, |editing| {
                editing.clip(file, Some(Arc::new(changed)));
            });
        }

        true
    }

    pub fn writes_the_keys_of(
        &mut self,
        named: &'static str,
        (whose, channel): (&Whose, Option<Channel>),
        keys: Keys,
        hand: Option<Hand>,
    ) {
        let Some((file, now)) = self.clip_opened() else {
            return;
        };

        self.puts_what_changed(named, hand, (&file, &now, &now), |clip| {
            writes_a_channel(clip, whose, channel, keys);
        });
    }

    pub fn smooths_the_chosen_keys_of_the_clip(&mut self) -> bool {
        let Some(Chosen::Keys { whose, at }) = self.clipping.chosen.clone() else {
            return false;
        };

        self.changes_the_keys_seen(SMOOTHS_KEYS, whose, |clip, whose| {
            smooths_keys(clip, whose, at);
        });

        true
    }

    fn changes_the_keys_seen(
        &mut self,
        named: &'static str,
        whose: Whose,
        changes: impl FnOnce(&mut MadeClip, &Whose),
    ) {
        let shown = self.clipping.channel_shown;
        let whose = shown
            .and_then(|_| self.clipping.whose_keys_are_set())
            .unwrap_or(whose);

        self.changes_the_clip(named, |clip| match (&whose, shown) {
            (Whose::Joint(joint), Some(channel)) => {
                keeps_the_other_channels(clip, (joint, channel), |clip| changes(clip, &whose));
            }

            _ => changes(clip, &whose),
        });
    }

    pub fn chooses_keys(&mut self, whose: Whose, at: f64) {
        self.clipping.stands_on(&whose);
        self.clipping.chosen = Some(Chosen::Keys {
            whose,
            at: thousandths(at),
        });
    }

    pub fn removes_what_is_chosen_of_the_clip(&mut self) -> bool {
        let Some(chosen) = self.clipping.chosen.take() else {
            return false;
        };

        match chosen {
            Chosen::Keys { whose, at } => {
                self.changes_the_keys_seen(REMOVES_KEYS, whose, |clip, whose| {
                    removes_keys(clip, whose, at);
                });
            }

            Chosen::Mark(mark) => {
                self.changes_the_clip(MARKS_A_CLIP, |clip| removes_a_mark(clip, mark));
            }
        }

        true
    }

    pub fn keys_copied(&self) -> Option<String> {
        let Some(Chosen::Keys { whose, at }) = &self.clipping.chosen else {
            return None;
        };
        let (_, clip) = self.clip_opened()?;

        Some(copied_from(&clip, whose, *at)?.written())
    }

    pub fn pastes_into_the_clip(&mut self, text: &str) -> bool {
        if !self.clipping.is_shown || self.clipping.opened.is_none() {
            return false;
        }

        let Ok(copied) = MadeClip::read(text) else {
            return false;
        };

        self.clipping.pasted = Some(copied);

        true
    }
}

#[cfg(test)]
mod tests;
