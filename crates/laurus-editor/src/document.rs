mod among;
mod beside;
mod calling;
mod clips;
mod copying;
mod cutting;
mod made_files;
mod own;
mod own_files;
mod pictures;
mod placed;
mod prefab_drafts;
mod replacing;
mod standing_in;
mod to_a_model;
mod to_an_effect;

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    iter::repeat,
    mem,
    path::{Path, PathBuf},
    slice,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use laurus_asset::{Figure, Heights, Rules, files};
pub use laurus_runtime::Changed;
use laurus_runtime::{HeldOver, PrefabFiles, SoundGroups};
use laurus_scene::{
    AnyOf, CastFile, EffectFile, Id, MOST_FILES, MadeClip, MaterialFile, Model, Part, Parts, Place,
    Registry, Scene, SharedFile, Standing, StoryFile, Value, Wears, Written,
    nodes::{Making, Nodes},
};

pub use self::{
    among::{Among, Toward},
    beside::{Beside, Hung},
    calling::{StillSaid, Told, Unfit, Unfollowed, called_anew, that_go_at_once},
    clips::Reclipped,
    copying::Pasted,
    cutting::{Grid, Refusal, around},
    made_files::{Made, is_named_elsewhere},
    own_files::{Drafted, OwnFile, Stands},
    pictures::Drawn,
    placed::{Outcome, Unplaced, WhatDiffers},
    replacing::Replaced,
    standing_in::{Placing, Texts},
    to_a_model::Taken,
    to_an_effect::Forgone,
};
use self::{
    among::{PUTS_IN_ORDER, sequences_in_order, stand_alone_in},
    calling::Calling,
    clips::{ClipSides, Clips},
    own::{Own, OwnBefore, OwnSides},
    own_files::Drafts,
    pictures::{Pictures, Sides},
    placed::Touched,
    prefab_drafts::{Merged, PrefabDrafts, PrefabSides},
};
use crate::{
    deleting::Deletion,
    error::{Error, Result},
    filing::{Moving, Respelled, Rewritten, replaces_in},
    over_a_game::brings_a_surface,
    versions::refuses_what_wants_a_lock,
};

static SERIALS: AtomicU64 = AtomicU64::new(1);

const LISTS_VOICES: &str = "list the voices of the game";
const WEARS: &str = "wears";
const MOST_DEEDS: usize = 1000;
const MOST_BYTES_OF_PICTURES_REMEMBERED: usize = 256 << 20;
const MOST_ENTITIES_REMEMBERED: usize = 1 << 18;
const TAKES_UP_WHAT_IS_WRITTEN: &str = "take up what was written elsewhere";
const FIRST_TURN: u32 = 2;
const SEVERAL_THINGS: &str = "several things at once";
const WRITTEN_A_METRE: f64 = 1e4;
const WRITTEN_A_DEGREE: f64 = 1e3;
const DIGITS_OF_A_SCALE: i32 = 5;
pub const PARTS_OF_THE_WHOLE: [&str; 8] = [
    "sky", "day", "clouds", "fog", "wind", "weather", "flat", "grain",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hand(pub u64);

type Entities = BTreeMap<Id, [Option<Written>; 2]>;
type Listed = [Vec<String>; 2];
pub type Moved = [PathBuf; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    pub moved: Moved,
    pub texts: Vec<Rewritten>,
}

pub type TimesChanged = [u64; 10];

#[derive(Clone, Debug, PartialEq)]
pub enum Errand {
    Move(Shift),
    MoveBack(Shift),
    PutBack(Deletion),
    ThrowAway(Deletion),
    Unmake(Made),
    Remake(Made),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placed {
    WhereItStands,
    AsWritten,
}

#[derive(Clone, Debug, Default)]
pub struct Reached(BTreeMap<String, u32>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfTheDeeds<'a> {
    pub named: Option<&'a str>,
    pub deeds_done: usize,
    pub is_done: bool,
    pub is_present: bool,
    pub is_saved: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Deed {
    number: u64,
    named: Cow<'static, str>,
    entities: Entities,
    strays: Entities,
    called: Vec<[Id; 2]>,
    whole: Option<[Parts; 2]>,
    pictures: BTreeMap<String, Sides>,
    clips: BTreeMap<String, ClipSides>,
    own: OwnSides,
    prefabs: PrefabSides,
    packs: Option<Listed>,
    voices: Option<Listed>,
    moved: Vec<Shift>,
    files_called: Vec<[Stands; 2]>,
    deleted: Vec<Deletion>,
    made: Vec<Made>,
    bytes_of_pictures: usize,
    is_from_the_game: bool,
    hand: Option<Hand>,
}

#[derive(Default)]
struct Difference {
    entities: Entities,
    strays: Entities,
    called: Vec<[Id; 2]>,
    whole: Option<[Parts; 2]>,
    pictures: BTreeMap<String, Sides>,
    clips: BTreeMap<String, ClipSides>,
    own: OwnSides,
    prefabs: PrefabSides,
    packs: Option<Listed>,
    voices: Option<Listed>,
    moved: Vec<Shift>,
    files_called: Vec<[Stands; 2]>,
    deleted: Vec<Deletion>,
    made: Vec<Made>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub text: String,
    pub pictures: Vec<Drawn>,
    pub clips: Vec<Reclipped>,
    pub materials: Vec<Drafted>,
    pub effects: Vec<Drafted<EffectFile>>,
    pub shared: Vec<Drafted<SharedFile>>,
    pub stories: Vec<Drafted<StoryFile>>,
    pub casts: Vec<Drafted<CastFile>>,
    pub rules: Vec<Drafted<Rules>>,
    pub figures: Vec<Drafted<Figure>>,
    pub prefabs: Vec<Drafted<String>>,
    pub called: Vec<[Id; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub id: Id,
    pub under: Standing,
    pub at: Standing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakenHold {
    pub stood: Stood,
    written: Place,
}

pub struct Document {
    serial: u64,
    path: PathBuf,
    prefabs: PrefabFiles,
    registry: Registry,
    scene: Scene,
    as_saved: Scene,
    as_saved_by: PrefabFiles,
    on_disk: Option<u64>,
    pictures: Pictures,
    clips: Clips,
    own: Own,
    prefab_drafts: PrefabDrafts,
    files_called: Vec<[String; 2]>,
    to_follow: BTreeSet<String>,
    packs: Vec<String>,
    packs_changed: bool,
    voices: Vec<String>,
    voices_changed: bool,
    sound_groups: SoundGroups,
    errands: Vec<Errand>,
    done: VecDeque<Deed>,
    undone: Vec<Deed>,
    gathers_deeds: bool,
    takes_from_the_game: bool,
    changed: Changed,
    called_anew: Vec<[Id; 2]>,
    called_since_saved: Vec<[Id; 2]>,
    deeds: u64,
    bottom: u64,
    saved: u64,
    revision: u64,
    touched: Touched,
    to_save_again: bool,
    path_before_saving_as: Option<PathBuf>,
}

pub struct Editing<'a> {
    scene: &'a mut Scene,
    before: BTreeMap<Id, Option<Written>>,
    strays_before: BTreeMap<Id, Option<Written>>,
    called: Vec<[Id; 2]>,
    whole_before: Option<Parts>,
    pictures: &'a mut Pictures,
    pictures_before: BTreeMap<String, Arc<Heights>>,
    clips: &'a mut Clips,
    clips_before: BTreeMap<String, Option<Arc<MadeClip>>>,
    own: &'a mut Own,
    own_before: OwnBefore,
    prefab_drafts: &'a mut PrefabDrafts,
    prefabs_before: BTreeMap<PathBuf, Arc<Scene>>,
}

impl Editing<'_> {
    fn remember(&mut self, id: &Id) {
        if !self.before.contains_key(id) {
            self.before
                .insert(id.clone(), self.scene.entities.get(id).cloned());
        }
    }

    pub fn entity(&mut self, id: &Id) -> Option<&mut Written> {
        self.remember(id);
        self.scene.entities.get_mut(id)
    }

    pub fn put(&mut self, id: &Id, written: Written) {
        self.remember(id);
        self.scene.entities.insert(id.clone(), written);
    }

    pub fn take(&mut self, id: &Id) {
        self.remember(id);
        self.scene.entities.remove(id);
    }

    fn stray_becomes(&mut self, id: &Id, becomes: Option<Written>) {
        let before = match becomes {
            Some(written) => self.scene.strays.insert(id.clone(), written),
            None => self.scene.strays.remove(id),
        };

        self.strays_before.entry(id.clone()).or_insert(before);
    }

    pub fn whole(&mut self) -> &mut Parts {
        self.whole_before
            .get_or_insert_with(|| self.scene.whole.clone());

        &mut self.scene.whole
    }

    pub fn draw(&mut self, file: &str, heights: &Arc<Heights>) {
        if let Some(before) = self.pictures.becomes(file, heights) {
            self.pictures_before
                .entry(file.to_owned())
                .or_insert(before);
        }
    }

    pub fn clip(&mut self, file: &str, clip: Option<Arc<MadeClip>>) {
        if let Some(before) = self.clips.becomes(file, clip) {
            self.clips_before.entry(file.to_owned()).or_insert(before);
        }
    }

    pub fn respell(&mut self, respelled: &[Respelled]) {
        for Respelled {
            entity,
            part,
            field,
            value,
        } in respelled
        {
            if let Some(table) = self
                .entity(entity)
                .and_then(|written| written.parts.get_mut(part))
            {
                table.insert(field.clone(), toml::Value::String(value.clone()));
            }
        }
    }

    fn has_a_prefab_say(&mut self, path: &Path, says: &Arc<Scene>) {
        if let Some(before) = self.prefab_drafts.becomes(path, says) {
            self.prefabs_before.entry(path.to_owned()).or_insert(before);
        }
    }

    pub fn has_a_material_say(&mut self, file: &str, material: &MaterialFile) {
        self.own_before.material(self.own, file, material);
    }

    pub fn has_an_effect_say(&mut self, file: &str, effect: &EffectFile) {
        self.own_before.effect(self.own, file, effect);
    }

    pub fn has_rules_say(&mut self, file: &str, says: &Rules) {
        self.own_before.rules(self.own, file, says);
    }

    pub fn has_a_figure_say(&mut self, file: &str, says: &Figure) {
        self.own_before.figure(self.own, file, says);
    }

    pub fn has_shared_values_say(&mut self, file: &str, says: &SharedFile) {
        self.own_before.shared_values(self.own, file, says);
    }

    pub fn has_a_story_say(&mut self, file: &str, story: &StoryFile) {
        self.own_before.story(self.own, file, story);
    }

    pub fn has_a_cast_say(&mut self, file: &str, cast: &CastFile) {
        self.own_before.cast(self.own, file, cast);
    }
}

impl Difference {
    fn is_nothing(&self) -> bool {
        !self.is_of_the_scene()
            && self.pictures.is_empty()
            && self.clips.is_empty()
            && self.own.is_empty()
            && self.packs.is_none()
            && self.voices.is_none()
            && self.moved.is_empty()
            && self.deleted.is_empty()
    }

    fn is_of_the_scene(&self) -> bool {
        !self.entities.is_empty()
            || !self.strays.is_empty()
            || self.whole.is_some()
            || !self.prefabs.is_empty()
    }
}

impl From<Deed> for Difference {
    fn from(deed: Deed) -> Self {
        Self {
            entities: deed.entities,
            strays: deed.strays,
            called: deed.called,
            whole: deed.whole,
            pictures: deed.pictures,
            clips: deed.clips,
            own: deed.own,
            prefabs: deed.prefabs,
            packs: deed.packs,
            voices: deed.voices,
            moved: deed.moved,
            files_called: deed.files_called,
            deleted: deed.deleted,
            made: deed.made,
        }
    }
}

impl Deed {
    fn size(&self) -> usize {
        let written_in: usize = self
            .prefabs
            .values()
            .flatten()
            .map(|scene| scene.entities.len())
            .sum();

        self.entities.len() + self.strays.len() + self.clips.len() + self.own.len() + written_in + 1
    }

    fn goes_on_with(&mut self, number: u64, difference: Difference) {
        self.number = number;
        self.called.extend(difference.called);
        self.moved.extend(difference.moved);
        self.files_called.extend(difference.files_called);
        self.deleted.extend(difference.deleted);
        self.made.extend(difference.made);

        for (all, goes_on) in [
            (&mut self.entities, difference.entities),
            (&mut self.strays, difference.strays),
        ] {
            for (id, [before, after]) in goes_on {
                all.entry(id)
                    .and_modify(|sides| sides[1].clone_from(&after))
                    .or_insert([before, after]);
            }
        }

        if let Some([before, after]) = difference.whole {
            match &mut self.whole {
                Some(sides) => sides[1] = after,
                None => self.whole = Some([before, after]),
            }
        }

        for (file, [before, after]) in difference.pictures {
            self.pictures
                .entry(file)
                .and_modify(|sides| sides[1].clone_from(&after))
                .or_insert([before, after]);
        }

        for (file, [before, after]) in difference.clips {
            self.clips
                .entry(file)
                .and_modify(|sides| sides[1].clone_from(&after))
                .or_insert([before, after]);
        }

        self.own.goes_on_with(difference.own);

        for (path, [before, after]) in difference.prefabs {
            self.prefabs
                .entry(path)
                .and_modify(|sides| sides[1].clone_from(&after))
                .or_insert([before, after]);
        }

        if let Some([before, after]) = difference.packs {
            match &mut self.packs {
                Some(sides) => sides[1] = after,
                None => self.packs = Some([before, after]),
            }
        }

        if let Some([before, after]) = difference.voices {
            match &mut self.voices {
                Some(sides) => sides[1] = after,
                None => self.voices = Some([before, after]),
            }
        }

        self.weighs_its_pictures();
    }

    fn leaves_out_what_came_back(&mut self) {
        for all in [&mut self.entities, &mut self.strays] {
            all.retain(|_, [before, after]| before != after);
        }

        self.clips.retain(|_, [before, after]| before != after);
        self.own.leaves_out_what_came_back();
        self.prefabs.retain(|_, [before, after]| before != after);
        self.whole.take_if(|[before, after]| before == after);
        self.packs.take_if(|[before, after]| before == after);
        self.voices.take_if(|[before, after]| before == after);
    }

    fn changes_nothing(&self) -> bool {
        self.deleted.is_empty() && self.writes_nothing()
    }

    fn is_of_the_trash_alone(&self) -> bool {
        !self.deleted.is_empty() && self.writes_nothing()
    }

    fn writes_nothing(&self) -> bool {
        self.entities.is_empty()
            && self.strays.is_empty()
            && self.whole.is_none()
            && self.pictures.is_empty()
            && self.clips.is_empty()
            && self.own.is_empty()
            && self.prefabs.is_empty()
            && self.packs.is_none()
            && self.voices.is_none()
            && self.moved.is_empty()
    }

    fn weighs_its_pictures(&mut self) {
        self.bytes_of_pictures = self
            .pictures
            .values()
            .map(|[before, after]| before.bytes_apart(after))
            .sum();
    }

    fn side(&self, after: bool) -> impl Iterator<Item = (&Id, Option<&Written>)> {
        self.entities
            .iter()
            .map(move |(id, sides)| (id, sides[usize::from(after)].as_ref()))
    }
}

impl Document {
    pub fn of(path: &Path, scene: Scene, prefabs: PrefabFiles, registry: Registry) -> Self {
        Self {
            serial: SERIALS.fetch_add(1, Ordering::Relaxed),
            path: path.to_owned(),
            as_saved_by: prefabs.clone(),
            prefabs,
            registry,
            as_saved: scene.clone(),
            on_disk: what_is_at(path),
            pictures: Pictures::default(),
            clips: Clips::default(),
            own: Own::default(),
            prefab_drafts: PrefabDrafts::default(),
            files_called: Vec::new(),
            to_follow: BTreeSet::new(),
            packs: Vec::new(),
            packs_changed: false,
            voices: Vec::new(),
            voices_changed: false,
            sound_groups: SoundGroups::default(),
            errands: Vec::new(),
            scene,
            done: VecDeque::new(),
            undone: Vec::new(),
            gathers_deeds: false,
            takes_from_the_game: false,
            changed: Changed::default(),
            called_anew: Vec::new(),
            called_since_saved: Vec::new(),
            deeds: 0,
            bottom: 0,
            saved: 0,
            revision: 0,
            touched: Touched::default(),
            to_save_again: false,
            path_before_saving_as: None,
        }
    }

    pub const fn serial(&self) -> u64 {
        self.serial
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub const fn times_changed(&self) -> TimesChanged {
        [
            self.revision,
            self.pictures.times_drawn(),
            self.clips.times_changed(),
            self.own.materials.times_changed(),
            self.own.effects.times_changed(),
            self.own.shared.times_changed(),
            self.own.stories.times_changed(),
            self.own.casts.times_changed(),
            self.own.rules.times_changed(),
            self.own.figures.times_changed(),
        ]
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub const fn scene(&self) -> &Scene {
        &self.scene
    }

    pub const fn registry(&self) -> &Registry {
        &self.registry
    }

    pub const fn prefabs(&self) -> &PrefabFiles {
        &self.prefabs
    }

    fn now(&self) -> u64 {
        self.done
            .iter()
            .rev()
            .find(|deed| !deed.is_of_the_trash_alone())
            .map_or(self.bottom, |deed| deed.number)
    }

    pub fn is_unsaved(&self) -> bool {
        self.now() != self.saved
            || self.pictures.are_changed_from_what_is_written()
            || self.clips.are_changed()
            || self.own.are_changed()
            || self.prefab_drafts.are_changed()
    }

    pub fn unsaved_files(&self) -> Vec<PathBuf> {
        let scene = (self.now() != self.saved).then(|| self.path.clone());

        scene
            .into_iter()
            .chain(
                self.pictures
                    .changed(|_| true)
                    .into_iter()
                    .map(|drawn| drawn.path),
            )
            .chain(self.clips.changed().into_iter().map(|made| made.path))
            .chain(self.own.changed().map(|stands| stands.path))
            .chain(self.prefab_drafts.changed_paths())
            .collect()
    }

    pub fn holds_clip(&self, file: &str) -> bool {
        self.clips.holds(file)
    }

    pub fn clip(&self, file: &str) -> Option<&Arc<MadeClip>> {
        self.clips.now(file)
    }

    pub fn takes_in_a_clip(&mut self, file: &str, path: &Path) -> Result<()> {
        self.clips.takes_in(file, path)
    }

    pub fn clips_held_over(&self) -> BTreeMap<String, HeldOver> {
        self.clips.held_over()
    }

    pub fn picture(&self, file: &str) -> Option<&Arc<Heights>> {
        self.pictures.now(file)
    }

    pub fn path_of_a_picture(&self, file: &str) -> Option<&Path> {
        self.pictures.path_of(file)
    }

    pub fn material(&self, file: &str) -> Option<&MaterialFile> {
        self.own.materials.now(file)
    }

    pub fn effect(&self, file: &str) -> Option<&EffectFile> {
        self.own.effects.now(file)
    }

    pub fn nodes_of(&self, making: Making, file: &str) -> Option<&Nodes> {
        match making {
            Making::Material => self.material(file)?.nodes(),
            Making::Effect => Some(self.effect(file)?.nodes()),
        }
    }

    pub fn is_made_of_nodes(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        making: Making,
        file: &str,
        nodes: Nodes,
    ) -> Result<()> {
        match making {
            Making::Material => {
                if let Some(mut material) = self.material(file).cloned() {
                    material.is_made_of(Some(nodes));
                    self.has_a_material_say(named, hand, file, &material)?;
                }
            }

            Making::Effect => {
                self.has_an_effect_say(named, hand, file, &EffectFile::of(nodes));
            }
        }

        Ok(())
    }

    pub fn materials(&self) -> impl Iterator<Item = Stands> + '_ {
        self.own.materials.stand()
    }

    pub fn effects(&self) -> impl Iterator<Item = Stands> + '_ {
        self.own.effects.stand()
    }

    pub fn takes_in_a_material(&mut self, stands: &Stands) -> Result<()> {
        self.own.materials.takes_in(stands)
    }

    pub fn takes_in_an_effect(&mut self, stands: &Stands) -> Result<()> {
        self.own.effects.takes_in(stands)
    }

    pub fn material_drafts(&self) -> BTreeMap<String, MaterialFile> {
        self.own.materials.drafts()
    }

    pub fn take_what_is_drafted(&mut self) -> Drafts<MaterialFile> {
        self.own.materials.take_what_is_drafted()
    }

    pub fn take_what_is_drafted_of_figures(&mut self) -> Drafts<Figure> {
        self.own.figures.take_what_is_drafted()
    }

    pub fn take_what_is_drafted_of_effects(&mut self) -> Drafts<EffectFile> {
        self.own.effects.take_what_is_drafted()
    }

    pub fn shared_values(&self, file: &str) -> Option<&SharedFile> {
        self.own.shared.now(file)
    }

    pub fn takes_in_shared_values(&mut self, stands: &Stands) -> Result<()> {
        self.own.shared.takes_in(stands)
    }

    pub fn take_what_is_drafted_of_what_is_shared(&mut self) -> Drafts<SharedFile> {
        self.own.shared.take_what_is_drafted()
    }

    pub fn rules(&self, file: &str) -> Option<&Rules> {
        self.own.rules.now(file)
    }

    pub fn takes_in_rules(&mut self, stands: &Stands) -> Result<()> {
        self.own.rules.takes_up(&Drafted {
            stands: stands.clone(),
            says: Rules::default(),
        })
    }

    pub fn has_rules_say(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        file: &str,
        says: &Rules,
    ) {
        self.edit(named, hand, |editing| editing.has_rules_say(file, says));
    }

    pub fn figure(&self, file: &str) -> Option<&Figure> {
        self.own.figures.now(file)
    }

    pub fn figures(&self) -> impl Iterator<Item = Stands> + '_ {
        self.own.figures.stand()
    }

    pub fn takes_in_a_figure(&mut self, stands: &Stands) -> Result<()> {
        self.own.figures.takes_in(stands)
    }

    pub fn has_a_figure_say(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        file: &str,
        says: &Figure,
    ) {
        self.edit(named, hand, |editing| editing.has_a_figure_say(file, says));
    }

    pub fn renames_a_part_of_a_figure(
        &mut self,
        named: &'static str,
        (file, says): (&str, &Figure),
        clips: Vec<(String, MadeClip)>,
        respelled: Vec<Respelled>,
    ) {
        self.edit(named, None, |editing| {
            editing.has_a_figure_say(file, says);

            for (file, clip) in clips {
                editing.clip(&file, Some(Arc::new(clip)));
            }

            editing.respell(&respelled);
        });
    }

    pub fn story(&self, file: &str) -> Option<&StoryFile> {
        self.own.stories.now(file)
    }

    pub fn cast(&self, file: &str) -> Option<&CastFile> {
        self.own.casts.now(file)
    }

    pub fn stories(&self) -> impl Iterator<Item = Stands> + '_ {
        self.own.stories.stand()
    }

    pub fn casts(&self) -> impl Iterator<Item = Stands> + '_ {
        self.own.casts.stand()
    }

    pub fn takes_in_a_story(&mut self, stands: &Stands) -> Result<()> {
        self.own.stories.takes_in(stands)
    }

    pub fn takes_in_a_cast(&mut self, stands: &Stands) -> Result<()> {
        self.own.casts.takes_in(stands)
    }

    pub fn take_what_is_drafted_of_stories(&mut self) -> Drafts<StoryFile> {
        self.own.stories.take_what_is_drafted()
    }

    pub fn take_what_is_drafted_of_casts(&mut self) -> Drafts<CastFile> {
        self.own.casts.take_what_is_drafted()
    }

    pub fn has_a_story_say(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        file: &str,
        story: &StoryFile,
    ) {
        self.edit(named, hand, |editing| editing.has_a_story_say(file, story));
    }

    pub fn has_a_cast_say(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        file: &str,
        cast: &CastFile,
        told_by_it: &[(String, StoryFile)],
    ) {
        self.edit(named, hand, |editing| {
            editing.has_a_cast_say(file, cast);

            for (file, story) in told_by_it {
                editing.has_a_story_say(file, story);
            }
        });
    }

    pub fn has_shared_values_say(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        file: &str,
        says: &SharedFile,
    ) {
        self.edit(named, hand, |editing| {
            editing.has_shared_values_say(file, says);
        });
    }

    pub fn take_the_files_called_anew(&mut self) -> Vec<[String; 2]> {
        mem::take(&mut self.files_called)
    }

    pub fn has_a_material_say(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        file: &str,
        material: &MaterialFile,
    ) -> Result<()> {
        let is_refused = self
            .materials()
            .find(|stands| stands.file == file)
            .is_some_and(|stands| brings_a_surface(&stands.path, self.material(file), material));

        if is_refused {
            return Err(Error::SurfaceOfAModsOwn);
        }

        self.edit(named, hand, |editing| {
            editing.has_a_material_say(file, material);
        });

        Ok(())
    }

    pub fn has_an_effect_say(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        file: &str,
        effect: &EffectFile,
    ) {
        self.edit(named, hand, |editing| {
            editing.has_an_effect_say(file, effect);
        });
    }

    pub fn follows_its_own_files(&mut self) -> Result<bool> {
        if !self.own.are_to_be_looked_at_again() {
            return Ok(false);
        }

        self.takes_up_its_own_files_written_elsewhere()
    }

    fn takes_up_its_own_files_written_elsewhere(&mut self) -> Result<bool> {
        let is_saved = !self.is_unsaved();
        let (taken_up, went) = self.own.with_what_was_written_elsewhere();

        self.edit(TAKES_UP_WHAT_IS_WRITTEN, None, |editing| {
            editing.own_before.takes_up(editing.own, &taken_up);
        });

        if is_saved {
            self.saved = self.now();
        }

        went.map(|()| !taken_up.is_empty())
    }

    pub fn begins_a_picture(&mut self, file: &str, path: &Path, heights: Arc<Heights>) {
        self.pictures.begins(file, path, heights);
    }

    pub fn takes_in_a_picture(
        &mut self,
        file: &str,
        path: &Path,
        reads: impl FnOnce() -> Result<Arc<Heights>>,
    ) -> Result<()> {
        if self.pictures.holds(file) {
            self.follows_its_pictures([file])?;
        } else {
            self.pictures.takes_in(file, path, reads()?);
        }

        Ok(())
    }

    pub fn take_what_was_drawn(&mut self) -> Vec<(String, Arc<Heights>)> {
        self.pictures.take_what_was_drawn()
    }

    pub fn can_undo(&self) -> Option<&str> {
        self.done.back().map(|deed| deed.named.as_ref())
    }

    pub fn can_redo(&self) -> Option<&str> {
        self.undone.last().map(|deed| deed.named.as_ref())
    }

    fn listed<'a>(&self, deed: &'a Deed, deeds_done: usize) -> OfTheDeeds<'a> {
        let done = self.done.len();

        OfTheDeeds {
            named: Some(deed.named.as_ref()),
            deeds_done,
            is_done: deeds_done <= done,
            is_present: deeds_done == done,
            is_saved: deed.number == self.saved,
        }
    }

    pub fn deeds(&self) -> Vec<OfTheDeeds<'_>> {
        let done = self.done.len();
        let undone = self
            .undone
            .iter()
            .enumerate()
            .map(|(at, deed)| self.listed(deed, done + self.undone.len() - at));
        let done_latest_first = self
            .done
            .iter()
            .enumerate()
            .rev()
            .map(|(at, deed)| self.listed(deed, at + 1));
        let before_all = OfTheDeeds {
            named: None,
            deeds_done: 0,
            is_done: true,
            is_present: done == 0,
            is_saved: self.bottom == self.saved,
        };

        undone
            .chain(done_latest_first)
            .chain([before_all])
            .collect()
    }

    pub fn has_deeds(&self) -> bool {
        !self.done.is_empty() || !self.undone.is_empty()
    }

    pub fn forgot_deeds(&self) -> bool {
        self.bottom != 0
    }

    pub fn goes_to(&mut self, deeds_done: usize) {
        while self.done.len() > deeds_done {
            self.undo();
        }

        while self.done.len() < deeds_done && !self.undone.is_empty() {
            self.redo();
        }
    }

    pub fn packs(&self) -> &[String] {
        &self.packs
    }

    pub fn knows_the_packs(&mut self, packs: Vec<String>) {
        self.packs = packs;
    }

    pub fn uses_packs(&mut self, named: &'static str, packs: Vec<String>) {
        if packs == self.packs {
            return;
        }

        let before = mem::replace(&mut self.packs, packs.clone());

        self.packs_changed = true;
        self.did(
            named,
            None,
            Difference {
                packs: Some([before, packs]),
                ..Difference::default()
            },
        );
        self.forgets_what_was_undone();
    }

    pub fn knows_the_voices(&mut self, voices: Vec<String>) {
        self.voices = voices;
    }

    pub const fn sound_groups(&self) -> &SoundGroups {
        &self.sound_groups
    }

    pub fn knows_the_sound_groups(&mut self, groups: SoundGroups) {
        self.sound_groups = groups;
    }

    pub fn lists_voices(&mut self, voices: Vec<String>) {
        if voices == self.voices {
            return;
        }

        let before = mem::replace(&mut self.voices, voices.clone());

        self.voices_changed = true;
        self.did(
            LISTS_VOICES,
            None,
            Difference {
                voices: Some([before, voices]),
                ..Difference::default()
            },
        );
        self.forgets_what_was_undone();
    }

    pub fn take_the_errands(&mut self) -> Vec<Errand> {
        mem::take(&mut self.errands)
    }

    pub fn has_made(&mut self, made: Made) {
        if let Some(last) = self.done.back_mut() {
            last.made.push(made);
        }
    }

    pub fn has_thrown_away(&mut self, deletion: Deletion) {
        self.did(
            "delete files",
            None,
            Difference {
                deleted: vec![deletion],
                ..Difference::default()
            },
        );
        self.forgets_what_was_undone();
    }

    pub fn takes_in_what_names(&mut self, moving: &Moving) -> Result<()> {
        moving
            .materials
            .iter()
            .try_for_each(|drafted| self.own.materials.takes_in(&drafted.stands))?;

        moving
            .effects
            .iter()
            .try_for_each(|drafted| self.own.effects.takes_in(&drafted.stands))?;

        moving
            .stories
            .iter()
            .try_for_each(|drafted| self.own.stories.takes_in(&drafted.stands))?;

        moving
            .casts
            .iter()
            .try_for_each(|drafted| self.own.casts.takes_in(&drafted.stands))
    }

    pub fn follows_what_was_written(&mut self, written: &[PathBuf]) -> Result<Option<Scene>> {
        let files: BTreeSet<String> = written
            .iter()
            .flat_map(|path| self.prefabs.named_at(path))
            .collect();
        let mut prefabs = self.prefabs.clone();

        for path in written {
            if let Some(says) =
                self.prefab_drafts
                    .reads_anew(path, &self.prefabs, &self.registry)?
            {
                prefabs.says_instead(path, &says, false);
            }
        }

        if files.is_empty() {
            return Ok(None);
        }

        let mut prefabs = prefabs.without(&files);

        let scene = prefabs
            .unfolded_anew(&self.scene, &self.prefabs, &self.registry)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            })?;

        self.prefabs = prefabs;
        self.touched.all = self.revision + 1;

        Ok(Some(scene))
    }

    pub fn names_anew(&mut self, moving: &Moving) {
        let Moving {
            moved,
            names,
            materials,
            effects,
            stories,
            casts,
            called,
            respelled,
            clips,
            texts,
        } = moving;

        for Reclipped { file, path, .. } in clips {
            if let Err(error) = self.clips.takes_in(file, path) {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "a clip that names what moved could not be read"
                );
            }
        }

        let written: Vec<PathBuf> = texts.iter().map(|text| text.path.clone()).collect();
        let laid_out_anew = self
            .follows_what_was_written(&written)
            .unwrap_or_else(|error| {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    "what was written could not be followed"
                );

                None
            });
        let stays_as_saved = !self.is_unsaved()
            && laid_out_anew.is_some()
            && names.is_empty()
            && respelled.is_empty()
            && clips.is_empty();

        let anew = |file: &str| names.get(file).cloned();
        let names_it = |parts: &Parts| replaces_in(&mut parts.clone(), &anew) > 0;
        let ids: Vec<Id> = self.scene.entities.keys().cloned().collect();

        let shift = Shift {
            moved: moved.clone(),
            texts: texts.clone(),
        };

        self.edit_moving("move a file", None, Some((&shift, called)), |editing| {
            for id in &ids {
                let is_named = editing
                    .scene
                    .entities
                    .get(id)
                    .is_some_and(|written| names_it(&written.parts));

                if is_named && let Some(written) = editing.entity(id) {
                    replaces_in(&mut written.parts, &anew);
                }
            }

            if names_it(&editing.scene.whole) {
                replaces_in(editing.whole(), &anew);
            }

            for (id, written) in laid_out_anew.into_iter().flat_map(|scene| scene.entities) {
                if editing.scene.entities.get(&id) != Some(&written) {
                    editing.put(&id, written);
                }
            }

            editing.respell(respelled);

            for Reclipped { file, clip, .. } in clips {
                editing.clip(file, clip.clone());
            }

            for Drafted { stands, says } in materials {
                editing.has_a_material_say(&stands.file, says);
            }

            for Drafted { stands, says } in effects {
                editing.has_an_effect_say(&stands.file, says);
            }

            for Drafted { stands, says } in stories {
                editing.has_a_story_say(&stands.file, says);
            }

            for Drafted { stands, says } in casts {
                editing.has_a_cast_say(&stands.file, says);
            }
        });

        self.files_are_called(called);

        if stays_as_saved {
            self.saved = self.now();
        }
    }

    fn files_are_called<'a>(&mut self, called: impl IntoIterator<Item = &'a [Stands; 2]>) {
        for [before, anew] in called {
            self.own.are_called(before, anew);
            self.files_called
                .push([before.file.clone(), anew.file.clone()]);
        }
    }

    pub fn folded(&self) -> Result<Scene> {
        self.prefabs
            .folded(&self.scene, &self.registry)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            })
    }

    pub fn take_the_packs_if_changed(&mut self) -> Option<Vec<String>> {
        mem::take(&mut self.packs_changed).then(|| self.packs.clone())
    }

    pub fn take_the_voices_if_changed(&mut self) -> Option<Vec<String>> {
        mem::take(&mut self.voices_changed).then(|| self.voices.clone())
    }

    pub fn take_what_changed(&mut self) -> Option<Changed> {
        let changed = mem::take(&mut self.changed);

        (changed != Changed::default()).then_some(changed)
    }

    pub fn edit<T>(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        with: impl FnOnce(&mut Editing<'_>) -> T,
    ) -> T {
        self.edit_moving(named, hand, None, with)
    }

    fn edit_moving<T>(
        &mut self,
        named: &'static str,
        hand: Option<Hand>,
        moved: Option<(&Shift, &[[Stands; 2]])>,
        with: impl FnOnce(&mut Editing<'_>) -> T,
    ) -> T {
        let mut editing = Editing {
            scene: &mut self.scene,
            before: BTreeMap::new(),
            strays_before: BTreeMap::new(),
            called: Vec::new(),
            whole_before: None,
            pictures: &mut self.pictures,
            pictures_before: BTreeMap::new(),
            clips: &mut self.clips,
            clips_before: BTreeMap::new(),
            own: &mut self.own,
            own_before: OwnBefore::default(),
            prefab_drafts: &mut self.prefab_drafts,
            prefabs_before: BTreeMap::new(),
        };

        let said = with(&mut editing);
        let Editing {
            before,
            strays_before,
            called,
            whole_before,
            pictures_before,
            clips_before,
            own_before,
            prefabs_before,
            ..
        } = editing;

        let entities = changed_since(before, &self.scene.entities);
        let strays = changed_since(strays_before, &self.scene.strays);
        let whole = whole_before
            .filter(|before| *before != self.scene.whole)
            .map(|before| [before, self.scene.whole.clone()]);

        let difference = Difference {
            entities,
            strays,
            called,
            whole,
            pictures: self.pictures.changed_since(pictures_before),
            clips: self.clips.changed_since(clips_before),
            own: self.own.changed_since(own_before),
            prefabs: self.prefab_drafts.changed_since(prefabs_before),
            packs: None,
            voices: None,
            moved: moved.iter().map(|(moved, _)| (*moved).clone()).collect(),
            files_called: moved.map_or_else(Vec::new, |(_, called)| called.to_vec()),
            deleted: Vec::new(),
            made: Vec::new(),
        };

        if !difference.is_nothing() {
            self.revision += u64::from(difference.is_of_the_scene());
            self.touched.are(
                difference.entities.keys().chain(difference.strays.keys()),
                self.revision,
            );
            self.changed.touches(
                difference.entities.keys().cloned(),
                self.takes_from_the_game,
            );

            if difference.whole.is_some() {
                self.changed.touches_the_whole(self.takes_from_the_game);
            }

            self.follows_its_drafts(difference.prefabs.keys());
            self.are_called_anew(difference.called.iter().cloned());
            self.did(named, hand, difference);
            self.forgets_what_was_undone();
        }

        said
    }

    pub fn as_one<T, E>(
        &mut self,
        does: impl FnOnce(&mut Self) -> std::result::Result<T, E>,
    ) -> std::result::Result<T, E> {
        self.lets_go();

        let undone = mem::take(&mut self.undone);
        let done_before = self.done.len();

        self.gathers_deeds = true;

        let went = does(self);

        self.gathers_deeds = false;

        if went.is_err() {
            while self.done.len() > done_before {
                self.undo();
            }

            self.undone = undone;

            return went;
        }

        let mut gathered = self.done.split_off(done_before).into_iter();

        let one = gathered.next().map(|first| {
            gathered.fold(first, |mut one, deed| {
                if one.named != deed.named {
                    one.named = SEVERAL_THINGS.into();
                }

                one.is_from_the_game &= deed.is_from_the_game;
                one.goes_on_with(deed.number, deed.into());
                one
            })
        });

        self.undone = undone;

        if let Some(mut one) = one {
            one.hand = None;
            one.leaves_out_what_came_back();

            if !one.changes_nothing() {
                self.done.push_back(one);
                self.forgets_the_first_deeds();
                self.forgets_what_was_undone();
            }
        }

        went
    }

    pub fn last_deed(&self) -> Option<u64> {
        self.done.back().map(|deed| deed.number)
    }

    pub fn how_many_deeds(&self) -> usize {
        self.done.len()
    }

    pub fn calls_the_deeds_since(&mut self, before: usize, name: &str) {
        for deed in self.done.iter_mut().skip(before) {
            deed.named = name.to_owned().into();
        }
    }

    fn forgets_what_was_undone(&mut self) {
        if self.undone.is_empty() {
            return;
        }

        self.undone.clear();

        let (scene, done) = (&self.scene, &self.done);

        self.pictures.forgets_all_but(|file| {
            done.iter().any(|deed| deed.pictures.contains_key(file)) || is_named_in(scene, file)
        });
    }

    fn did(&mut self, named: &'static str, hand: Option<Hand>, difference: Difference) {
        self.deeds += 1;

        let number = self.deeds;
        let goes_on = self
            .done
            .back_mut()
            .filter(|last| hand.is_some() && last.hand == hand && last.named == named);

        if let Some(last) = goes_on {
            last.is_from_the_game &= self.takes_from_the_game;
            last.goes_on_with(number, difference);
        } else {
            let mut deed = Deed {
                number,
                named: named.into(),
                entities: difference.entities,
                strays: difference.strays,
                called: difference.called,
                whole: difference.whole,
                pictures: difference.pictures,
                clips: difference.clips,
                own: difference.own,
                prefabs: difference.prefabs,
                packs: difference.packs,
                voices: difference.voices,
                moved: difference.moved,
                files_called: difference.files_called,
                deleted: difference.deleted,
                made: difference.made,
                bytes_of_pictures: 0,
                is_from_the_game: self.takes_from_the_game,
                hand,
            };

            deed.weighs_its_pictures();
            self.done.push_back(deed);
        }

        self.forgets_the_first_deeds();
    }

    fn forgets_the_first_deeds(&mut self) {
        if self.gathers_deeds {
            return;
        }

        let mut remembered: usize = self.done.iter().map(Deed::size).sum();
        let mut bytes: usize = self.done.iter().map(|deed| deed.bytes_of_pictures).sum();

        while self.done.len() > 1
            && (self.done.len() > MOST_DEEDS
                || remembered > MOST_ENTITIES_REMEMBERED
                || bytes > MOST_BYTES_OF_PICTURES_REMEMBERED)
            && let Some(forgotten) = self.done.pop_front()
        {
            remembered -= forgotten.size();
            bytes -= forgotten.bytes_of_pictures;

            if !forgotten.is_of_the_trash_alone() {
                self.bottom = forgotten.number;
            }
        }
    }

    pub fn lets_go(&mut self) {
        if let Some(last) = self.done.back_mut() {
            last.hand = None;
        }
    }

    fn applies(&mut self, deed: &Deed, after: bool) {
        self.revision += u64::from(
            !deed.entities.is_empty()
                || !deed.strays.is_empty()
                || deed.whole.is_some()
                || !deed.prefabs.is_empty(),
        );
        self.touched.are(
            deed.entities.keys().chain(deed.strays.keys()),
            self.revision,
        );

        for (file, sides) in &deed.pictures {
            self.pictures.becomes(file, &sides[usize::from(after)]);
        }

        for (file, sides) in &deed.clips {
            self.clips.becomes(file, sides[usize::from(after)].clone());
        }

        if !after {
            let back = deed.files_called.iter().rev();
            let back: Vec<[Stands; 2]> = back
                .map(|[before, anew]| [anew.clone(), before.clone()])
                .collect();

            self.files_are_called(&back);
        }

        self.own.goes_to(&deed.own, after);

        for (path, sides) in &deed.prefabs {
            self.prefab_drafts.becomes(path, &sides[usize::from(after)]);
        }

        self.follows_its_drafts(deed.prefabs.keys());

        if after {
            self.files_are_called(&deed.files_called);
        }

        for (id, written) in deed.side(after) {
            match written {
                Some(written) => {
                    self.scene.entities.insert(id.clone(), written.clone());
                }

                None => {
                    self.scene.entities.remove(id);
                }
            }
        }

        self.changed
            .touches(deed.entities.keys().cloned(), deed.is_from_the_game);

        for (id, sides) in &deed.strays {
            match &sides[usize::from(after)] {
                Some(written) => self.scene.strays.insert(id.clone(), written.clone()),
                None => self.scene.strays.remove(id),
            };
        }

        if after {
            self.are_called_anew(deed.called.iter().cloned());
        } else {
            let back = deed.called.iter().rev().cloned();

            self.are_called_anew(back.map(|[before, now]| [now, before]));
        }

        if let Some(whole) = &deed.whole {
            self.scene.whole.clone_from(&whole[usize::from(after)]);
            self.changed.touches_the_whole(deed.is_from_the_game);
        }

        if let Some(packs) = &deed.packs {
            self.packs.clone_from(&packs[usize::from(after)]);
            self.packs_changed = true;
        }

        if let Some(voices) = &deed.voices {
            self.voices.clone_from(&voices[usize::from(after)]);
            self.voices_changed = true;
        }

        if after {
            let moved = deed.moved.iter().cloned().map(Errand::Move);
            let deleted = deed.deleted.iter().cloned().map(Errand::ThrowAway);

            self.errands.extend(moved.chain(deleted));
            self.errands
                .extend(deed.made.iter().cloned().map(Errand::Remake));
        } else {
            let moved = deed.moved.iter().rev().cloned().map(Errand::MoveBack);
            let deleted = deed.deleted.iter().rev().cloned().map(Errand::PutBack);

            self.errands.extend(moved.chain(deleted));
            self.errands
                .extend(deed.made.iter().rev().cloned().map(Errand::Unmake));
        }
    }

    fn follows_its_drafts<'a>(&mut self, paths: impl IntoIterator<Item = &'a PathBuf>) {
        for path in paths {
            let Some(says) = self.prefab_drafts.now(path) else {
                continue;
            };

            self.touched.all = self.revision;

            self.prefabs
                .says_instead(path, says, self.prefab_drafts.is_changed(path));

            let named = self.prefabs.named_at(path);
            let placed = self.scene.entities.iter().filter(|(_, written)| {
                written
                    .from
                    .as_ref()
                    .is_some_and(|from| named.contains(from))
            });

            self.changed
                .touches(placed.map(|(id, _)| id.clone()), false);
        }
    }

    pub fn undo(&mut self) {
        if let Some(mut deed) = self.done.pop_back() {
            deed.hand = None;
            self.applies(&deed, false);
            self.undone.push(deed);
        }
    }

    pub fn takes_back(&mut self, hand: Hand) {
        if self.done.back().is_some_and(|last| last.hand == Some(hand)) {
            self.undo();
            self.forgets_what_was_undone();
        }
    }

    pub fn redo(&mut self) {
        if let Some(deed) = self.undone.pop() {
            self.applies(&deed, true);
            self.done.push_back(deed);
        }
    }

    pub fn save(&mut self) -> Result<()> {
        if self.pictures.is_writing() {
            self.to_save_again = true;

            return Ok(());
        }

        self.begins_saving()
    }

    #[cfg(test)]
    pub fn writes_pictures_with(
        &mut self,
        writer: impl Fn(&Path, &Heights) -> laurus_asset::Result<()> + Send + Sync + 'static,
    ) {
        self.pictures.writes_with(Arc::new(writer));
    }

    pub fn is_saving(&self) -> bool {
        self.pictures.is_writing()
    }

    pub fn finishes_saving(&mut self) -> Option<Result<()>> {
        let pictures = self.pictures.finishes_writing()?;

        let finished = pictures.and_then(|()| {
            if mem::take(&mut self.to_save_again) {
                self.begins_saving()
            } else {
                self.writes_the_scene()
            }
        });

        if finished.is_err() {
            self.to_save_again = false;
            self.goes_back_to_its_path();
        }

        Some(finished)
    }

    fn begins_saving(&mut self) -> Result<()> {
        let scene = &self.scene;
        let elsewhere = self
            .pictures
            .written_elsewhere(|file| is_named_in(scene, file));

        self.follows_its_pictures(elsewhere.iter().map(String::as_str))?;
        self.follows_its_clips()?;
        self.takes_up_its_own_files_written_elsewhere()?;

        if self.prefab_drafts.were_written_elsewhere() {
            self.follows_its_scenes(&self.prefabs.written_again())?;
        }

        let scene = &self.scene;

        for drawn in self.pictures.changed(|file| is_named_in(scene, file)) {
            refuses_what_wants_a_lock(&drawn.path)?;
        }

        self.clips.may_be_written()?;

        for stands in self.own.changed() {
            refuses_what_wants_a_lock(&stands.path)?;
        }

        self.prefab_drafts.may_be_written()?;
        refuses_what_wants_a_lock(&self.path)?;

        if self
            .pictures
            .begins_writing(|file| is_named_in(scene, file))?
        {
            return Ok(());
        }

        self.writes_the_scene()
    }

    fn writes_the_scene(&mut self) -> Result<()> {
        self.clips.write()?;
        self.own.write()?;

        for path in self.prefab_drafts.write(&self.registry)? {
            self.prefabs.was_written(&path);
        }

        self.prefabs
            .save(&self.scene, &self.path, &self.registry)
            .map_err(|source| Error::Saving {
                path: self.path.clone(),
                source: Box::new(source),
            })?;

        self.saved = self.now();
        self.called_since_saved.clear();
        self.as_saved.clone_from(&self.scene);
        self.as_saved_by = self.prefabs.clone();
        self.on_disk = what_is_at(&self.path);
        self.path_before_saving_as = None;

        Ok(())
    }

    fn goes_back_to_its_path(&mut self) {
        if let Some(before) = self.path_before_saving_as.take() {
            self.path = before;
        }
    }

    pub fn follows_its_files(&mut self, files: &BTreeSet<String>) -> Result<bool> {
        let (pictures, files): (BTreeSet<String>, BTreeSet<String>) = files
            .iter()
            .cloned()
            .partition(|file| self.pictures.holds(file));

        let is_of_the_scene = !files.is_empty() || !self.to_follow.is_empty();
        let scene = if is_of_the_scene {
            self.follows_its_scenes(&files)
        } else {
            Ok(false)
        };
        let pictures = self.follows_its_pictures(pictures.iter().map(String::as_str));

        Ok(scene? | pictures?)
    }

    pub fn takes_up_what_was_written_elsewhere(&mut self) -> Result<bool> {
        let files = self.prefabs.written_again();
        let on_disk = what_is_at(&self.path);
        let is_written = on_disk.is_some() && on_disk != self.on_disk;

        if files.is_empty() && self.to_follow.is_empty() && !is_written {
            return Ok(false);
        }

        self.follows_its_scenes(&files)
    }

    fn follows_its_pictures<'a>(
        &mut self,
        files: impl IntoIterator<Item = &'a str>,
    ) -> Result<bool> {
        let is_saved = !self.is_unsaved();
        let mut taken_up = Vec::new();
        let mut went = Ok(());

        for file in files {
            match self.pictures.with_what_was_written_elsewhere(file) {
                Ok(None) => {}
                Ok(Some(becomes)) => taken_up.push((file, becomes)),
                Err(error) => went = Err(error),
            }
        }

        self.edit(TAKES_UP_WHAT_IS_WRITTEN, None, |editing| {
            for (file, becomes) in &taken_up {
                editing.draw(file, becomes);
            }
        });

        if is_saved {
            self.saved = self.now();
        }

        went.map(|()| !taken_up.is_empty())
    }

    pub fn clips_go_along(&mut self, moved: &Moved) {
        self.clips.go_along(moved);
    }

    pub fn follows_its_clips(&mut self) -> Result<()> {
        let is_saved = !self.is_unsaved();
        let (taken_up, went) = self.clips.written_elsewhere();

        if !taken_up.is_empty() {
            self.edit(TAKES_UP_WHAT_IS_WRITTEN, None, |editing| {
                for (file, clip) in taken_up {
                    editing.clip(&file, clip);
                }
            });

            if is_saved {
                self.saved = self.now();
            }
        }

        went
    }

    fn follows_its_scenes(&mut self, files: &BTreeSet<String>) -> Result<bool> {
        let runtime = |source| Error::Runtime {
            source: Box::new(source),
        };
        let on_disk = what_is_at(&self.path);
        let is_written_elsewhere = on_disk.is_some() && on_disk != self.on_disk;

        self.to_follow.extend(files.iter().cloned());

        let merged = self
            .prefab_drafts
            .merged_with_what_was_written_elsewhere(&self.prefabs, &self.registry)?;

        for (path, _) in merged.says() {
            self.to_follow.extend(self.prefabs.named_at(path));
        }

        let mut prefabs = self.prefabs.without(&self.to_follow);

        for (path, says) in merged.says() {
            prefabs.says_instead(path, says, true);
        }

        let mut scene = prefabs
            .unfolded_anew(&self.scene, &self.prefabs, &self.registry)
            .map_err(runtime)?;
        let mut as_saved = prefabs
            .unfolded_anew(&self.as_saved, &self.as_saved_by, &self.registry)
            .map_err(runtime)?;

        if is_written_elsewhere {
            let after = prefabs
                .opened(&self.path, &self.registry)
                .map_err(runtime)?;

            scene = scene.rewritten(&as_saved, &after).scene;
            scene
                .is_a_forest()
                .map_err(|source| runtime(laurus_runtime::Error::Placing { source }))?;
            as_saved = after;
            self.on_disk = on_disk;
        }

        self.to_follow.clear();

        let is_saved = !self.is_unsaved();
        let revision = self.revision;

        self.prefabs = prefabs;
        self.as_saved = as_saved;
        self.as_saved_by = self.prefabs.clone();
        self.remembers_what_was_called_otherwise();
        self.prefab_drafts.holds_what_was_merged(&merged);
        self.touched.all = self.revision + 1;
        self.becomes(TAKES_UP_WHAT_IS_WRITTEN, scene, &Kept::default(), &merged);
        self.follows_its_drafts(&merged.paths());

        if is_saved {
            self.saved = self.now();
        }

        Ok(self.revision != revision)
    }

    fn becomes(
        &mut self,
        named: &'static str,
        scene: Scene,
        Kept {
            pictures,
            clips,
            materials,
            effects,
            shared,
            stories,
            casts,
            rules,
            figures,
            ..
        }: &Kept,
        drafts: &Merged,
    ) {
        self.scene.strays = scene.strays;
        self.edit(named, None, |editing| {
            let gone: Vec<Id> = editing
                .scene
                .entities
                .keys()
                .filter(|id| !scene.entities.contains_key(*id))
                .cloned()
                .collect();

            for id in gone {
                editing.take(&id);
            }

            for (id, written) in scene.entities {
                editing.put(&id, written);
            }

            *editing.whole() = scene.whole;

            for Drawn { file, heights, .. } in pictures {
                editing.draw(file, heights);
            }

            for Reclipped { file, clip, .. } in clips {
                editing.clip(file, clip.clone());
            }

            for Drafted { stands, says } in materials {
                editing.has_a_material_say(&stands.file, says);
            }

            for Drafted { stands, says } in effects {
                editing.has_an_effect_say(&stands.file, says);
            }

            for Drafted { stands, says } in stories {
                editing.has_a_story_say(&stands.file, says);
            }

            for Drafted { stands, says } in casts {
                editing.has_a_cast_say(&stands.file, says);
            }

            for Drafted { stands, says } in shared {
                editing.has_shared_values_say(&stands.file, says);
            }

            for Drafted { stands, says } in rules {
                editing.has_rules_say(&stands.file, says);
            }

            for Drafted { stands, says } in figures {
                editing.has_a_figure_say(&stands.file, says);
            }

            for (path, says) in drafts.says() {
                editing.has_a_prefab_say(path, says);
            }
        });
    }

    pub fn changed_prefabs(&self) -> Vec<Drafted<String>> {
        self.prefab_drafts.changed(&self.registry)
    }

    pub fn changed_clips(&self) -> Vec<Reclipped> {
        self.clips.changed()
    }

    pub fn changed_pictures(&self) -> Vec<Drawn> {
        self.pictures.changed(|file| is_named_in(&self.scene, file))
    }

    pub fn changed_materials(&self) -> Vec<Drafted> {
        self.own.materials.changed()
    }

    pub fn changed_effects(&self) -> Vec<Drafted<EffectFile>> {
        self.own.effects.changed()
    }

    pub fn changed_shared_values(&self) -> Vec<Drafted<SharedFile>> {
        self.own.shared.changed()
    }

    pub fn changed_stories(&self) -> Vec<Drafted<StoryFile>> {
        self.own.stories.changed()
    }

    pub fn changed_rules(&self) -> Vec<Drafted<Rules>> {
        self.own.rules.changed()
    }

    pub fn changed_figures(&self) -> Vec<Drafted<Figure>> {
        self.own.figures.changed()
    }

    pub fn changed_casts(&self) -> Vec<Drafted<CastFile>> {
        self.own.casts.changed()
    }

    pub fn put_into_text(&self) -> impl FnOnce() -> Result<String> + Send + use<> {
        let (path, scene) = (self.path.clone(), self.scene.clone());
        let (prefabs, registry) = (self.prefabs.clone(), self.registry.clone());

        move || {
            prefabs
                .copied(&scene, &registry)
                .map_err(|source| Error::Saving {
                    path,
                    source: Box::new(source),
                })
        }
    }

    pub fn takes_up(&mut self, kept: &Kept) -> Result<()> {
        let drafts = self.prefab_drafts.left(
            kept.prefabs
                .iter()
                .filter(|drafted| self.may_be_written_in(&drafted.stands)),
            &self.prefabs,
            &self.registry,
        )?;

        for (path, says) in drafts.says() {
            self.prefabs.says_instead(path, says, true);
        }

        let scene = self
            .prefabs
            .pasted(&kept.text, &self.registry)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            })?;

        for drawn in &kept.pictures {
            self.pictures.takes_up(drawn)?;
        }

        for reclipped in &kept.clips {
            self.clips.takes_up(reclipped);
        }

        for drafted in &kept.materials {
            self.own.materials.takes_up(drafted)?;
        }

        for drafted in &kept.effects {
            self.own.effects.takes_up(drafted)?;
        }

        for drafted in &kept.shared {
            self.own.shared.takes_up(drafted)?;
        }

        for drafted in &kept.stories {
            self.own.stories.takes_up(drafted)?;
        }

        for drafted in &kept.casts {
            self.own.casts.takes_up(drafted)?;
        }

        for drafted in &kept.rules {
            self.own.rules.takes_up(drafted)?;
        }

        for drafted in &kept.figures {
            self.own.figures.takes_up(drafted)?;
        }

        self.prefab_drafts.takes_up(&drafts);
        self.becomes("take up what was not saved", scene, kept, &drafts);

        if let Some(taken_up) = self.done.back_mut() {
            taken_up.called.clone_from(&kept.called);
        }

        self.are_called_anew(kept.called.iter().cloned());

        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<()> {
        let before = mem::replace(&mut self.path, path.to_owned());

        self.path_before_saving_as.get_or_insert(before);

        let saved = self.save();

        if saved.is_err() {
            self.goes_back_to_its_path();
        }

        saved
    }

    pub fn children(&self) -> BTreeMap<Option<&Id>, Vec<&Id>> {
        self.scene.children()
    }

    pub fn with_all_below(&self, tops: impl IntoIterator<Item = Id>) -> BTreeSet<Id> {
        let children = self.children();
        let mut found = BTreeSet::new();
        let mut reached: Vec<Id> = tops
            .into_iter()
            .filter(|id| self.scene.entities.contains_key(id))
            .collect();

        while let Some(id) = reached.pop() {
            for child in children.get(&Some(&id)).into_iter().flatten() {
                reached.push((*child).clone());
            }

            found.insert(id);
        }

        found
    }

    pub fn standing(&self, id: &Id) -> Standing {
        let mut above = Vec::new();
        let mut next = Some(id);

        while let Some(id) = next {
            let written = self.scene.entities.get(id);

            above.push(written.and_then(Written::part::<Place>));
            next = written.and_then(|written| written.parent.as_ref());
        }

        above
            .into_iter()
            .rev()
            .flatten()
            .fold(Standing::default(), |under, place| under.with(&place))
    }

    pub fn unused(&self, like: &str) -> Option<Id> {
        unused_in(&self.scene, &BTreeSet::new(), like)
    }

    pub fn unused_past(&self, like: &str, reached: &mut Reached) -> Option<Id> {
        unused_past(&self.scene, &BTreeSet::new(), like, reached)
    }

    pub fn add(&mut self, like: &str, written: Written, among: &Among) -> Option<Id> {
        let id = self.unused(like)?;
        let under = written.parent.clone();

        self.edit("add", None, |editing| {
            editing.put(&id, written);
            editing.stands_among(slice::from_ref(&id), under.as_ref(), among);
        });

        Some(id)
    }

    pub fn place_under(
        &mut self,
        file: &str,
        place: &Place,
        under: Option<&Id>,
        among: &Among,
    ) -> Result<Option<Id>> {
        let Some(id) = self.unused(&called_after(file)) else {
            return Ok(None);
        };

        self.places(&id, file, place, under, among)?;

        Ok(Some(id))
    }

    pub fn places(
        &mut self,
        id: &Id,
        file: &str,
        place: &Place,
        under: Option<&Id>,
        among: &Among,
    ) -> Result<()> {
        let placed = self
            .prefabs
            .placing(id, file, place, &self.registry)
            .map_err(|source| Error::Placing {
                file: file.to_owned(),
                source: Box::new(source),
            })?;

        self.edit("place", None, |editing| {
            for (placed, mut written) in placed.entities {
                if placed == *id {
                    written.parent = under.cloned();
                }

                editing.put(&placed, written);
            }

            editing.stands_among(slice::from_ref(id), under, among);
        });

        Ok(())
    }

    pub fn delete(&mut self, tops: &BTreeSet<Id>) {
        let gone = self.with_all_below(tops.iter().cloned());

        self.edit("delete", None, |editing| {
            for id in &gone {
                editing.take(id);
            }
        });
    }

    pub fn outermost(&self, of: &BTreeSet<Id>) -> Vec<Id> {
        of.iter()
            .filter(|id| {
                let mut above = self.parent(id);

                while let Some(parent) = above {
                    if of.contains(parent) {
                        return false;
                    }

                    above = self.parent(parent);
                }

                true
            })
            .cloned()
            .collect()
    }

    pub fn parent(&self, id: &Id) -> Option<&Id> {
        self.scene.entities.get(id)?.parent.as_ref()
    }

    pub fn duplicate(&mut self, tops: &BTreeSet<Id>) -> BTreeSet<Id> {
        let tops = self.outermost(tops);
        let copied = self
            .with_all_below(tops.iter().cloned())
            .into_iter()
            .filter_map(|id| {
                let written = self.scene.entities.get(&id)?.clone();

                Some((id, written))
            })
            .collect();

        self.takes_in("duplicate", &tops, copied)
    }

    pub fn copied(&self, tops: &BTreeSet<Id>) -> Result<String> {
        let tops = self.as_they_stand(self.outermost(tops));
        let mut scene = Scene::default();
        let mut let_go = Vec::new();

        for id in self.with_all_below(tops.iter().cloned()) {
            if let Some(written) = self.scene.entities.get(&id) {
                scene.entities.insert(id, written.clone());
            }
        }

        for id in &tops {
            let stands = Standing::default().place_of(&self.standing(id));

            if let Some(written) = scene.entities.get_mut(id)
                && written.parent.take().is_some()
            {
                let before = written.part::<Place>().unwrap_or_default();

                written.put(&tidied(&before, &stands));
                let_go.push(id.clone());
            }
        }

        stand_alone_in(&mut scene, &let_go);

        self.prefabs
            .copied(&scene, &self.registry)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            })
    }

    pub fn paste(&mut self, text: &str) -> Result<BTreeSet<Id>> {
        self.takes_in_text("paste", text)
    }

    pub fn keeps_what_was_made(&mut self, text: &str) -> Result<BTreeSet<Id>> {
        self.taking_from_the_game(|document| {
            document.takes_in_text("keep what the game made", text)
        })
    }

    fn taking_from_the_game<T>(&mut self, takes: impl FnOnce(&mut Self) -> T) -> T {
        self.takes_from_the_game = true;

        let took = takes(self);

        self.takes_from_the_game = false;

        took
    }

    fn takes_in_text(&mut self, named: &'static str, text: &str) -> Result<BTreeSet<Id>> {
        let scene = self
            .prefabs
            .pasted(text, &self.registry)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            })?;

        let tops: Vec<Id> = scene
            .entities
            .iter()
            .filter(|(id, written)| written.parent.is_none() && !id.is_inside())
            .map(|(id, _)| id.clone())
            .collect();

        Ok(self.takes_in(named, &tops, scene.entities))
    }

    fn takes_in(
        &mut self,
        named: &'static str,
        tops: &[Id],
        entities: BTreeMap<Id, Written>,
    ) -> BTreeSet<Id> {
        let mut called: BTreeMap<Id, Id> = BTreeMap::new();
        let mut taken = BTreeSet::new();
        let mut reached = Reached::default();

        for id in entities.keys() {
            let inside = id
                .around()
                .find_map(|around| id.moved(&around, called.get(&around)?));
            let mut own = || {
                let flat = id.as_str().rsplit('/').next().unwrap_or(id.as_str());

                unused_past(&self.scene, &taken, flat, &mut reached)
            };

            if let Some(new) = inside.or_else(&mut own) {
                taken.insert(new.clone());
                called.insert(id.clone(), new);
            }
        }

        let brought = Scene {
            entities,
            ..Scene::default()
        };
        let sequences = sequences_in_order(&brought, |_| true)
            .into_iter()
            .map(|sequence| {
                sequence
                    .iter()
                    .filter_map(|id| called.get(id).cloned())
                    .collect()
            })
            .collect();

        self.edit(named, None, |editing| {
            for (id, mut written) in brought.entities {
                let Some(new) = called.get(&id) else {
                    continue;
                };

                let order_inside = written.order.as_ref().and_then(|order| {
                    order
                        .around()
                        .find_map(|around| order.moved(&around, called.get(&around)?))
                });

                if order_inside.is_some() {
                    written.order = order_inside;
                }

                if let Some(parent) = &mut written.parent
                    && let Some(new) = called.get(parent)
                {
                    *parent = new.clone();
                }

                editing.put(new, written);
            }

            editing.keeps_in_order(sequences, &taken);
        });

        tops.iter()
            .filter_map(|top| called.get(top).cloned())
            .collect()
    }

    pub fn hang(&mut self, hung: &BTreeSet<Id>, from: Option<&Id>) {
        self.hang_placed(hung, from, &Among::ByItsId, Placed::WhereItStands);
    }

    pub fn would_hang_from_itself(&self, hung: &BTreeSet<Id>, from: Option<&Id>) -> Option<Id> {
        let mut above = from;

        while let Some(parent) = above {
            if hung.contains(parent) {
                return Some(parent.clone());
            }

            above = self.parent(parent);
        }

        None
    }

    pub fn hang_placed(
        &mut self,
        hung: &BTreeSet<Id>,
        from: Option<&Id>,
        among: &Among,
        placed: Placed,
    ) {
        let tops = self.as_they_stand(self.outermost(hung));
        let under = from.map(|from| self.standing(from)).unwrap_or_default();

        let would_hang_from_itself = |id: &Id| {
            let mut above = from;

            while let Some(parent) = above {
                if parent == id {
                    return true;
                }

                above = self.parent(parent);
            }

            false
        };
        let tops: Vec<Id> = tops
            .into_iter()
            .filter(|id| !would_hang_from_itself(id))
            .filter(|id| *among != Among::ByItsId || self.parent(id) != from)
            .collect();
        let moves: Vec<(Id, Place)> = tops
            .iter()
            .filter(|id| self.parent(id) != from)
            .map(|id| (id.clone(), under.place_of(&self.standing(id))))
            .collect();
        let named = if moves.is_empty() {
            PUTS_IN_ORDER
        } else {
            "hang"
        };

        self.edit(named, None, |editing| {
            for (id, place) in &moves {
                if let Some(written) = editing.entity(id) {
                    written.parent = from.cloned();

                    let keeps_where_it_stands = placed == Placed::WhereItStands
                        && (written.parts.contains_key(Place::NAME) || *place != Place::default());

                    if keeps_where_it_stands {
                        written.put(place);
                    }
                }
            }

            if *among == Among::ByItsId {
                editing.hangs_by_its_id(&tops, from);
            } else {
                editing.stands_among(&tops, from, among);
            }
        });
    }

    pub fn stand(&mut self, named: &'static str, hand: Hand, stood: &[Stood]) {
        let placed = stood
            .iter()
            .filter_map(|Stood { id, under, at }| {
                let written = self.scene.entities.get(id)?;
                let before = written.part::<Place>().unwrap_or_default();

                Some((id, tidied(&before, &under.place_of(at))))
            })
            .collect::<Vec<_>>();

        self.edit(named, Some(hand), |editing| {
            for (id, place) in &placed {
                if let Some(written) = editing.entity(id) {
                    written.put(place);
                }
            }
        });
    }

    pub fn takes_hold_of(&self, stood: Stood) -> Option<TakenHold> {
        let written = self
            .scene
            .entities
            .get(&stood.id)?
            .part()
            .unwrap_or_default();

        Some(TakenHold { stood, written })
    }

    pub fn stands_in_the_game(
        &mut self,
        named: &'static str,
        hand: Hand,
        moved: impl IntoIterator<Item = (TakenHold, Standing)>,
    ) {
        let placed: Vec<(Id, Place)> = moved
            .into_iter()
            .map(|(TakenHold { stood, written }, at)| {
                let was = stood.under.place_of(&stood.at);
                let place = with_what_was_moved(&written, &was, &stood.under.place_of(&at));

                (stood.id, place)
            })
            .collect();

        self.edit(named, Some(hand), |editing| {
            for (id, place) in &placed {
                let stands = editing
                    .scene
                    .entities
                    .get(id)
                    .map(|written| written.part::<Place>().unwrap_or_default());

                if stands.is_some_and(|stands| stands != *place)
                    && let Some(written) = editing.entity(id)
                {
                    written.put(place);
                }
            }
        });
    }

    pub fn rename(&mut self, id: &Id, name: &str, hand: Hand) {
        self.edit("rename", Some(hand), |editing| {
            if let Some(written) = editing.entity(id) {
                written.name = (!name.is_empty()).then(|| name.to_owned());
            }
        });
    }

    pub fn take_what_is_called_anew(&mut self) -> Vec<[Id; 2]> {
        mem::take(&mut self.called_anew)
    }

    fn are_called_anew(&mut self, called: impl IntoIterator<Item = [Id; 2]>) {
        for [from, to] in called {
            let is_taken_back = self
                .called_since_saved
                .last()
                .is_some_and(|[before, now]| *before == to && *now == from);

            if is_taken_back {
                self.called_since_saved.pop();
            } else {
                self.called_since_saved.push([from.clone(), to.clone()]);
            }

            self.changed.called_anew.push([from.clone(), to.clone()]);
            self.called_anew.push([from, to]);
        }

        self.remembers_what_was_called_otherwise();
    }

    fn remembers_what_was_called_otherwise(&mut self) {
        let was_there = |id: &Id| self.as_saved.entities.contains_key(id);

        self.scene.called_anew = self
            .as_saved
            .called_anew
            .and_since(&self.called_since_saved, was_there);
    }

    pub fn called_since_it_was_saved(&self) -> &[[Id; 2]] {
        &self.called_since_saved
    }

    pub fn may_be_called(&self, id: &Id, typed: &str) -> std::result::Result<Id, Unfit> {
        calling::may_be_called(&self.scene, &self.registry, id, typed)
    }

    pub fn calls(&mut self, id: &Id, anew: &Id) -> usize {
        let renaming = Calling::of(&self.scene, &self.registry, id, anew)
            .everywhere(vec![[id.clone(), anew.clone()]]);
        let follow = renaming.others_that_follow();

        let called = |held: Id| called_anew(&held, [id, anew]).unwrap_or(held);
        let sequences: Vec<Vec<Id>> =
            sequences_in_order(&self.scene, |held| called_anew(held, [id, anew]).is_some())
                .into_iter()
                .map(|sequence| sequence.into_iter().map(called).collect())
                .collect();
        let moved = sequences
            .iter()
            .flatten()
            .filter(|held| *held == anew || held.is_in(anew))
            .cloned()
            .collect();

        self.edit("give another id", None, |editing| {
            renaming.done(editing);
            editing.keeps_in_order(sequences, &moved);
        });

        follow
    }

    pub fn would_still_say<'a>(
        &self,
        id: &Id,
        anew: &Id,
        asking: impl IntoIterator<Item = &'a Id>,
        texts: &BTreeMap<String, String>,
    ) -> BTreeSet<StillSaid> {
        Calling::of(&self.scene, &self.registry, id, anew).left_in(asking, texts)
    }

    pub fn part_with(&self, part: &str, field: &str, value: &Value) -> Parts {
        self.registry
            .part(part)
            .and_then(|known| known.with(&Default::default(), field, value).ok())
            .map(|table| Parts::from([(part.to_owned(), table)]))
            .unwrap_or_default()
    }

    pub fn put_part(&mut self, ids: &BTreeSet<Id>, part: &str) {
        self.with_parts_of("add a part", ids, |parts| {
            parts.entry(part.to_owned()).or_default();
        });
    }

    pub fn put_parts(&mut self, ids: &BTreeSet<Id>, put: &Parts) {
        self.with_parts_of("add a part", ids, |parts| {
            parts.extend(put.clone());
        });
    }

    pub fn take_part(&mut self, ids: &BTreeSet<Id>, part: &str) {
        self.with_parts_of("remove a part", ids, |parts| {
            parts.remove(part);
        });
    }

    pub fn has_worn(&mut self, ids: &BTreeSet<Id>, slot: Option<&str>, material: &str) {
        self.with_parts_of("wear a material", ids, |parts| {
            let Some(table) = parts.get_mut(Model::NAME) else {
                return;
            };
            let before = table.get(WEARS).and_then(toml::Value::as_str);
            let wears = Wears::read(before.unwrap_or_default()).with(slot, material);

            if wears == Wears::default() {
                table.remove(WEARS);
            } else {
                table.insert(WEARS.to_owned(), wears.written().into());
            }
        });
    }

    pub fn names_among(
        &mut self,
        ids: &BTreeSet<Id>,
        (part, field): (&str, &str),
        (at, files): (usize, &[String]),
    ) {
        self.with_parts_of("name files", ids, |parts| {
            let Some(table) = parts.get_mut(part) else {
                return;
            };
            let before = table.get(field).and_then(toml::Value::as_str);
            let places = [at].into_iter().chain(repeat(usize::MAX));

            let named = places.zip(files).fold(
                AnyOf::read(before.unwrap_or_default()),
                |named, (at, file)| {
                    if at < named.len() || named.len() < MOST_FILES {
                        named.with(at, file)
                    } else {
                        named
                    }
                },
            );

            table.insert(field.to_owned(), named.written().into());
        });
    }

    pub fn leaves_unsaid(&mut self, ids: &BTreeSet<Id>, part: &str, field: &str) {
        self.with_parts_of("leave to the style", ids, |parts| {
            if let Some(table) = parts.get_mut(part) {
                table.remove(field);
            }
        });
    }

    fn with_parts_of(
        &mut self,
        named: &'static str,
        ids: &BTreeSet<Id>,
        with: impl Fn(&mut Parts),
    ) {
        self.edit(named, None, |editing| {
            if ids.is_empty() {
                with(editing.whole());
            }

            for id in ids {
                if let Some(written) = editing.entity(id) {
                    with(&mut written.parts);
                }
            }
        });
    }

    pub fn sets_of_the_scene(
        &mut self,
        named: &'static str,
        part: &str,
        field: &str,
        value: &Value,
    ) {
        let Some(known) = self.registry.part(part).copied() else {
            return;
        };

        self.edit(named, None, |editing| {
            let whole = editing.whole();
            let table = whole.get(part).cloned().unwrap_or_default();

            if let Ok(table) = known.with(&table, field, value) {
                whole.insert(part.to_owned(), table);
            }
        });
    }

    pub fn set(
        &mut self,
        ids: &BTreeSet<Id>,
        part: &str,
        field: &str,
        value: &Value,
        hand: Option<Hand>,
    ) {
        let registry = &self.registry;

        let set = |parts: &mut Parts| {
            if let Some(known) = registry.part(part)
                && let Some(table) = parts.get(part)
                && let Ok(table) = known.with(table, field, value)
            {
                parts.insert(part.to_owned(), table);
            }
        };
        let mut scene = mem::take(&mut self.scene);
        let mut before = BTreeMap::new();
        let mut whole_before = None;

        if ids.is_empty() {
            whole_before = Some(scene.whole.clone());
            set(&mut scene.whole);
        }

        for id in ids {
            if let Some(written) = scene.entities.get_mut(id) {
                before.insert(id.clone(), Some(written.clone()));
                set(&mut written.parts);
            }
        }

        self.scene = scene;
        self.edit("change", hand, |editing| {
            editing.before = before;
            editing.whole_before = whole_before;
        });
    }
}

fn changed_since(before: BTreeMap<Id, Option<Written>>, now: &BTreeMap<Id, Written>) -> Entities {
    before
        .into_iter()
        .filter_map(|(id, before)| {
            let after = now.get(&id).cloned();

            (before != after).then_some((id, [before, after]))
        })
        .collect()
}

fn is_named_in(scene: &Scene, file: &str) -> bool {
    let names_it = |written: &Written| {
        written
            .parts
            .values()
            .flat_map(|table| table.values())
            .any(|value| value.as_str() == Some(file))
    };

    scene.entities.values().any(names_it)
}

fn what_is_at(path: &Path) -> Option<u64> {
    let mut hasher = DefaultHasher::new();

    files::read(path).ok()?.hash(&mut hasher);

    Some(hasher.finish())
}

fn tidied_metres(before: f64, after: f64) -> f64 {
    if (before - after).abs() * WRITTEN_A_METRE < 1.0 {
        before
    } else {
        (after * WRITTEN_A_METRE).round() / WRITTEN_A_METRE
    }
}

fn tidied_degrees(before: f32, after: f32) -> f32 {
    let turned = (after - before + 180.0).rem_euclid(360.0) - 180.0;

    if f64::from(turned.abs()) * WRITTEN_A_DEGREE < 1.0 {
        before
    } else {
        ((f64::from(after) * WRITTEN_A_DEGREE).round() / WRITTEN_A_DEGREE) as f32
    }
}

fn tidied_scale(before: f32, after: f32) -> f32 {
    if (before - after).abs() < before.abs() * 1e-5 {
        return before;
    }

    let digits = DIGITS_OF_A_SCALE - 1 - after.abs().log10().floor() as i32;
    let step = 10.0_f64.powi(digits);

    ((f64::from(after) * step).round() / step) as f32
}

pub fn tidied(before: &Place, after: &Place) -> Place {
    let [x, y, z] = [0, 1, 2].map(|axis| tidied_metres(before.at[axis], after.at[axis]));

    Place {
        at: [x, y, z],
        bearing: tidied_degrees(before.bearing, after.bearing),
        pitch: tidied_degrees(before.pitch, after.pitch),
        roll: tidied_degrees(before.roll, after.roll),
        scale: tidied_scale(before.scale, after.scale),
    }
}

fn with_what_was_moved(written: &Place, was: &Place, is: &Place) -> Place {
    let moved = tidied(was, is);
    let becomes = tidied(written, is);

    Place {
        at: if moved.at == was.at {
            written.at
        } else {
            becomes.at
        },
        bearing: if moved.bearing == was.bearing {
            written.bearing
        } else {
            becomes.bearing
        },
        pitch: if moved.pitch == was.pitch {
            written.pitch
        } else {
            becomes.pitch
        },
        roll: if moved.roll == was.roll {
            written.roll
        } else {
            becomes.roll
        },
        scale: if moved.scale == was.scale {
            written.scale
        } else {
            becomes.scale
        },
    }
}

pub fn called_after(file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();

    let mut called = String::with_capacity(stem.len());

    for letter in stem.chars() {
        let letter = letter.to_ascii_lowercase();

        if letter.is_ascii_lowercase() || letter.is_ascii_digit() {
            called.push(letter);
        } else if !called.is_empty() && !called.ends_with('-') {
            called.push('-');
        }
    }

    let called = called.trim_matches('-');

    if called.is_empty() {
        "entity".to_owned()
    } else {
        called.to_owned()
    }
}

fn unused_in(scene: &Scene, taken: &BTreeSet<Id>, like: &str) -> Option<Id> {
    unused_past(scene, taken, like, &mut Reached::default())
}

fn unused_past(
    scene: &Scene,
    taken: &BTreeSet<Id>,
    like: &str,
    Reached(reached): &mut Reached,
) -> Option<Id> {
    let stem = match like.rsplit_once('-') {
        Some((stem, turn)) if !stem.is_empty() && turn.parse::<u32>().is_ok() => stem,
        _ => like,
    };
    let is_free = |id: &Id| !scene.entities.contains_key(id) && !taken.contains(id);

    if let Some(id) = Id::new(like).filter(is_free) {
        return Some(id);
    }

    if let Some(id) = Id::new(stem).filter(is_free) {
        return Some(id);
    }

    let from = reached.get(stem).copied().unwrap_or(FIRST_TURN);
    let (turn, id) = (from..=u32::MAX)
        .map_while(|turn| Some((turn, Id::new(&format!("{stem}-{turn}"))?)))
        .find(|(_, id)| is_free(id))?;

    reached.insert(stem.to_owned(), turn);

    Some(id)
}

#[cfg(test)]
mod tests;
