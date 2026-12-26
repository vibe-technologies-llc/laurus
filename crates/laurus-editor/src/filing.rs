use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

use laurus_asset::{files, write_whole};
use laurus_runtime::{
    FieldOfAFile, Lane, NamedPart, Said, Spelt, files_named_in, is_made_over_a_game, names_a_file,
    read_a_made_clip,
};
use laurus_scene::{
    AnyOf, Began, CastFile, EffectFile, Id, Key, Keyed, Keys, MadeClip, Part, Parts, StoryFile,
    Wears, altered_by, folder_of_the_clips_of, may_name_a_clip, name_of_a_made_clip,
};
use toml::{Table, Value};

use crate::{
    document::{Document, Drafted, Moved, OwnFile, Reclipped, Stands, called_after},
    dragging::Refused,
    error::{Error, Result},
    figuring::is_a_figure,
    files::{Kind, relative},
    over_a_game::{is_a_folder_there, is_of_the_game_alone, is_there, writes_text},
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
const BETWEEN_CLIPS: char = ',';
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

fn moved_to(path: &Path, [from, to]: &Moved) -> Option<PathBuf> {
    let rest = path.strip_prefix(from).ok()?;

    Some(if rest.as_os_str().is_empty() {
        to.clone()
    } else {
        to.join(rest)
    })
}

fn respelled(held: &str, [was, anew]: [&str; 2]) -> String {
    if held == was {
        return anew.to_owned();
    }

    held.split(BETWEEN_CLIPS)
        .map(|one| {
            if one.trim() == was {
                one.replacen(was, anew, 1)
            } else {
                one.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(&BETWEEN_CLIPS.to_string())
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
        let absolute = |path: &Path| tidied(&std::path::absolute(path).unwrap_or_default());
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
        document: &Document,
        said: impl FnOnce(&Path, &str) -> Result<Vec<Said>>,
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

        let opened = tidied(&std::path::absolute(document.path()).unwrap_or_default());
        let opened = relative(&self.project, &opened);
        let said = said(&from, &was).map_err(|_| not_here())?;
        let mut anew_in_the_scene = Vec::with_capacity(said.len());

        for said in said {
            let entity = said
                .entity
                .filter(|_| Some(&said.file) == opened.as_ref())
                .ok_or_else(|| Refused::NamedBy(said.file.clone()))?;

            anew_in_the_scene.push(Respelled {
                entity,
                value: respelled(&said.is, [&was, anew]),
                part: said.part,
                field: said.field,
            });
        }

        Ok(Moving {
            moved: [from, to],
            names: BTreeMap::new(),
            materials: Vec::new(),
            effects: Vec::new(),
            stories: Vec::new(),
            casts: Vec::new(),
            called: Vec::new(),
            respelled: anew_in_the_scene,
            clips: Vec::new(),
        })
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

    writes_text(path, text, |source| Error::SavingAScript {
        path: path.to_owned(),
        source,
    })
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
    use std::{env, fs, path::Path, process};

    use laurus_runtime::{Folders, Game, PrefabFiles};
    use laurus_scene::Scene;

    use super::{Naming, Refused, Shelves, quoted_in};
    use crate::document::Document;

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
        let project = env::temp_dir().join(format!("laurus-filing-table-{}", process::id()));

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
            PrefabFiles::beside(&scene, &folders_of(&project)),
            Game::default().registry().clone(),
        );
        let by = Naming {
            others: vec![project.join("reads.rhai")],
            materials: Vec::new(),
            effects: Vec::new(),
            stories: Vec::new(),
            casts: Vec::new(),
            clips: Vec::new(),
        };
        let shelves = Shelves::of(&document, &project);

        let read = shelves.moving("prices.toml", Some("other"), &document, &by);
        let unread = shelves.moving("unread.toml", Some("other"), &document, &by);

        fs::remove_dir_all(&project).ok();

        assert!(matches!(read, Err(Refused::NamedBy(by)) if by == "reads.rhai"));
        assert!(unread.is_ok());
    }

    #[test]
    fn a_file_the_keys_of_a_lane_name_is_moved_with_it_and_keeps_another_scene_from_moving_it() {
        let project = env::temp_dir().join(format!("laurus-filing-lane-{}", process::id()));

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
            PrefabFiles::beside(&scene, &folders_of(&project)),
            registry,
        );
        let by = |others| Naming {
            others,
            materials: Vec::new(),
            effects: Vec::new(),
            stories: Vec::new(),
            casts: Vec::new(),
            clips: Vec::new(),
        };
        let shelves = Shelves::of(&document, &project);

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

        fs::remove_dir_all(&project).ok();

        assert!(matches!(refused, Err(Refused::NamedBy(by)) if by == "second.toml"));
        assert_eq!(keys, "0 \"other/a.png\" hold\n1 \"b.png\" hold\n");
    }

    #[test]
    fn what_is_quoted_is_read_with_its_escapes_and_a_line_ends_it() {
        let text =
            "file = \"models/a.glb\"\nsays = \"a \\\"b\\\" c\"\nbroken = \"no end\nnext = \"x\"";

        assert_eq!(quoted_in(text), ["models/a.glb", "a \\\"b\\\" c", "x"]);
    }
}
