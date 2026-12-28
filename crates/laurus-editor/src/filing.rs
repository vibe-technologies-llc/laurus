use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs, io,
    path::{Component, Path, PathBuf},
};

use laurus_asset::{BROUGHT, Rules, files, write_whole};
use laurus_runtime::{
    ClipSayings, FieldOfAFile, Lane, NamedPart, Roots, Said, Spelt, brought_in_by, files_named_in,
    is_made_over_a_game, names_a_file, read_a_made_clip,
};
use laurus_scene::{
    AnyOf, Began, CastFile, EffectFile, Id, Key, Keyed, Keys, MadeClip, Part, Parts, Registry,
    Scene, StoryFile, Wears, altered_by, folder_of_the_clips_of, may_name_a_clip,
    name_of_a_made_clip,
};
use toml::{Table, Value};

use crate::{
    document::{Document, Drafted, Moved, OwnFile, Reclipped, Stands, called_after},
    dragging::Refused,
    error::{Error, Result},
    figuring::is_a_figure,
    files::{Kind, relative},
    over_a_game::{is_a_folder_there, is_of_the_game_alone, is_there, writes_text},
    respelling::{anew_value, may_say, respelt_in_text},
};

const MOST_BYTES_LOOKED_THROUGH: u64 = 8 << 20;
const MOST_TURNS: u32 = 1000;
pub const PROJECT: &str = "project.toml";
const PREFABS: &str = "scenes";
const MATERIALS: &str = "materials";
const EFFECTS: &str = "effects";
const MODELS: &str = "models";
const STORIES: &str = "stories";
const WEARS: &str = "wears";
const FILE: &str = "file";
const A_LINE_ENDS_IN_A_SCRIPT: &str = "\\n";
const TOML: &str = "toml";
const SLANG: &str = "slang";
const PNG: &str = "png";
const GLB: &str = "glb";
const FIGURE: &str = "figure";
pub const BETWEEN_CLIPS: char = ',';
const KEYS: &str = "keys";
const SETS: &str = "sets";

#[derive(Clone, Debug)]
pub struct Shelves {
    pub beside: PathBuf,
    pub project: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Regions {
    pub folder: PathBuf,
    within: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Moving {
    pub moved: Moved,
    pub names: BTreeMap<String, String>,
    pub materials: Vec<Drafted>,
    pub effects: Vec<Drafted<EffectFile>>,
    pub stories: Vec<Drafted<StoryFile>>,
    pub casts: Vec<Drafted<CastFile>>,
    pub called: Vec<[Stands; 2]>,
    pub respelled: Vec<Respelled>,
    pub clips: Vec<Reclipped>,
    pub texts: Vec<Rewritten>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    NoFile,
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewritten {
    pub path: PathBuf,
    pub was: Held,
    pub is: Held,
}

impl Rewritten {
    pub fn reversed(&self) -> Self {
        Self {
            path: self.path.clone(),
            was: self.is.clone(),
            is: self.was.clone(),
        }
    }

    pub fn still_holds_what_it_did(&self) -> bool {
        match &self.was {
            Held::NoFile => !is_there(&self.path),
            Held::Text(was) => text_of(&self.path).is_some_and(|held| held == *was),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Respelled {
    pub entity: Id,
    pub part: String,
    pub field: String,
    pub value: String,
}

pub struct Naming {
    pub others: Vec<PathBuf>,
    pub materials: Vec<Stands>,
    pub effects: Vec<Stands>,
    pub stories: Vec<Stands>,
    pub casts: Vec<Stands>,
    pub clips: Vec<Stands>,
    pub texts: Vec<PathBuf>,
    pub unsaved: BTreeMap<PathBuf, String>,
    pub roots: Roots,
}

fn tidied(path: &Path) -> PathBuf {
    let mut tidy = PathBuf::new();

    for part in path.components() {
        match part {
            Component::CurDir => {}

            Component::ParentDir => {
                tidy.pop();
            }

            part => tidy.push(part),
        }
    }

    tidy
}

pub fn with_the_clips_beside([from, to]: &Moved) -> Vec<Moved> {
    let clips_of = |model: &Path| {
        let name = model.file_name()?.to_str()?;

        Some(model.with_file_name(folder_of_the_clips_of(name)))
    };
    let whole = [from.clone(), to.clone()];

    let clips = [from, to]
        .iter()
        .all(|model| Kind::of(model) == Some(Kind::Model))
        .then(|| Some([clips_of(from)?, clips_of(to)?]))
        .flatten();

    [whole].into_iter().chain(clips).collect()
}

fn absolute(path: &Path) -> PathBuf {
    tidied(&std::path::absolute(path).unwrap_or_default())
}

fn is_a_file_after(path: &Path, [from, to]: &Moved) -> bool {
    match moved_to(path, &[to.clone(), from.clone()]) {
        Some(before) => files::is_file(&before),
        None => !path.starts_with(from) && files::is_file(path),
    }
}

fn moved_to(path: &Path, [from, to]: &Moved) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;

    Some(if rest.as_os_str().is_empty() {
        to.clone()
    } else {
        to.join(rest)
    })
}

pub fn respell_a_clip(
    folder: &Path,
    document: &Document,
    said: ClipSayings,
    names: [&str; 2],
) -> std::result::Result<Vec<Respelled>, Refused> {
    let opened = relative(&absolute(folder), &absolute(document.path()));

    means_one_clip_each(&said)?;

    said.said
        .into_iter()
        .map(|said| respelled_in_the_document(said, opened.as_ref(), names))
        .collect()
}

fn means_one_clip_each(said: &ClipSayings) -> std::result::Result<(), Refused> {
    match said
        .said
        .iter()
        .find(|one| said.of_another_too.contains(one))
    {
        Some(shared) => Err(Refused::NamedBy(shared.file.clone())),
        None => Ok(()),
    }
}

fn respelled_in_the_document(
    said: Said,
    opened: Option<&String>,
    names: [&str; 2],
) -> std::result::Result<Respelled, Refused> {
    let entity = said
        .entity
        .clone()
        .filter(|_| Some(&said.file) == opened)
        .ok_or_else(|| Refused::NamedBy(said.file.clone()))?;

    Ok(Respelled {
        entity,
        value: anew_value(&said, names),
        part: said.part,
        field: said.field,
    })
}

fn quoted_in(text: &str) -> Vec<&str> {
    let mut quoted = Vec::new();
    let mut opened = None;
    let mut escaped = false;

    for (at, letter) in text.char_indices() {
        match (opened, letter) {
            (Some(_), _) if escaped => escaped = false,
            (Some(_), '\\') => escaped = true,

            (Some(from), '"') => {
                quoted.push(&text[from..at]);
                opened = None;
            }

            (Some(_), '\n') => opened = None,
            (None, '"') => opened = Some(at + 1),
            _ => {}
        }
    }

    quoted
}

fn free_in(folder: &Path, stem: String, extension: &str) -> std::result::Result<PathBuf, Refused> {
    (1..=MOST_TURNS)
        .map(|turn| match turn {
            1 => folder.join(format!("{stem}.{extension}")),
            _ => folder.join(format!("{stem}-{turn}.{extension}")),
        })
        .find(|path| !is_there(path))
        .ok_or(Refused::NameIsTaken(stem))
}

pub fn free_beside(folder: &Path, named: &str) -> std::result::Result<PathBuf, Refused> {
    let (stem, extension) = named.rsplit_once('.').unwrap_or((named, TOML));

    free_in(folder, stem.to_owned(), extension)
}

fn named_a_line_each_in(table: &Table) -> Vec<String> {
    table
        .iter()
        .flat_map(|(key, value)| match value {
            Value::Table(within) if key == Lane::NAME => {
                let lane = Parts::from([(key.clone(), within.clone())]);

                files_named_in(&lane)
                    .map(|named| named.file)
                    .chain(named_a_line_each_in(within))
                    .collect()
            }

            Value::Table(within) => named_a_line_each_in(within),

            Value::String(text) if key == WEARS => {
                Wears::read(text).files().map(str::to_owned).collect()
            }

            Value::String(text) if key == FILE => {
                AnyOf::read(text).each().map(str::to_owned).collect()
            }

            _ => Vec::new(),
        })
        .collect()
}

fn named_anew_in_a_field(
    field: &str,
    spelt: Option<Spelt>,
    text: &str,
    anew: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let spelt = spelt.unwrap_or(match field {
        WEARS => Spelt::BySlot,
        FILE => Spelt::OneALine,
        _ => Spelt::Alone,
    });

    match spelt {
        Spelt::Alone => anew(text),
        Spelt::OneALine => AnyOf::read(text).renamed(anew).map(|files| files.written()),
        Spelt::BySlot => Wears::read(text).renamed(anew).map(|wears| wears.written()),
    }
}

pub fn replaces_in(parts: &mut Parts, anew: &impl Fn(&str) -> Option<String>) -> usize {
    let mut fields = 0;

    for (part, table) in parts {
        let keyed = (part == Lane::NAME).then(|| set_by(table)).flatten();

        for (field, value) in table.iter_mut() {
            let Some(text) = value.as_str() else {
                continue;
            };

            let renamed = match keyed.filter(|_| field == KEYS) {
                Some(of) => keys_anew(of, text, anew),

                None => {
                    let spelt = names_a_file(part, field).map(|of| of.spelt);

                    named_anew_in_a_field(field, spelt, text, anew)
                }
            };

            if let Some(renamed) = renamed {
                *value = renamed.into();
                fields += 1;
            }
        }
    }

    fields
}

fn set_by(lane: &Table) -> Option<FieldOfAFile> {
    let (part, field) = lane.get(SETS)?.as_str()?.split_once('.')?;

    names_a_file(part, field)
}

fn keys_anew(
    of: FieldOfAFile,
    text: &str,
    anew: &impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let mut keys = Keys::read(text).ok()?;

    let renamed: Vec<Key> = keys
        .iter()
        .filter_map(|key| {
            let Keyed::Text(file) = &key.is else {
                return None;
            };
            let file = named_anew_in_a_field(of.field, Some(of.spelt), file, anew)?;

            Some(Key {
                at: key.at,
                is: Keyed::Text(file.into()),
                goes: key.goes,
            })
        })
        .collect();

    if renamed.is_empty() {
        return None;
    }

    for key in renamed {
        keys.put(key);
    }

    Some(keys.written())
}

impl Shelves {
    pub fn of(document: &Document, project: &Path) -> Self {
        let beside = document.path().parent().unwrap_or(Path::new("."));

        Self {
            beside: absolute(beside),
            project: absolute(project),
        }
    }

    fn found(&self, name: &str, beside: &Path) -> Option<(PathBuf, bool)> {
        [(beside, true), (&self.project, false)]
            .into_iter()
            .map(|(root, is_beside)| (tidied(&root.join(name)), is_beside))
            .find(|(path, _)| is_there(path))
    }

    pub fn path_of(&self, name: &str) -> Option<PathBuf> {
        self.found(name, &self.beside).map(|(path, _)| path)
    }

    pub fn instead(&self, text: &str, file: &str, by: &str) -> Option<String> {
        let may_be_it = Path::new(text).file_name() == Path::new(file).file_name();

        if text.contains('\n') || !may_be_it {
            return None;
        }

        let held = self.found(text, &self.beside);
        let is_it = text == file
            || held
                .as_ref()
                .is_some_and(|(path, _)| self.path_of(file).as_ref() == Some(path));

        if !is_it {
            return None;
        }

        let is_beside = held.is_none_or(|(_, is_beside)| is_beside);
        let anew = self
            .path_of(by)
            .and_then(|path| self.name_of(&path, is_beside));

        Some(anew.unwrap_or_else(|| by.to_owned()))
    }

    pub fn folder(&self, name: Option<&str>) -> std::result::Result<PathBuf, Refused> {
        let Some(name) = name else {
            return Ok(self.project.clone());
        };

        self.found(name, &self.beside)
            .map(|(path, _)| path)
            .filter(|path| is_a_folder_there(path) && path.starts_with(&self.project))
            .ok_or_else(|| Refused::NotInTheProject(name.to_owned()))
    }

    fn name_of(&self, path: &Path, beside: bool) -> Option<String> {
        let root = if beside && path.starts_with(&self.beside) {
            &self.beside
        } else {
            &self.project
        };

        relative(root, path)
    }

    pub fn moving(
        &self,
        name: &str,
        into: Option<&str>,
        document: &Document,
        by: &Naming,
    ) -> std::result::Result<Moving, Refused> {
        let not_here = || Refused::NotInTheProject(name.to_owned());
        let (from, _) = self.found(name, &self.beside).ok_or_else(not_here)?;

        if is_of_the_game_alone(&from) {
            return Err(Refused::OfTheGame(name.to_owned()));
        }

        if is_made_over_a_game(&from) && altered_by(name).is_some() {
            return Err(Refused::ChangesStayWithTheirFile);
        }

        let about = fs::symlink_metadata(&from).map_err(|_| not_here())?;

        if !from.starts_with(&self.project) || from == self.project || about.is_symlink() {
            return Err(not_here());
        }

        if from.is_file() && is_a_figure(name) {
            return Err(Refused::LeavesItsPictures);
        }

        let folder = self.folder(into)?;
        let to = folder.join(from.file_name().ok_or_else(not_here)?);

        if to == from {
            return Err(Refused::AlreadyThere);
        }

        if from.is_file() && name_of_a_made_clip(&from).is_some() {
            return Err(Refused::ClipsStayWithTheirModel);
        }

        if folder.starts_with(&from) {
            return Err(Refused::IntoItsOwnFolder);
        }

        if is_there(&to) {
            return Err(Refused::NameIsTaken(
                relative(&self.project, &to).unwrap_or_default(),
            ));
        }

        let moved = [from, to];
        let opened = tidied(&std::path::absolute(document.path()).unwrap_or_default());

        if opened.starts_with(&moved[0]) {
            return Err(Refused::IsOpen);
        }

        if let Some(unsaved) = by
            .unsaved
            .keys()
            .map(|path| absolute(path))
            .find(|path| path.starts_with(&moved[0]))
        {
            return Err(Refused::HasChangesNotSaved(
                self.name_in_the_project(&unsaved),
            ));
        }

        let written_in = document.changed_prefabs();

        if written_in
            .iter()
            .any(|drafted| drafted.stands.path.starts_with(&moved[0]))
        {
            return Err(Refused::PlacedHere);
        }

        for Drafted { stands, says } in &written_in {
            self.is_not_named_by(&stands.path, says, &moved)?;
        }

        let scene = document.scene();
        let written = scene.entities.values();

        for placed in written
            .clone()
            .filter_map(|written| written.from.as_deref())
        {
            if self.renamed(placed, &self.beside, &moved).is_some() {
                return Err(Refused::PlacedHere);
            }
        }

        let go_along = with_the_clips_beside(&moved);

        if let Some([_, to]) = go_along
            .iter()
            .skip(1)
            .find(|[from, to]| from.is_dir() && is_there(to))
        {
            return Err(Refused::NameIsTaken(
                relative(&self.project, to).unwrap_or_default(),
            ));
        }

        for clip in document.changed_clips() {
            let path = tidied(&std::path::absolute(&clip.path).unwrap_or(clip.path));

            if go_along.iter().any(|[from, _]| path.starts_with(from)) {
                return Err(Refused::ClipsAreChanged);
            }
        }

        let clips = self.clips_taking_from_what_moves(document, &by.clips, &go_along)?;

        for drawn in document.changed_pictures() {
            if self.renamed(&drawn.file, &self.beside, &moved).is_some() {
                return Err(Refused::DrawnHere);
            }
        }

        let names = RefCell::new(BTreeMap::new());
        let anew = |text: &str| {
            let renamed = self.renamed(text, &self.beside, &moved)?;

            names.borrow_mut().insert(text.to_owned(), renamed.clone());

            Some(renamed)
        };

        for parts in written.map(|written| &written.parts).chain([&scene.whole]) {
            replaces_in(&mut parts.clone(), &anew);
        }

        let names = names.into_inner();

        let materials = self.naming(
            (&by.materials, &moved),
            |file| document.material(file),
            |material, anew| material.renamed(anew),
        )?;
        let effects = self.naming(
            (&by.effects, &moved),
            |file| document.effect(file),
            |effect, anew| effect.renamed(anew),
        )?;
        let stories = self.naming(
            (&by.stories, &moved),
            |file| document.story(file),
            |story, anew| story.renamed(anew),
        )?;
        let casts = self.naming(
            (&by.casts, &moved),
            |file| document.cast(file),
            |cast, anew| cast.renamed(anew),
        )?;

        let called = document
            .materials()
            .chain(document.effects())
            .chain(document.stories())
            .chain(document.casts())
            .chain(document.figures())
            .chain(materials.iter().map(|drafted| drafted.stands.clone()))
            .chain(effects.iter().map(|drafted| drafted.stands.clone()))
            .chain(stories.iter().map(|drafted| drafted.stands.clone()))
            .chain(casts.iter().map(|drafted| drafted.stands.clone()))
            .filter_map(|stands| {
                let path = moved_to(&stands.path, &moved)?;
                let is_beside = self.beside.join(&stands.file) == stands.path;

                let file = self.name_of(&path, is_beside)?;

                Some((stands.file.clone(), [stands, Stands { file, path }]))
            })
            .collect::<BTreeMap<_, _>>()
            .into_values()
            .collect();

        let mut texts = self.texts_named_anew(by, &moved)?;

        texts.extend(self.rules_named_anew(document, &moved)?);

        let project_file = self.project.join(PROJECT);

        for other in by.others.iter().chain([&project_file]) {
            let other = tidied(other);

            if other == opened || !other.starts_with(&self.project) {
                continue;
            }

            if let Some(text) = text_of(&other) {
                self.is_not_named_by(&other, &text, &moved)?;
            }
        }

        Ok(Moving {
            moved,
            names,
            materials,
            effects,
            stories,
            casts,
            called,
            respelled: Vec::new(),
            clips,
            texts,
        })
    }

    fn clips_taking_from_what_moves(
        &self,
        document: &Document,
        clips: &[Stands],
        go_along: &[Moved],
    ) -> std::result::Result<Vec<Reclipped>, Refused> {
        let anew = |file: &str| {
            go_along
                .iter()
                .find_map(|moved| self.renamed(file, &self.beside, moved))
        };
        let taken_anew = |clip: &MadeClip| {
            let file = &clip.taken()?.file;

            anew(file).filter(|_| !file.is_empty())
        };

        if document
            .changed_clips()
            .iter()
            .filter_map(|changed| changed.clip.as_deref())
            .any(|clip| taken_anew(clip).is_some())
        {
            return Err(Refused::ClipsAreChanged);
        }

        let mut rewritten = Vec::new();

        for stands in clips
            .iter()
            .filter(|stands| stands.path.starts_with(&self.project))
        {
            let Ok(mut clip) = read_a_made_clip(&stands.path) else {
                if let Some(text) = text_of(&stands.path) {
                    for moved in go_along {
                        self.is_not_named_by(&stands.path, &text, moved)?;
                    }
                }

                continue;
            };
            let Some(file_anew) = taken_anew(&clip) else {
                continue;
            };

            if let Began::Clip(taken) = &mut clip.origin {
                taken.file = file_anew;
            }

            let path = go_along
                .iter()
                .find_map(|moved| moved_to(&stands.path, moved))
                .unwrap_or_else(|| stands.path.clone());
            let is_beside = self.beside.join(&stands.file) == stands.path;

            if let Some(file) = self.name_of(&path, is_beside) {
                rewritten.push(Reclipped {
                    file,
                    path,
                    clip: Some(clip.into()),
                });
            }
        }

        Ok(rewritten)
    }

    pub fn naming_a_part(
        &self,
        document: &Document,
        said: Vec<Said>,
        (part, anew): (NamedPart<'_>, &str),
    ) -> std::result::Result<Vec<Respelled>, Refused> {
        let opened = tidied(&std::path::absolute(document.path()).unwrap_or_default());
        let opened = relative(&self.project, &opened);

        said.into_iter()
            .map(|said| {
                let named_elsewhere = || Refused::NamedBy(said.file.clone());
                let entity = said
                    .entity
                    .clone()
                    .filter(|_| Some(&said.file) == opened.as_ref())
                    .ok_or_else(named_elsewhere)?;
                let value = part
                    .called_anew((&said.part, &said.field), &said.is, anew)
                    .ok_or_else(named_elsewhere)?;

                Ok(Respelled {
                    entity,
                    value,
                    part: said.part,
                    field: said.field,
                })
            })
            .collect()
    }

    pub fn renaming_a_clip(
        &self,
        name: &str,
        anew: &str,
        (document, unsaved): (&Document, &BTreeMap<PathBuf, String>),
        said: impl FnOnce(&Path, &str) -> Result<ClipSayings>,
    ) -> std::result::Result<Moving, Refused> {
        let not_here = || Refused::NotInTheProject(name.to_owned());
        let (from, _) = self.found(name, &self.beside).ok_or_else(not_here)?;

        if is_of_the_game_alone(&from) {
            return Err(Refused::OfTheGame(name.to_owned()));
        }

        let was = name_of_a_made_clip(&from)
            .filter(|_| from.starts_with(&self.project) && from.is_file())
            .ok_or_else(not_here)?
            .to_owned();

        if !may_name_a_clip(anew) {
            return Err(Refused::NoFileCalledThat(anew.to_owned()));
        }

        let to = from.with_file_name(format!("{anew}.{TOML}"));

        if to == from {
            return Err(Refused::AlreadyThere);
        }

        if is_there(&to) {
            return Err(Refused::NameIsTaken(
                relative(&self.project, &to).unwrap_or_default(),
            ));
        }

        let is_changed = document.changed_clips().iter().any(|clip| {
            let path =
                tidied(&std::path::absolute(&clip.path).unwrap_or_else(|_| clip.path.clone()));

            path == from || path == to
        });

        if is_changed {
            return Err(Refused::ClipsAreChanged);
        }

        let said = said(&from, &was).map_err(|_| not_here())?;

        means_one_clip_each(&said)?;

        let opened = relative(&self.project, &absolute(document.path()));
        let (in_the_document, elsewhere): (Vec<_>, Vec<_>) = said
            .said
            .into_iter()
            .partition(|said| Some(&said.file) == opened.as_ref());

        let respelled = in_the_document
            .into_iter()
            .map(|said| respelled_in_the_document(said, opened.as_ref(), [&was, anew]))
            .collect::<std::result::Result<_, _>>()?;
        let texts = self.clips_respelt_elsewhere(document, unsaved, &elsewhere, [&was, anew])?;

        Ok(Moving {
            moved: [from, to],
            names: BTreeMap::new(),
            materials: Vec::new(),
            effects: Vec::new(),
            stories: Vec::new(),
            casts: Vec::new(),
            called: Vec::new(),
            respelled,
            clips: Vec::new(),
            texts,
        })
    }

    fn clips_respelt_elsewhere(
        &self,
        document: &Document,
        unsaved: &BTreeMap<PathBuf, String>,
        said: &[Said],
        [was, anew]: [&str; 2],
    ) -> std::result::Result<Vec<Rewritten>, Refused> {
        let not_saved = |path: &Path| Refused::HasChangesNotSaved(self.name_in_the_project(path));
        let changed: Vec<(PathBuf, String)> = document
            .changed_prefabs()
            .into_iter()
            .map(|drafted| (absolute(&drafted.stands.path), drafted.says))
            .collect();

        for (path, says) in &changed {
            if may_say_the_clip(says, document.registry(), was) {
                return Err(not_saved(path));
            }
        }

        let mut by_file: BTreeMap<&str, Vec<&Said>> = BTreeMap::new();

        for one in said {
            by_file.entry(&one.file).or_default().push(one);
        }

        by_file
            .into_iter()
            .map(|(file, said)| {
                let path = absolute(&self.project.join(file));
                let named_by = || Refused::NamedBy(file.to_owned());

                if is_of_the_game_alone(&path) {
                    return Err(Refused::OfTheGame(file.to_owned()));
                }

                let is_open = unsaved.keys().any(|open| absolute(open) == path);
                let is_drafted = changed.iter().any(|(drafted, _)| *drafted == path);

                if is_open || is_drafted {
                    return Err(not_saved(&path));
                }

                let was_written = text_of(&path).ok_or_else(named_by)?;
                let is_written =
                    respelt_in_text(&was_written, document.registry(), &said, [was, anew])
                        .ok_or_else(named_by)?;

                Ok(Rewritten {
                    path,
                    was: Held::Text(was_written),
                    is: Held::Text(is_written),
                })
            })
            .collect()
    }

    fn texts_named_anew(
        &self,
        by: &Naming,
        moved: &Moved,
    ) -> std::result::Result<Vec<Rewritten>, Refused> {
        let unsaved: BTreeMap<PathBuf, &str> = by
            .unsaved
            .iter()
            .map(|(path, text)| (absolute(path), text.as_str()))
            .collect();

        let mut paths: BTreeSet<PathBuf> = by.texts.iter().map(|path| absolute(path)).collect();

        paths.extend(
            unsaved
                .keys()
                .filter(|path| Kind::of(path) == Some(Kind::Shader))
                .cloned(),
        );

        let mut rewritten = Vec::new();

        for path in paths {
            if !path.starts_with(&self.project) {
                continue;
            }

            let path_anew = moved_to(&path, moved).unwrap_or_else(|| path.clone());
            let held_unsaved = unsaved.get(&path).copied();

            if let Some(was) = text_of(&path) {
                let is = self.named_anew_in_a_text(&was, [&path, &path_anew], &by.roots, moved)?;

                if is != was {
                    if held_unsaved.is_some() {
                        return Err(Refused::HasChangesNotSaved(self.name_in_the_project(&path)));
                    }

                    rewritten.push(Rewritten {
                        path: path_anew.clone(),
                        was: Held::Text(was),
                        is: Held::Text(is),
                    });
                }
            }

            if let Some(tab_text) = held_unsaved {
                let is =
                    self.named_anew_in_a_text(tab_text, [&path, &path_anew], &by.roots, moved)?;

                if is != tab_text {
                    return Err(Refused::HasChangesNotSaved(self.name_in_the_project(&path)));
                }
            }
        }

        Ok(rewritten)
    }

    pub(crate) fn rules_named_anew(
        &self,
        document: &Document,
        moved: &Moved,
    ) -> std::result::Result<Vec<Rewritten>, Refused> {
        let [from, to] = moved;
        let is_a_folder = from.is_dir();

        let changed_rules: Vec<(PathBuf, Rules)> = document
            .changed_rules()
            .into_iter()
            .map(|drafted| (absolute(&drafted.stands.path), drafted.says))
            .collect();

        for (path, rules) in &changed_rules {
            let touches = path.starts_with(from)
                || path
                    .parent()
                    .and_then(|folder| relative(folder, from))
                    .is_some_and(|from_rel| rules.touches(&from_rel, is_a_folder));

            if touches {
                return Err(Refused::HasChangesNotSaved(self.name_in_the_project(path)));
            }
        }

        if from.file_name() == Some(OsStr::new(BROUGHT)) {
            return Ok(Vec::new());
        }

        let Some(from_folder) = from.parent() else {
            return Ok(Vec::new());
        };
        let Some(to_folder) = to.parent() else {
            return Ok(Vec::new());
        };
        let Some(to_in_dest) = relative(to_folder, to) else {
            return Ok(Vec::new());
        };

        let mut ancestors: Vec<&Path> = from_folder
            .ancestors()
            .take_while(|folder| folder.starts_with(&self.project))
            .collect();

        ancestors.reverse();

        let dest_path = to_folder.join(BROUGHT);
        let mut entries: BTreeMap<PathBuf, RulesEntry> = BTreeMap::new();
        let mut dest_is_unreadable = false;

        for folder in ancestors {
            let Some(from_rel) = relative(folder, from) else {
                continue;
            };
            let source_path = folder.join(BROUGHT);

            if to.starts_with(folder) {
                let Some(to_rel) = relative(folder, to) else {
                    continue;
                };

                if let Some(entry) = load_rules(&mut entries, &source_path, false)
                    && entry.rules.names_anew(&from_rel, &to_rel, is_a_folder)
                {
                    entry.changed = true;
                }
            } else {
                if dest_is_unreadable {
                    continue;
                }

                let has_rules = load_rules(&mut entries, &source_path, false)
                    .is_some_and(|entry| entry.rules.touches(&from_rel, is_a_folder));

                if !has_rules {
                    continue;
                }

                if load_rules(&mut entries, &dest_path, true).is_none() {
                    dest_is_unreadable = true;
                    continue;
                }

                let mut taken = Rules::default();

                if let Some(source) = entries.get_mut(&source_path)
                    && source
                        .rules
                        .hands_over(&from_rel, &to_in_dest, is_a_folder, &mut taken)
                {
                    source.changed = true;

                    if let Some(dest) = entries.get_mut(&dest_path) {
                        dest.rules.rules.extend(taken.rules);
                        dest.changed = true;
                    }
                }
            }
        }

        let mut rewritten = Vec::new();

        for (path, entry) in entries {
            if !entry.changed {
                continue;
            }

            if changed_rules.iter().any(|(changed, _)| *changed == path) {
                return Err(Refused::HasChangesNotSaved(self.name_in_the_project(&path)));
            }

            let is = if entry.rules.is_empty() {
                Held::NoFile
            } else {
                Held::Text(entry.rules.written())
            };

            if is != entry.was {
                rewritten.push(Rewritten {
                    path,
                    was: entry.was,
                    is,
                });
            }
        }

        Ok(rewritten)
    }

    fn named_anew_in_a_text(
        &self,
        text: &str,
        [path, path_anew]: [&Path; 2],
        roots: &Roots,
        moved: &Moved,
    ) -> std::result::Result<String, Refused> {
        let [name, name_anew] =
            [path, path_anew].map(|path| relative(&self.project, path).unwrap_or_default());

        let [name, name_anew] = [Path::new(&name), Path::new(&name_anew)];

        let (Ok(brought), Ok(brought_anew)) =
            (brought_in_by(name, text), brought_in_by(name_anew, text))
        else {
            return Ok(text.to_owned());
        };

        let found = |may_be: &[PathBuf]| {
            may_be.iter().find_map(|file| {
                let path = roots.found_where(file, files::is_file)?;

                Some((file.clone(), absolute(&path)))
            })
        };
        let found_after = |may_be: &[PathBuf]| {
            may_be.iter().find_map(|file| {
                let path =
                    roots.found_where(file, |path| is_a_file_after(&absolute(path), moved))?;

                Some(absolute(&path))
            })
        };
        let mut anew = text.to_owned();

        for (held, held_anew) in brought.iter().zip(&brought_anew).rev() {
            let Some((file, target)) = found(&held.may_be) else {
                continue;
            };
            let target_anew = moved_to(&target, moved).unwrap_or(target);

            if found_after(&held_anew.may_be).as_ref() == Some(&target_anew) {
                continue;
            }

            let refused = || Refused::ImportedBy(name.to_string_lossy().into_owned());

            if is_of_the_game_alone(path) {
                return Err(refused());
            }

            let sought = target_anew
                .strip_prefix(&self.project)
                .map_or(file, Path::to_owned);
            let spelling = held_anew
                .spellings_of(name_anew, &sought)
                .into_iter()
                .find(|spelling| found_after(&spelling.may_be).as_ref() == Some(&target_anew))
                .ok_or_else(refused)?;

            anew.replace_range(held.written.clone(), &spelling.written_as);
        }

        Ok(anew)
    }

    fn naming<'a, File: OwnFile + 'a>(
        &self,
        (files, moved): (&[Stands], &Moved),
        held: impl Fn(&str) -> Option<&'a File>,
        renamed: impl Fn(&File, &dyn Fn(&str) -> Option<String>) -> Option<File>,
    ) -> std::result::Result<Vec<Drafted<File>>, Refused> {
        let mut naming = Vec::new();

        for stands in files
            .iter()
            .filter(|stands| stands.path.starts_with(&self.project))
        {
            let held = held(&stands.file)
                .cloned()
                .map_or_else(|| File::read(&stands.path), Ok);

            let Ok(held) = held else {
                if let Some(text) = text_of(&stands.path) {
                    self.is_not_named_by(&stands.path, &text, moved)?;
                }

                continue;
            };
            let anew = |file: &str| self.renamed(file, &self.beside, moved);

            naming.extend(renamed(&held, &anew).map(|says| Drafted {
                stands: stands.clone(),
                says,
            }));
        }

        Ok(naming)
    }

    fn renamed(&self, text: &str, beside: &Path, moved: &Moved) -> Option<String> {
        if text.is_empty() || text.contains('\n') {
            return None;
        }

        let (path, is_beside) = self.found(text, beside)?;
        let anew = moved_to(&path, moved)?;

        self.name_of(&anew, is_beside && beside == self.beside)
    }

    fn is_not_named_by(
        &self,
        other: &Path,
        text: &str,
        moved: &Moved,
    ) -> std::result::Result<(), Refused> {
        let beside = other.parent().unwrap_or(&self.project);
        let moves_with_it = other.starts_with(&moved[0]);

        let may_lie_in_what_moves = |quoted: &&str| {
            [beside, &self.project]
                .into_iter()
                .any(|root| moved_to(&tidied(&root.join(quoted)), moved).is_some())
        };

        let of_lines = text
            .parse()
            .map(|table| named_a_line_each_in(&table))
            .unwrap_or_default();
        let quoted = quoted_in(text)
            .into_iter()
            .flat_map(|quoted| quoted.split(A_LINE_ENDS_IN_A_SCRIPT))
            .chain(of_lines.iter().map(String::as_str));

        for quoted in quoted.filter(may_lie_in_what_moves) {
            let Some((path, is_beside)) = self.found(quoted, beside) else {
                continue;
            };

            if moved_to(&path, moved).is_some() && !(moves_with_it && is_beside) {
                return Err(Refused::NamedBy(
                    relative(&self.project, other).unwrap_or_default(),
                ));
            }
        }

        Ok(())
    }

    pub fn prefab_in(
        &self,
        folder: Option<&str>,
        like: &Id,
    ) -> std::result::Result<PathBuf, Refused> {
        let folder = match folder {
            Some(_) => self.folder(folder)?,
            None => self.project.join(PREFABS),
        };
        let stem = called_after(like.as_str().rsplit('/').next().unwrap_or(like.as_str()));

        free_in(&folder, stem, TOML)
    }

    pub fn material_in(
        &self,
        folder: Option<&str>,
        like: &str,
    ) -> std::result::Result<PathBuf, Refused> {
        self.free_among(folder, MATERIALS, like)
    }

    pub fn effect_in(
        &self,
        folder: Option<&str>,
        like: &str,
    ) -> std::result::Result<PathBuf, Refused> {
        self.free_among(folder, EFFECTS, like)
    }

    pub fn model_in(&self, like: &str) -> std::result::Result<PathBuf, Refused> {
        free_in(&self.project.join(MODELS), called_after(like), GLB)
    }

    pub fn figure_beside(&self, picture: &str) -> std::result::Result<(PathBuf, PathBuf), Refused> {
        let not_here = || Refused::NotInTheProject(picture.to_owned());
        let drawn = self
            .path_of(picture)
            .filter(|path| files::is_file(path) && path.starts_with(&self.project))
            .ok_or_else(not_here)?;

        let folder = drawn.parent().ok_or_else(not_here)?;

        let figure = free_in(folder, called_after(picture), FIGURE)?;

        Ok((drawn, figure))
    }

    pub fn story_in(
        &self,
        folder: Option<&str>,
        like: &str,
    ) -> std::result::Result<PathBuf, Refused> {
        self.free_among(folder, STORIES, like)
    }

    fn free_among(
        &self,
        folder: Option<&str>,
        usual: &str,
        like: &str,
    ) -> std::result::Result<PathBuf, Refused> {
        let folder = match folder {
            Some(_) => self.folder(folder)?,
            None => self.project.join(usual),
        };

        free_in(&folder, called_after(like), TOML)
    }

    pub fn code_beside(&self, material: &str) -> std::result::Result<PathBuf, Refused> {
        let beside = self
            .path_of(material)
            .and_then(|path| Some(path.parent()?.to_owned()))
            .filter(|folder| folder.starts_with(&self.project))
            .unwrap_or_else(|| self.project.join(MATERIALS));

        free_in(&beside, called_after(material), SLANG)
    }

    pub fn picture_beside(
        &self,
        material: &str,
        called: &str,
    ) -> std::result::Result<PathBuf, Refused> {
        let code = self.code_beside(material)?;
        let folder = code.parent().unwrap_or(&self.project);

        free_in(folder, called.to_owned(), PNG)
    }

    pub fn named_by_the_scene(&self, path: &Path) -> Option<String> {
        self.name_of(path, true)
    }

    pub fn name_in_the_project(&self, path: &Path) -> String {
        relative(&self.project, path).unwrap_or_default()
    }
}

impl Regions {
    pub fn of(scene: &Path) -> Self {
        let within = format!("{}-regions", called_after(&scene.to_string_lossy()));

        Self {
            folder: scene.with_file_name(&within),
            within,
        }
    }

    pub fn free(&self, called: &str) -> Result<(PathBuf, String)> {
        (1..=MOST_TURNS)
            .map(|turn| match turn {
                1 => format!("{called}.toml"),
                _ => format!("{called}-{turn}.toml"),
            })
            .map(|file| (self.folder.join(&file), format!("{}/{file}", self.within)))
            .find(|(path, _)| !is_there(path))
            .ok_or_else(|| Error::NoNameIsFree {
                folder: self.folder.clone(),
            })
    }
}

pub fn takes_back(written: &[PathBuf]) {
    for path in written {
        if let Err(error) = fs::remove_file(path) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                path = %path.display(),
                "a file nothing names could not be taken back"
            );
        }
    }
}

struct RulesEntry {
    was: Held,
    rules: Rules,
    changed: bool,
}

fn load_rules<'a>(
    entries: &'a mut BTreeMap<PathBuf, RulesEntry>,
    path: &Path,
    or_new: bool,
) -> Option<&'a mut RulesEntry> {
    if !entries.contains_key(path) {
        let entry = if is_there(path) {
            let text = text_of(path)?;
            let rules = Rules::read(&text).ok()?;

            RulesEntry {
                was: Held::Text(text),
                rules,
                changed: false,
            }
        } else if or_new {
            RulesEntry {
                was: Held::NoFile,
                rules: Rules::default(),
                changed: false,
            }
        } else {
            return None;
        };

        entries.insert(path.to_owned(), entry);
    }

    entries.get_mut(path)
}

fn may_say_the_clip(prefab: &str, registry: &Registry, clip: &str) -> bool {
    let Ok(prefab) = Scene::read(prefab, registry) else {
        return true;
    };

    prefab
        .entities
        .values()
        .flat_map(|written| written.parts.values())
        .flat_map(|table| table.values().filter_map(Value::as_str))
        .any(|held| may_say(held, clip))
}

fn text_of(path: &Path) -> Option<String> {
    if files::bytes_of(path).ok()? > MOST_BYTES_LOOKED_THROUGH {
        return None;
    }

    files::read_to_string(path).ok()
}

fn made(folder: &Path) -> Result<()> {
    fs::create_dir_all(folder).map_err(|source| Error::MakingAFolder {
        path: folder.to_owned(),
        source,
    })
}

pub fn moves(moved: &Moved) -> Result<()> {
    let [from, to] = moved;

    let failed = |source| Error::Moving {
        from: from.clone(),
        to: to.clone(),
        source,
    };

    if let Some(folder) = to.parent() {
        made(folder)?;
    }

    fs::rename(from, to).map_err(failed)?;

    with_the_clips_beside(moved)
        .into_iter()
        .skip(1)
        .filter(|[from, to]| from.is_dir() && !to.exists())
        .try_for_each(|[from, to]| {
            fs::rename(&from, &to).map_err(|source| Error::Moving { from, to, source })
        })
}

pub fn rewrites(texts: &[Rewritten]) -> Result<()> {
    for (at, text) in texts.iter().enumerate() {
        if let Err(error) = puts_in_place(&text.path, &text.is) {
            puts_back(&texts[..at]);

            return Err(error);
        }
    }

    Ok(())
}

fn puts_back(texts: &[Rewritten]) {
    for text in texts.iter().rev() {
        if let Err(error) = puts_in_place(&text.path, &text.was) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                path = %text.path.display(),
                "a text could not be put back as it was"
            );
        }
    }
}

fn puts_in_place(path: &Path, held: &Held) -> Result<()> {
    match held {
        Held::Text(text) => writes_a_text(path, text),

        Held::NoFile => match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),

            Err(source) => Err(Error::RemovingAFile {
                path: path.to_owned(),
                source,
            }),
        },
    }
}

fn writes_a_text(path: &Path, text: &str) -> Result<()> {
    writes_text(path, text, |source| {
        if Scene::is_one(text) {
            Error::SavingAScene {
                path: path.to_owned(),
                source,
            }
        } else if path.file_name() == Some(OsStr::new(BROUGHT)) {
            Error::SavingRules {
                path: path.to_owned(),
                source,
            }
        } else {
            Error::SavingAScript {
                path: path.to_owned(),
                source,
            }
        }
    })
}

pub fn makes_its_own(path: &Path, says: &impl OwnFile) -> Result<()> {
    if let Some(folder) = path.parent() {
        made(folder)?;
    }

    says.writes(path)
}

pub fn makes_code(path: &Path, text: &str) -> Result<()> {
    if let Some(folder) = path.parent() {
        made(folder)?;
    }

    writes_a_text(path, text)
}

pub fn makes_a_picture(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        made(folder)?;
    }

    write_whole(path, &[bytes]).map_err(|source| Error::SavingAPicture {
        path: path.to_owned(),
        source,
    })
}

pub fn makes_a_model(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        made(folder)?;
    }

    write_whole(path, &[bytes]).map_err(|source| Error::SavingAModel {
        path: path.to_owned(),
        source,
    })
}

pub fn writes_a_prefab(path: &Path, text: &str) -> Result<()> {
    if let Some(folder) = path.parent() {
        made(folder)?;
    }

    writes_text(path, text, |source| Error::Prefab {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::{collections::BTreeMap, fs, path::Path};

    use laurus_asset::{Around, BROUGHT, Rules, Tailored};
    use laurus_fuzz::Scratch;
    use laurus_runtime::{Folders, Game, Opened, PrefabFiles, Roots};
    use laurus_scene::{Registry, Scene};
    use tracing::Level;

    use super::{Held, Moving, Naming, Refused, Shelves, moves, quoted_in, rewrites};
    use crate::{bench::Bench, document::Document, files::Files, log::Messages};

    fn folders_of(project: &Path) -> Folders {
        Folders {
            sources: project.join("sources"),
            library: project.join("library"),
            settings: project.join("settings"),
            saves: project.join("saves"),
            upscalers: project.join("data"),
            packs: project.join("packs"),
        }
    }

    #[test]
    fn a_table_a_script_reads_is_not_moved_from_under_it_and_one_no_script_reads_is() {
        let scratch = Scratch::named("laurus-filing-table");
        let project = scratch.folder();

        fs::create_dir_all(project.join("other")).expect("a folder");
        fs::write(
            project.join("reads.rhai"),
            "fn begins() { table_of(\"prices.toml\"); }\n",
        )
        .expect("a script");
        fs::write(project.join("prices.toml"), "apple = 2\n").expect("a table");
        fs::write(project.join("unread.toml"), "pear = 3\n").expect("a table");

        let scene = project.join("first.toml");
        let document = Document::of(
            &scene,
            Scene::default(),
            PrefabFiles::beside(&scene, &folders_of(project)),
            Game::default().registry().clone(),
        );
        let by = Naming {
            others: vec![project.join("reads.rhai")],
            materials: Vec::new(),
            effects: Vec::new(),
            stories: Vec::new(),
            casts: Vec::new(),
            clips: Vec::new(),
            texts: Vec::new(),
            unsaved: BTreeMap::new(),
            roots: Roots::of(&scene, None, &project.join("sources")),
        };
        let shelves = Shelves::of(&document, project);

        let read = shelves.moving("prices.toml", Some("other"), &document, &by);
        let unread = shelves.moving("unread.toml", Some("other"), &document, &by);

        assert!(matches!(read, Err(Refused::NamedBy(by)) if by == "reads.rhai"));
        assert!(unread.is_ok());
    }

    #[test]
    fn a_file_the_keys_of_a_lane_name_is_moved_with_it_and_keeps_another_scene_from_moving_it() {
        let scratch = Scratch::named("laurus-filing-lane");
        let project = scratch.folder();

        fs::create_dir_all(project.join("other")).expect("a folder");
        fs::write(project.join("a.png"), "").expect("a picture");
        fs::write(project.join("b.png"), "").expect("another");

        let registry = Game::default().registry().clone();
        let scene = project.join("first.toml");
        let said = "laurus = \"scene\"\nversion = 1\n\n[entities.turns]\nlane = { sets = \"sprite.picture\", keys = '''\n0 \"a.png\" hold\n1 \"b.png\" hold''' }\n";
        let elsewhere = project.join("second.toml");

        fs::write(
            &elsewhere,
            "laurus = \"scene\"\nversion = 1\n\n[entities.turns]\nlane = { sets = \"sprite.picture\", keys = \"0 \\\"b.png\\\"\" }\n",
        )
        .expect("another scene");

        let mut document = Document::of(
            &scene,
            Scene::read(said, &registry).expect("a scene"),
            PrefabFiles::beside(&scene, &folders_of(project)),
            registry,
        );
        let roots = Roots::of(&scene, None, &project.join("sources"));
        let by = |others| Naming {
            others,
            materials: Vec::new(),
            effects: Vec::new(),
            stories: Vec::new(),
            casts: Vec::new(),
            clips: Vec::new(),
            texts: Vec::new(),
            unsaved: BTreeMap::new(),
            roots: roots.clone(),
        };
        let shelves = Shelves::of(&document, project);

        let refused = shelves.moving(
            "b.png",
            Some("other"),
            &document,
            &by(vec![elsewhere.clone()]),
        );
        let moving = shelves
            .moving("a.png", Some("other"), &document, &by(vec![elsewhere]))
            .expect("nothing else names it");

        document.names_anew(&moving);

        let keys = document
            .scene()
            .entities
            .values()
            .find_map(|written| written.parts.get("lane")?.get("keys")?.as_str())
            .expect("the keys of the lane")
            .to_owned();

        assert!(matches!(refused, Err(Refused::NamedBy(by)) if by == "second.toml"));
        assert_eq!(keys, "0 \"other/a.png\" hold\n1 \"b.png\" hold\n");
    }

    struct Code {
        scratch: Scratch,
        texts: Vec<&'static str>,
    }

    impl Code {
        fn of(named: &str, texts: &[(&'static str, &str)]) -> Self {
            let scratch = Scratch::named(named);

            for (file, text) in texts {
                let path = scratch.folder().join(file);

                fs::create_dir_all(path.parent().expect("its folder")).expect("a folder");
                fs::write(path, text).expect("a text");
            }

            Self {
                scratch,
                texts: texts.iter().map(|(file, _)| *file).collect(),
            }
        }

        fn moving(&self, name: &str, into: &str) -> Result<Moving, Refused> {
            let project = self.scratch.folder();
            let scene = project.join("first.toml");

            fs::create_dir_all(project.join(into)).expect("a folder to go into");

            let document = Document::of(
                &scene,
                Scene::default(),
                PrefabFiles::beside(&scene, &folders_of(project)),
                Game::default().registry().clone(),
            );
            let by = Naming {
                others: Vec::new(),
                materials: Vec::new(),
                effects: Vec::new(),
                stories: Vec::new(),
                casts: Vec::new(),
                clips: Vec::new(),
                texts: self.texts.iter().map(|file| project.join(file)).collect(),
                unsaved: BTreeMap::new(),
                roots: Roots::of(&scene, None, &project.join("sources")),
            };

            Shelves::of(&document, project).moving(name, Some(into), &document, &by)
        }

        fn moved(&self, name: &str, into: &str) {
            let moving = self.moving(name, into).expect("it may move");

            moves(&moving.moved).expect("it moves");
            rewrites(&moving.texts).expect("the texts are written");
        }

        fn says(&self, file: &str) -> String {
            fs::read_to_string(self.scratch.folder().join(file)).expect("a text")
        }
    }

    #[test]
    fn a_text_moved_from_beside_one_that_imports_it_is_named_where_it_went() {
        let code = Code::of(
            "laurus-filing-beside",
            &[
                (
                    "looks/moss.slang",
                    "// import noise;\nimport noise; /* #include \"noise.slang\" */\n#include \"noise.slang\"\nstatic const String said = \"import noise;\";\n",
                ),
                ("looks/noise.slang", ""),
            ],
        );

        code.moved("looks/noise.slang", "looks/deep");

        assert_eq!(
            code.says("looks/moss.slang"),
            "// import noise;\nimport deep.noise; /* #include \"noise.slang\" */\n#include \"deep/noise.slang\"\nstatic const String said = \"import noise;\";\n"
        );
    }

    #[test]
    fn a_text_moved_from_below_is_named_from_the_nearest_folder_above_that_reaches_it() {
        let code = Code::of(
            "laurus-filing-below",
            &[
                (
                    "looks/moss.slang",
                    "import deep.noise;\nimport \"deep/noise.slang\";\n",
                ),
                ("looks/deep/noise.slang", ""),
            ],
        );

        code.moved("looks/deep/noise.slang", "shared");

        assert_eq!(
            code.says("looks/moss.slang"),
            "import shared.noise;\nimport \"shared/noise.slang\";\n"
        );
    }

    #[test]
    fn a_folder_of_texts_moved_together_keeps_what_they_say_of_each_other() {
        let code = Code::of(
            "laurus-filing-folder",
            &[
                ("moss.slang", "import noise.of_value;\n"),
                (
                    "noise/of-value.slang",
                    "import of_cells;\n#include \"of-cells.slang\"\n",
                ),
                ("noise/of-cells.slang", ""),
            ],
        );

        code.moved("noise", "shared");

        assert_eq!(code.says("moss.slang"), "import shared.noise.of_value;\n");
        assert_eq!(
            code.says("shared/noise/of-value.slang"),
            "import of_cells;\n#include \"of-cells.slang\"\n"
        );
    }

    #[test]
    fn a_moved_texts_own_imports_still_reach_what_they_did() {
        let code = Code::of(
            "laurus-filing-own",
            &[
                (
                    "looks/moss.slang",
                    "import near;\n#include \"near.slang\"\nimport shared.noise;\n",
                ),
                ("looks/near.slang", ""),
                ("shared/noise.slang", ""),
            ],
        );

        code.moved("looks/moss.slang", "other");

        assert_eq!(
            code.says("other/moss.slang"),
            "import looks.near;\n#include \"looks/near.slang\"\nimport shared.noise;\n"
        );
    }

    #[test]
    fn a_name_that_no_import_with_dots_can_spell_keeps_a_text_from_moving() {
        let code = Code::of(
            "laurus-filing-unspellable",
            &[("moss.slang", "import noise;\n"), ("noise.slang", "")],
        );

        let refused = code.moving("noise.slang", "my looks");

        assert!(matches!(refused, Err(Refused::ImportedBy(by)) if by == "moss.slang"));
    }

    #[test]
    fn a_text_that_a_nearer_one_of_its_name_would_hide_is_not_moved() {
        let code = Code::of(
            "laurus-filing-hidden",
            &[
                ("looks/moss.slang", "import noise;\n"),
                ("noise.slang", ""),
                ("looks/shared/noise.slang", ""),
            ],
        );

        let hidden = code.moving("noise.slang", "shared");
        let hides = code.moving("looks/shared/noise.slang", "looks");

        assert!(matches!(hidden, Err(Refused::ImportedBy(by)) if by == "looks/moss.slang"));
        assert!(matches!(hides, Err(Refused::ImportedBy(by)) if by == "looks/moss.slang"));
    }

    #[test]
    fn a_text_is_not_moved_where_one_nearer_an_importer_is_found_instead() {
        let code = Code::of(
            "laurus-filing-shadowed",
            &[
                ("looks/moss.slang", "import shared.noise;\n"),
                ("noise.slang", ""),
                ("shared/noise.slang", ""),
                ("looks/shared/noise.slang", ""),
            ],
        );

        let unread = code.moving("shared/noise.slang", "other");
        let read = code.moving("looks/shared/noise.slang", "other");

        assert!(unread.is_ok_and(|moving| moving.texts.is_empty()));
        assert!(
            matches!(read, Ok(moving) if moving.texts[0].is == Held::Text("import other.noise;\n".to_owned()))
        );
    }

    #[test]
    fn what_is_quoted_is_read_with_its_escapes_and_a_line_ends_it() {
        let text =
            "file = \"models/a.glb\"\nsays = \"a \\\"b\\\" c\"\nbroken = \"no end\nnext = \"x\"";

        assert_eq!(quoted_in(text), ["models/a.glb", "a \\\"b\\\" c", "x"]);
    }

    struct BroughtBench {
        scratch: Scratch,
        bench: Bench,
    }

    impl BroughtBench {
        fn holding(named: &str, files: &[(&str, &str)]) -> Self {
            let scratch = Scratch::named(named);
            let game = scratch.folder().join("game");
            let scene = game.join("scene.toml");

            fs::create_dir_all(&game).expect("a project folder");
            fs::write(
                game.join("project.toml"),
                "laurus = \"project\"\nversion = 2\nname = \"Rules\"\nopens = \"scene.toml\"\n",
            )
            .expect("a project");
            fs::write(&scene, "laurus = \"scene\"\nversion = 1\n").expect("a scene");

            for (file, text) in files {
                let path = game.join(file);

                fs::create_dir_all(path.parent().expect("its folder")).expect("a folder");
                fs::write(path, text).expect("a file");
            }

            let folders = folders_of(scratch.folder());
            let registry = Registry::default();
            let mut prefabs = PrefabFiles::beside(&scene, &folders);

            let read = prefabs.opened(&scene, &registry).expect("a scene");
            let mut bench = Bench::new(Messages::default(), folders);

            bench.document = Some(Document::of(&scene, read, prefabs, registry));
            bench.project = Some(Opened::at(&game).expect("a project"));
            bench.files = Files::within(&[&game]);

            Self { scratch, bench }
        }

        fn path(&self, file: &str) -> std::path::PathBuf {
            self.scratch.folder().join("game").join(file)
        }

        fn shelves(&self) -> Shelves {
            self.bench.shelves().expect("shelves")
        }

        fn document(&self) -> &Document {
            self.bench.document.as_ref().expect("a document")
        }

        fn document_mut(&mut self) -> &mut Document {
            self.bench.document.as_mut().expect("a document")
        }

        fn moving(&self, name: &str, into: Option<&str>) -> Result<Moving, Refused> {
            if let Some(into) = into {
                fs::create_dir_all(self.path(into)).expect("a folder");
            }

            let scene = self.path("scene.toml");
            let by = Naming {
                others: Vec::new(),
                materials: Vec::new(),
                effects: Vec::new(),
                stories: Vec::new(),
                casts: Vec::new(),
                clips: Vec::new(),
                texts: Vec::new(),
                unsaved: BTreeMap::new(),
                roots: Roots::of(&scene, None, &self.scratch.folder().join("sources")),
            };

            self.shelves().moving(name, into, self.document(), &by)
        }

        fn move_file(&mut self, name: &str, into: Option<&str>) {
            let moving = self.moving(name, into).expect("it may move");

            self.bench.moves(&moving);
        }

        fn tailored(&self, file: &str) -> Tailored {
            Around::default().tailored(&self.path(file))
        }

        fn says(&self, file: &str) -> String {
            fs::read_to_string(self.path(file)).expect("a file")
        }

        fn undoes(&mut self) {
            self.document_mut().undo();
            self.bench.does_what_was_undone();
        }

        fn redoes(&mut self) {
            self.document_mut().redo();
            self.bench.does_what_was_undone();
        }

        fn was_told(&self, words: &str) -> bool {
            let messages = &self.bench.messages;

            messages
                .among(0..messages.count())
                .iter()
                .any(|message| message.said.contains(words))
        }

        fn was_warned(&self, words: &str) -> u32 {
            let messages = &self.bench.messages;

            messages
                .among(0..messages.count())
                .iter()
                .filter(|message| message.level == Level::WARN && message.said.contains(words))
                .map(|message| message.times)
                .sum()
        }

        fn would_move(&mut self, name: &str, into: Option<&str>) -> Result<Moving, Refused> {
            if let Some(into) = into {
                fs::create_dir_all(self.path(into)).expect("a folder");
            }

            self.bench.files.look_again();
            self.bench.would_move(name, into)
        }

        fn edits_unsaved(&mut self, file: &str, text: &str) {
            let path = self.path(file);

            self.bench.scripts.opens(&path).expect("a tab");

            let tab = self.bench.scripts.front_mut().expect("the opened tab");
            let was = tab.text.clone();

            tab.text = text.to_owned();
            tab.changed_from(was, 0, 0.0, false);
        }

        fn saves_tab(&mut self, file: &str) {
            let path = self.path(file);

            self.bench.scripts.saves(&path).expect("saved");
        }
    }

    fn brought_file(body: &str) -> String {
        format!("laurus = \"brought\"\nversion = 1\n\n{body}")
    }

    #[test]
    fn a_file_renamed_in_one_folder_has_its_rule_respelled_in_place() {
        let project = BroughtBench::holding(
            "laurus-filing-rules-rename",
            &[
                ("sounds/hum.wav", ""),
                (
                    "sounds/brought.toml",
                    &brought_file(
                        "[[files]]\nnamed = \"*.wav\"\nloops_over = 1.0\n\n\
                         [[files]]\nnamed = \"hum.wav\"\nmono = true\nextra = \"kept\"\n",
                    ),
                ),
            ],
        );
        let before = project.tailored("sounds/hum.wav");
        let moved = [
            project.path("sounds/hum.wav"),
            project.path("sounds/wind.wav"),
        ];

        let texts = project
            .shelves()
            .rules_named_anew(project.document(), &moved)
            .expect("rules go along");

        moves(&moved).expect("it moves");
        rewrites(&texts).expect("rules are written");

        assert_eq!(project.tailored("sounds/wind.wav"), before);
        assert!(
            project
                .says("sounds/brought.toml")
                .contains("extra = \"kept\"")
        );
        assert_eq!(
            Rules::at(&project.path("sounds/brought.toml"))
                .expect("rules")
                .rules
                .iter()
                .map(|rule| rule.named.as_ref().map(|named| named.as_str().to_owned()))
                .collect::<Vec<_>>(),
            [Some("*.wav".to_owned()), Some("wind.wav".to_owned())]
        );
    }

    #[test]
    fn a_file_moved_below_the_same_brought_file_respells_its_rule_in_place() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-below",
            &[
                ("sounds/hum.wav", ""),
                (
                    "sounds/brought.toml",
                    &brought_file("[[files]]\nnamed = \"hum.wav\"\nmono = true\n"),
                ),
            ],
        );

        let before = project.tailored("sounds/hum.wav");

        project.move_file("sounds/hum.wav", Some("sounds/deep"));

        assert_eq!(project.tailored("sounds/deep/hum.wav"), before);
        assert!(!project.path("sounds/deep/brought.toml").exists());
        assert_eq!(
            Rules::at(&project.path("sounds/brought.toml"))
                .expect("rules")
                .says_of_one("deep/hum.wav"),
            before
        );
    }

    #[test]
    fn a_file_moved_out_of_its_folder_creates_destination_rules_and_deletes_an_emptied_source() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-out-new",
            &[
                ("a/hum.wav", ""),
                (
                    "a/brought.toml",
                    &brought_file("[[files]]\nnamed = \"hum.wav\"\nmono = true\n"),
                ),
            ],
        );

        let before = project.tailored("a/hum.wav");

        project.move_file("a/hum.wav", Some("b"));

        assert_eq!(project.tailored("b/hum.wav"), before);
        assert!(!project.path("a/brought.toml").exists());
        assert!(project.path("b/brought.toml").is_file());
    }

    #[test]
    fn a_file_moved_into_a_folder_with_rules_appends_its_rule_at_the_end() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-out-existing",
            &[
                ("a/hum.wav", ""),
                (
                    "a/brought.toml",
                    &brought_file(
                        "[[files]]\nnamed = \"*.wav\"\nloops_over = 2.0\n\n\
                         [[files]]\nnamed = \"hum.wav\"\nmono = true\n",
                    ),
                ),
                (
                    "b/brought.toml",
                    &brought_file(
                        "[[files]]\nnamed = \"*.wav\"\nmono = false\nsilence_under = -50.0\n",
                    ),
                ),
            ],
        );

        project.move_file("a/hum.wav", Some("b"));

        assert!(project.path("a/brought.toml").is_file());
        assert_eq!(
            Rules::at(&project.path("a/brought.toml"))
                .expect("rules")
                .rules
                .len(),
            1
        );
        assert_eq!(
            project.tailored("b/hum.wav"),
            Tailored {
                mono: Some(true),
                silence_under: Some(-50.0),
                ..Tailored::default()
            }
        );
    }

    #[test]
    fn a_moved_folder_carries_rules_above_it_and_leaves_its_own_brought_file_untouched() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-folder",
            &[
                ("a/sub/hum.wav", ""),
                ("a/sub/deep/rock.png", ""),
                (
                    BROUGHT,
                    &brought_file("[[files]]\nnamed = \"a/sub/hum.wav\"\nloops_over = 3.0\n"),
                ),
                (
                    "a/brought.toml",
                    &brought_file(
                        "[[files]]\nnamed = \"sub/hum.wav\"\nsilence_under = -50.0\n\n\
                         [[files]]\nnamed = \"sub/deep/rock.png\"\nmost_across = 1024\n\n\
                         [[files]]\nnamed = \"sub/*.wav\"\nmono = false\n",
                    ),
                ),
                (
                    "a/sub/brought.toml",
                    &brought_file(
                        "[[files]]\nnamed = \"hum.wav\"\nmono = true\nsilence_under = -70.0\n",
                    ),
                ),
            ],
        );

        let hum_before = project.tailored("a/sub/hum.wav");
        let rock_before = project.tailored("a/sub/deep/rock.png");
        let inner_before = project.says("a/sub/brought.toml");

        project.move_file("a/sub", Some("b"));

        assert_eq!(project.tailored("b/sub/hum.wav"), hum_before);
        assert_eq!(project.tailored("b/sub/deep/rock.png"), rock_before);
        assert_eq!(project.says("b/sub/brought.toml"), inner_before);
        assert_eq!(
            Rules::at(&project.path("a/brought.toml"))
                .expect("rules")
                .rules
                .len(),
            1
        );
        assert_eq!(
            Rules::at(&project.path(BROUGHT))
                .expect("rules")
                .says_of_one("b/sub/hum.wav")
                .loops_over,
            Some(3.0)
        );
    }

    #[test]
    fn two_levels_of_rules_on_one_file_keep_saying_together_what_they_said() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-two-levels",
            &[
                ("a/b/hum.wav", ""),
                (
                    "a/brought.toml",
                    &brought_file(
                        "[[files]]\nnamed = \"b/hum.wav\"\nmono = true\nsilence_under = -50.0\n",
                    ),
                ),
                (
                    "a/b/brought.toml",
                    &brought_file("[[files]]\nnamed = \"hum.wav\"\nsilence_under = -70.0\n"),
                ),
            ],
        );

        let before = project.tailored("a/b/hum.wav");

        project.move_file("a/b/hum.wav", Some("c"));

        assert_eq!(project.tailored("c/hum.wav"), before);
        assert!(!project.path("a/brought.toml").exists());
        assert!(!project.path("a/b/brought.toml").exists());
    }

    #[test]
    fn an_unreadable_brought_file_stays_as_it_is_and_does_not_stop_the_move() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-unreadable",
            &[
                ("a/hum.wav", ""),
                ("a/brought.toml", "= 3\n"),
                ("b/brought.toml", "= 4\n"),
            ],
        );

        project.move_file("a/hum.wav", Some("b"));

        assert!(project.path("b/hum.wav").is_file());
        assert_eq!(project.says("a/brought.toml"), "= 3\n");
        assert_eq!(project.says("b/brought.toml"), "= 4\n");
    }

    #[test]
    fn unsaved_rules_changed_in_the_inspector_refuse_the_move() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-unsaved",
            &[("a/hum.wav", ""), ("a/other.wav", "")],
        );

        project.bench.opens_what_is_asked_of("a/hum.wav");
        project.bench.asks_of_the_file(
            Tailored {
                mono: Some(true),
                ..Tailored::default()
            },
            None,
        );

        let refused = project.moving("a/hum.wav", Some("b"));
        let unrelated = project.moving("a/other.wav", Some("b"));

        assert!(
            matches!(refused, Err(Refused::HasChangesNotSaved(file)) if file == "a/brought.toml")
        );
        assert!(unrelated.is_ok());
    }

    #[test]
    fn undo_and_redo_delete_a_created_brought_file_and_restore_an_emptied_one() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-undo",
            &[
                ("a/hum.wav", ""),
                (
                    "a/brought.toml",
                    &brought_file("[[files]]\nnamed = \"hum.wav\"\nmono = true\n"),
                ),
            ],
        );

        let original = project.says("a/brought.toml");

        project.move_file("a/hum.wav", Some("b"));

        assert!(!project.path("a/brought.toml").exists());
        assert!(project.path("b/brought.toml").is_file());

        project.undoes();

        assert!(project.path("a/hum.wav").is_file());
        assert!(!project.path("b/brought.toml").exists());
        assert_eq!(project.says("a/brought.toml"), original);

        project.redoes();

        assert!(project.path("b/hum.wav").is_file());
        assert!(!project.path("a/brought.toml").exists());
        assert!(project.path("b/brought.toml").is_file());
    }

    #[test]
    fn undo_leaves_a_brought_file_written_by_something_else_since_and_says_so() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-changed-since",
            &[
                ("a/hum.wav", ""),
                (
                    "a/brought.toml",
                    &brought_file("[[files]]\nnamed = \"hum.wav\"\nmono = true\n"),
                ),
            ],
        );

        let original = project.says("a/brought.toml");
        let hand_edited = brought_file("[[files]]\nnamed = \"hum.wav\"\nmono = false\n");

        project.move_file("a/hum.wav", Some("b"));
        fs::write(project.path("b/brought.toml"), &hand_edited).expect("hand edited");

        project.undoes();

        assert!(project.path("a/hum.wav").is_file());
        assert_eq!(project.says("a/brought.toml"), original);
        assert_eq!(project.says("b/brought.toml"), hand_edited);
        assert!(project.was_told("b/brought.toml was changed since and is left as it is"));
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_rules_write_puts_the_moved_file_and_earlier_rules_back() {
        let mut project = BroughtBench::holding(
            "laurus-filing-rules-failed-write",
            &[
                ("a/b/hum.wav", ""),
                (
                    "a/brought.toml",
                    &brought_file("[[files]]\nnamed = \"b/hum.wav\"\nloops_over = 2.0\n"),
                ),
                (
                    "a/b/brought.toml",
                    &brought_file("[[files]]\nnamed = \"hum.wav\"\nmono = true\n"),
                ),
            ],
        );

        let original_a = project.says("a/brought.toml");
        let original_ab = project.says("a/b/brought.toml");
        let held = project.path("a");
        let allows = |mode| fs::set_permissions(&held, fs::Permissions::from_mode(mode));

        let moving = project
            .moving("a/b/hum.wav", Some("a/c"))
            .expect("it may move");

        allows(0o500).expect("shut");
        project.bench.moves(&moving);
        allows(0o700).expect("opened");

        assert!(project.path("a/b/hum.wav").is_file());
        assert!(!project.path("a/c/hum.wav").exists());
        assert_eq!(project.says("a/brought.toml"), original_a);
        assert_eq!(project.says("a/b/brought.toml"), original_ab);
        assert!(!project.path("a/c/brought.toml").exists());
    }

    #[test]
    fn an_unsaved_slang_text_that_imports_what_moves_refuses_the_move_whether_on_disk_or_in_its_tab()
     {
        let mut on_disk = BroughtBench::holding(
            "laurus-filing-unsaved-disk",
            &[
                ("looks/moss.slang", "import noise;\n"),
                ("looks/noise.slang", ""),
                ("looks/unrelated.slang", "float y = 1.0;\n"),
            ],
        );

        on_disk.edits_unsaved("looks/moss.slang", "float x = 1.0;\n");

        let refused = on_disk.would_move("looks/noise.slang", Some("other"));

        assert_eq!(
            refused,
            Err(Refused::HasChangesNotSaved("looks/moss.slang".to_owned()))
        );

        let mut in_tab = BroughtBench::holding(
            "laurus-filing-unsaved-tab",
            &[
                ("looks/moss.slang", "float x = 1.0;\n"),
                ("looks/noise.slang", ""),
                ("looks/unrelated.slang", "float y = 1.0;\n"),
            ],
        );

        in_tab.edits_unsaved("looks/unrelated.slang", "float y = 2.0;\n");

        assert!(
            in_tab
                .would_move("looks/noise.slang", Some("other"))
                .is_ok()
        );

        in_tab.edits_unsaved("looks/moss.slang", "import noise;\n");

        assert_eq!(
            in_tab.would_move("looks/noise.slang", Some("other")),
            Err(Refused::HasChangesNotSaved("looks/moss.slang".to_owned()))
        );
        assert_eq!(
            in_tab.would_move("looks/noise.slang", Some("my looks")),
            Err(Refused::ImportedBy("looks/moss.slang".to_owned()))
        );

        in_tab.saves_tab("looks/moss.slang");

        let moving = in_tab
            .would_move("looks/noise.slang", Some("other"))
            .expect("it moves once saved");

        in_tab.bench.moves(&moving);

        assert!(in_tab.path("other/noise.slang").is_file());
        assert_eq!(in_tab.says("looks/moss.slang"), "import other.noise;\n");
    }

    #[test]
    fn a_moved_file_or_one_within_a_moved_folder_that_is_unsaved_refuses_the_move_until_saved() {
        let mut project = BroughtBench::holding(
            "laurus-filing-unsaved-moved",
            &[
                ("looks/noise.slang", "float a = 1.0;\n"),
                ("scripts/sub/step.rhai", "fn begins() {}\n"),
            ],
        );

        project.edits_unsaved("looks/noise.slang", "float a = 2.0;\n");
        project.edits_unsaved("scripts/sub/step.rhai", "fn begins() { let x = 1; }\n");

        assert_eq!(
            project.would_move("looks/noise.slang", Some("other")),
            Err(Refused::HasChangesNotSaved("looks/noise.slang".to_owned()))
        );
        assert_eq!(
            project.would_move("looks", Some("other")),
            Err(Refused::HasChangesNotSaved("looks/noise.slang".to_owned()))
        );
        assert_eq!(
            project.would_move("scripts/sub/step.rhai", Some("other")),
            Err(Refused::HasChangesNotSaved(
                "scripts/sub/step.rhai".to_owned()
            ))
        );
        assert_eq!(
            project.would_move("scripts", Some("other")),
            Err(Refused::HasChangesNotSaved(
                "scripts/sub/step.rhai".to_owned()
            ))
        );

        project.saves_tab("looks/noise.slang");
        project.saves_tab("scripts/sub/step.rhai");

        let moved_code = project
            .would_move("looks/noise.slang", Some("other"))
            .expect("open and saved slang moves");

        project.bench.moves(&moved_code);

        let moved_folder = project
            .would_move("scripts", Some("other"))
            .expect("folder with open and saved script moves");

        project.bench.moves(&moved_folder);

        assert!(project.path("other/noise.slang").is_file());
        assert!(project.path("other/scripts/sub/step.rhai").is_file());
    }

    #[test]
    fn undo_and_redo_with_an_unsaved_slang_importer_write_the_disk_and_warn() {
        let mut project = BroughtBench::holding(
            "laurus-filing-unsaved-undo",
            &[
                ("looks/moss.slang", "import noise;\n"),
                ("looks/noise.slang", ""),
            ],
        );

        let moving = project
            .would_move("looks/noise.slang", Some("other"))
            .expect("it may move");

        project.bench.moves(&moving);

        assert_eq!(project.says("looks/moss.slang"), "import other.noise;\n");

        project.edits_unsaved("looks/moss.slang", "import other.noise;\nfloat x = 1.0;\n");

        let warning = "looks/moss.slang is changed and not saved; saving it writes over what was made of its imports";

        project.undoes();

        assert!(project.path("looks/noise.slang").is_file());
        assert!(!project.path("other/noise.slang").exists());
        assert_eq!(project.says("looks/moss.slang"), "import noise;\n");
        assert_eq!(project.was_warned(warning), 1);

        project.redoes();

        assert!(project.path("other/noise.slang").is_file());
        assert!(!project.path("looks/noise.slang").exists());
        assert_eq!(project.says("looks/moss.slang"), "import other.noise;\n");
        assert_eq!(project.was_warned(warning), 2);
    }

    #[test]
    fn undo_leaves_a_slang_text_changed_on_disk_since_alone_and_puts_the_file_and_other_texts_back()
    {
        let mut project = BroughtBench::holding(
            "laurus-filing-slang-changed-since",
            &[
                ("looks/moss.slang", "import noise;\n"),
                ("looks/bark.slang", "import noise;\n"),
                ("looks/noise.slang", ""),
            ],
        );

        let moving = project
            .would_move("looks/noise.slang", Some("other"))
            .expect("it may move");

        project.bench.moves(&moving);

        let hand_edited = "import other.noise;\nfloat edited = 1.0;\n";

        fs::write(project.path("looks/moss.slang"), hand_edited).expect("hand edited");

        project.undoes();

        assert!(project.path("looks/noise.slang").is_file());
        assert!(!project.path("other/noise.slang").exists());
        assert_eq!(project.says("looks/moss.slang"), hand_edited);
        assert_eq!(project.says("looks/bark.slang"), "import noise;\n");
        assert_eq!(
            project.was_warned("looks/moss.slang was changed since and is left as it is"),
            1
        );
    }
}
