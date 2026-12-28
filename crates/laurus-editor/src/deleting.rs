use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf, absolute},
    sync::Arc,
};

use laurus_runtime::{Namer, Tie, Where, files_named_in};
use laurus_scene::Id;
use parking_lot::Mutex;
use tracing::Level;

use crate::{
    bench::Bench,
    checking::AsItStands,
    document::{Document, Errand, Made, Moved, Shift, is_named_elsewhere},
    dragging::Refused,
    filing::{self, Rewritten, Shelves, with_the_clips_beside},
    over_a_game::{is_of_the_game_alone, is_there},
    scripts::tab::Tab,
    testing::Now,
    trash::{Thrown, Trash},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goes {
    pub file: String,
    pub path: PathBuf,
}

#[derive(Debug)]
enum Lies {
    InTheTrash(Thrown),
    Back(PathBuf),
}

#[derive(Debug)]
struct Deleted {
    file: String,
    lies: Lies,
}

#[derive(Clone, Debug)]
pub struct Deletion(Arc<Mutex<Vec<Deleted>>>);

impl PartialEq for Deletion {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Deletion {
    fn of(deleted: Vec<Deleted>) -> Self {
        Self(Arc::new(Mutex::new(deleted)))
    }
}

fn are_back(files: &[String]) -> Option<String> {
    match files {
        [] => None,
        [one] => Some(format!("{one} is back")),
        several => Some(format!("{} files and folders are back", several.len())),
    }
}

fn are_in_the_trash(files: &[String]) -> Option<String> {
    match files {
        [] => None,
        [one] => Some(format!("{one} is in the trash")),
        several => Some(format!(
            "{} files and folders are in the trash",
            several.len()
        )),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NamedBy {
    Awaited,
    These(Vec<Namer>),
    NobodyKnows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deleting {
    pub goes: Vec<Goes>,
    pub along: Vec<Goes>,
    pub named_by: NamedBy,
}

impl Deleting {
    pub fn all(&self) -> impl Iterator<Item = &Goes> {
        self.goes.iter().chain(&self.along)
    }

    pub fn called(&self) -> String {
        match self.goes.as_slice() {
            [one] => one.file.clone(),
            several => format!("{} files and folders", several.len()),
        }
    }

    pub fn files(&self) -> Vec<String> {
        self.all().map(|goes| goes.file.clone()).collect()
    }
}

fn paths_changed_and_not_saved(document: &Document, shelves: &Shelves) -> Vec<PathBuf> {
    let clips = document.changed_clips().into_iter().map(|clip| clip.path);
    let pictures = document
        .changed_pictures()
        .into_iter()
        .filter_map(|drawn| shelves.path_of(&drawn.file));
    let materials = document
        .changed_materials()
        .into_iter()
        .map(|drafted| drafted.stands.path);
    let effects = document
        .changed_effects()
        .into_iter()
        .map(|drafted| drafted.stands.path);
    let shared = document
        .changed_shared_values()
        .into_iter()
        .map(|drafted| drafted.stands.path);

    let rules = document
        .changed_rules()
        .into_iter()
        .map(|drafted| drafted.stands.path);
    let figures = document
        .changed_figures()
        .into_iter()
        .map(|drafted| drafted.stands.path);

    clips
        .chain(pictures)
        .chain(materials)
        .chain(effects)
        .chain(shared)
        .chain(rules)
        .chain(figures)
        .map(|path| absolute(&path).unwrap_or(path))
        .collect()
}

impl Bench {
    pub fn is_checked_in(&self) -> Option<PathBuf> {
        let document = self.document.as_ref()?;

        self.project
            .as_ref()
            .map(|project| project.folder.clone())
            .or_else(|| {
                let path = absolute(document.path()).ok()?;

                path.parent().map(Path::to_owned)
            })
    }

    pub fn follows_the_checking(&mut self) {
        let now = self.document.as_ref().map(|document| AsItStands {
            place: self.project.as_ref().map_or_else(
                || document.path().to_owned(),
                |project| project.folder.clone(),
            ),
            folders: self.folders.clone(),
            listing: self.files.revision(),
            changes: self.versions.times_changed(),
        });

        self.checking.follows(now);
    }

    pub fn follows_the_testing(&mut self) {
        let now = self
            .project
            .as_ref()
            .filter(|_| self.document.is_some())
            .map(|project| Now {
                as_it_stands: AsItStands {
                    place: project.folder.clone(),
                    folders: self.folders.clone(),
                    listing: self.files.revision(),
                    changes: self.versions.times_changed(),
                },
                folders: self.folders.clone(),
            });

        self.testing.follows(now);
    }

    pub fn chooses_what_was_gone_to(&mut self, opened: &Path) {
        let Some((scene, id)) = self.chooses_once_open.take() else {
            return;
        };

        if absolute(opened).is_ok_and(|opened| opened == scene) {
            self.chooses_and_scrolls_to(&id);
        }
    }

    pub fn chooses_and_scrolls_to(&mut self, id: &Id) {
        let is_there = self
            .document
            .as_ref()
            .is_some_and(|document| document.scene().entities.contains_key(id));

        if is_there {
            self.choose(id, false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn checks_again(&mut self) {
        self.files.look_again();
        self.versions.looks_again();
    }

    pub fn what_goes(&self, files: &[String]) -> Result<Deleting, Refused> {
        let shelves = self.shelves()?;

        let mut paths = BTreeSet::new();

        for file in files {
            let path = shelves
                .path_of(file)
                .filter(|path| path.starts_with(&shelves.project) && *path != shelves.project)
                .ok_or_else(|| Refused::NotInTheProject(file.clone()))?;

            paths.insert(path);
        }

        let along: BTreeSet<PathBuf> = paths
            .iter()
            .flat_map(|path| with_the_clips_beside(&[path.clone(), path.clone()]))
            .map(|[path, _]| path)
            .filter(|path| !paths.contains(path) && path.is_dir())
            .collect();
        let goes_with_its_folder = |path: &Path| {
            path.ancestors()
                .skip(1)
                .any(|above| paths.contains(above) || along.contains(above))
        };

        let goes = |paths: &BTreeSet<PathBuf>| -> Vec<Goes> {
            paths
                .iter()
                .filter(|path| !goes_with_its_folder(path))
                .map(|path| Goes {
                    file: shelves.name_in_the_project(path),
                    path: path.clone(),
                })
                .collect()
        };

        Ok(Deleting {
            goes: goes(&paths),
            along: goes(&along),
            named_by: NamedBy::Awaited,
        })
    }

    pub fn would_delete(&self, files: &[String]) -> Result<Deleting, Refused> {
        let deleting = self.what_goes(files)?;
        let shelves = self.shelves()?;
        let document = self.document.as_ref().ok_or(Refused::NoScene)?;
        let opened = absolute(document.path()).unwrap_or_else(|_| document.path().to_owned());

        if let Some(goes) = deleting.all().find(|goes| is_of_the_game_alone(&goes.path)) {
            return Err(Refused::OfTheGame(goes.file.clone()));
        }

        if deleting.all().any(|goes| opened.starts_with(&goes.path)) {
            return Err(Refused::IsOpen);
        }

        let changed = paths_changed_and_not_saved(document, &shelves)
            .into_iter()
            .find(|changed| deleting.all().any(|goes| changed.starts_with(&goes.path)));

        match changed {
            Some(path) => Err(Refused::HasChangesNotSaved(
                shelves.name_in_the_project(&path),
            )),
            None => Ok(deleting),
        }
    }

    fn named_by_the_scene_as_it_stands(&self, deleting: &Deleting) -> Vec<Namer> {
        let Some(document) = self.document.as_ref().filter(|open| open.is_unsaved()) else {
            return Vec::new();
        };
        let Ok(shelves) = self.shelves() else {
            return Vec::new();
        };

        let scene = document.scene();
        let file = shelves.name_in_the_project(
            &absolute(document.path()).unwrap_or_else(|_| document.path().to_owned()),
        );
        let whole = files_named_in(&scene.whole).map(|named| (None, named.file));
        let of_entities = scene.entities.iter().flat_map(|(id, written)| {
            files_named_in(&written.parts)
                .map(|named| named.file)
                .chain(written.from.clone())
                .map(move |file| (Some(id), file))
        });

        let mut known: BTreeMap<String, bool> = BTreeMap::new();

        let mut goes = |file: String| {
            *known.entry(file).or_insert_with_key(|file| {
                shelves
                    .path_of(file)
                    .is_some_and(|path| deleting.all().any(|goes| path.starts_with(&goes.path)))
            })
        };

        whole
            .chain(of_entities)
            .filter_map(|(entity, named)| {
                goes(named).then(|| Namer {
                    at: Where {
                        file: file.clone(),
                        line: None,
                        entity: entity.cloned(),
                    },
                    tie: Tie::Names,
                })
            })
            .collect()
    }

    pub fn who_names(&self, deleting: &Deleting) -> NamedBy {
        if !self.checking.is_as_it_stands() {
            return NamedBy::Awaited;
        }

        let Some(Ok(uses)) = self.checking.known() else {
            return NamedBy::NobodyKnows;
        };

        let mut namers: BTreeSet<Namer> = uses
            .who_names(&deleting.files())
            .into_iter()
            .cloned()
            .collect();

        let not_saved: Vec<Namer> = self
            .named_by_the_scene_as_it_stands(deleting)
            .into_iter()
            .filter(|now| {
                !namers.iter().any(|saved| {
                    (&saved.at.file, &saved.at.entity) == (&now.at.file, &now.at.entity)
                })
            })
            .collect();

        namers.extend(not_saved);

        NamedBy::These(namers.into_iter().collect())
    }

    pub fn deletes(&mut self, goes: &[Goes]) {
        let mut deleted = Vec::new();

        for one in goes {
            let taken = self.trash.takes(&one.path);

            if let Some(thrown) = self.tried(taken) {
                deleted.push(Deleted {
                    file: one.file.clone(),
                    lies: Lies::InTheTrash(thrown),
                });
            }
        }

        let gone: Vec<String> = deleted.iter().map(|one| one.file.clone()).collect();

        if !deleted.is_empty()
            && let Some(document) = &mut self.document
        {
            document.has_thrown_away(Deletion::of(deleted));
        }

        self.closes_what_is_gone();
        self.says_of(are_in_the_trash(&gone));
        self.checks_again();
    }

    pub fn does_what_was_undone(&mut self) {
        let Some(document) = &mut self.document else {
            return;
        };
        let errands = document.take_the_errands();

        for errand in &errands {
            match errand {
                Errand::Move(shift) => self.moves_again(shift),
                Errand::MoveBack(shift) => self.moves_back(shift),
                Errand::PutBack(deletion) => self.puts_back(deletion),
                Errand::ThrowAway(deletion) => self.throws_away_again(deletion),
                Errand::Unmake(made) => self.unmakes(made),
                Errand::Remake(made) => self.remakes(made),
            }
        }

        if !errands.is_empty() {
            self.checks_again();
        }
    }

    fn moves_again(&mut self, shift: &Shift) {
        if self.moves_the_files(&shift.moved) {
            self.writes_the_texts(shift.texts.clone());
            self.follows_the_texts(&shift.texts);
        }
    }

    fn moves_back(&mut self, shift: &Shift) {
        self.writes_the_texts(shift.texts.iter().map(Rewritten::reversed).collect());

        let [from, to] = shift.moved.clone();

        self.moves_the_files(&[to, from]);
        self.follows_the_texts(&shift.texts);
    }

    fn follows_the_texts(&mut self, texts: &[Rewritten]) {
        let written: Vec<_> = texts.iter().map(|text| text.path.clone()).collect();

        if let Some(document) = &mut self.document {
            let followed = document.follows_what_was_written(&written);

            self.tried(followed);
        }
    }

    fn moves_the_files(&mut self, moved: &Moved) -> bool {
        let done = filing::moves(moved);
        let is_moved = self.tried(done).is_some();

        if is_moved && let Some(document) = &mut self.document {
            document.clips_go_along(moved);
        }

        is_moved
    }

    fn writes_the_texts(&mut self, texts: Vec<Rewritten>) {
        let (as_they_were, changed): (Vec<_>, Vec<_>) = texts
            .into_iter()
            .partition(Rewritten::still_holds_what_it_did);

        for text in changed {
            let file = self.shelves().map_or_else(
                |_| text.path.display().to_string(),
                |shelves| shelves.name_in_the_project(&text.path),
            );

            self.messages.say(
                Level::WARN,
                format!("{file} was changed since and is left as it is"),
            );
        }

        let done = filing::rewrites(&as_they_were);

        if self.tried(done).is_some() {
            for text in &as_they_were {
                if self.scripts.of(&text.path).is_some_and(Tab::is_unsaved) {
                    let file = self.shelves().map_or_else(
                        |_| text.path.display().to_string(),
                        |shelves| shelves.name_in_the_project(&text.path),
                    );

                    self.messages.say(
                        Level::WARN,
                        format!(
                            "{file} is changed and not saved; saving it writes over what was made of its imports"
                        ),
                    );
                }
            }
        }
    }

    fn puts_back(&mut self, deletion: &Deletion) {
        let mut back = Vec::new();

        for one in deletion.0.lock().iter_mut().rev() {
            if let Lies::InTheTrash(thrown) = &one.lies
                && self.tried(Trash::gives_back(thrown)).is_some()
            {
                one.lies = Lies::Back(thrown.origin().to_owned());
                back.push(one.file.clone());
            }
        }

        self.says_of(are_back(&back));
    }

    fn throws_away_again(&mut self, deletion: &Deletion) {
        let mut gone = Vec::new();

        for one in deletion.0.lock().iter_mut() {
            if let Lies::Back(path) = &one.lies
                && let Some(thrown) = self.tried(self.trash.takes(path))
            {
                one.lies = Lies::InTheTrash(thrown);
                gone.push(one.file.clone());
            }
        }

        self.closes_what_is_gone();
        self.says_of(are_in_the_trash(&gone));
    }

    fn unmakes(&mut self, made: &Made) {
        let Some((document, place)) = self.document.as_ref().zip(self.is_checked_in()) else {
            return;
        };

        let unmade = made.unmakes(&self.trash, |file, path| {
            is_named_elsewhere(document, (&place, &self.folders), (file, path))
        });

        if let Some(unmade) = self.tried(unmade) {
            let (level, said) = unmade.said();

            self.messages.say(level, said);
            self.closes_what_is_gone();
        }
    }

    fn remakes(&mut self, made: &Made) {
        let remade = made.remakes();

        if let Some(said) = self.tried(remade) {
            self.says_of(said);
        }
    }

    fn says_of(&self, said: Option<String>) {
        if let Some(said) = said {
            self.messages.say(Level::INFO, said);
        }
    }

    fn closes_what_is_gone(&mut self) {
        let is_gone = |bench: &Self, file: &str| {
            let stands = bench.stands_of(file);

            stands.is_none_or(|stands| !is_there(&stands.path))
        };

        if let Some(material) = self.material.clone()
            && is_gone(self, &material)
        {
            self.closes_the_material();
        }

        if let Some(open) = self.noding.open.clone()
            && is_gone(self, &open)
        {
            self.noding.open = None;
        }

        if let Some(open) = self.storying.open.clone()
            && is_gone(self, &open)
        {
            self.storying.closes();
        }
    }
}

#[cfg(test)]
mod tests;
