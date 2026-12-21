use std::{
    env, fs,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use laurus_asset::files;
use laurus_runtime::{Folders, Game, Opened, PrefabFiles};
use laurus_scene::{Id, Registry, Written};
use laurus_script::Scripting;
use serde_json::Value;

use super::{
    refusal::{Near, Refusal, Result},
    seeing::Seeing,
};
use crate::{
    document::Document,
    error::Error,
    files::{Files, Kind},
    log::Messages,
};

const MOST_OPEN: usize = 8;
const HOME: &str = "HOME";
const THE_PROJECT: &str = "the project";

#[derive(Clone, Debug, Default)]
pub struct Halt(Arc<AtomicBool>);

pub struct Open {
    pub scene: String,
    pub document: Document,
    used: u64,
}

pub struct Held {
    pub project: Opened,
    pub folders: Folders,
    pub registry: Registry,
    pub scripting: Scripting,
    pub messages: Messages,
    pub seeing: Seeing,
    open: Vec<Open>,
    uses: u64,
    not_to_say: Vec<(String, &'static str)>,
}

impl Halt {
    pub fn asks(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn goes_on(&self) -> Result<()> {
        if self.is_asked() {
            Err(Refusal::GivenUp)
        } else {
            Ok(())
        }
    }
}

fn within(path: &str) -> Option<String> {
    let mut parts = Vec::new();

    for part in Path::new(path).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part.to_str()?),
            Component::ParentDir | Component::Prefix(_) | Component::RootDir => return None,
        }
    }

    (!parts.is_empty()).then(|| parts.join("/"))
}

fn truly(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|above| fs::symlink_metadata(above).is_ok())
        .and_then(|above| above.canonicalize().ok())
}

fn unsayable(project: &Path, folders: &Folders) -> Vec<(String, &'static str)> {
    let home = env::var_os(HOME)
        .map(PathBuf::from)
        .filter(|home| home.is_absolute());

    let named = [
        (Some(project), THE_PROJECT),
        (Some(folders.sources.as_path()), "sources"),
        (Some(folders.library.as_path()), "library"),
        (Some(folders.settings.as_path()), "settings"),
        (Some(folders.saves.as_path()), "saves"),
        (Some(folders.packs.as_path()), "packs"),
        (home.as_deref(), "~"),
    ];

    let mut unsayable: Vec<(String, &'static str)> = named
        .into_iter()
        .flat_map(|(path, called)| {
            let truly = path.and_then(|path| path.canonicalize().ok());

            path.map(Path::to_owned)
                .into_iter()
                .chain(truly)
                .filter(|path| path.parent().is_some())
                .map(move |path| (path.to_string_lossy().into_owned(), called))
        })
        .collect();

    unsayable.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    unsayable.dedup();
    unsayable
}

impl Held {
    pub fn over(
        project: &Path,
        folders: Folders,
        messages: Messages,
    ) -> crate::error::Result<Self> {
        let runtime = |source| Error::Runtime { source };
        let named = Opened::at(project).map_err(runtime)?;
        let folder =
            named
                .folder
                .canonicalize()
                .map_err(|source| Error::ReadingTheProjectsFolder {
                    path: named.folder.clone(),
                    source,
                })?;

        let project = Opened::at(&folder).map_err(runtime)?;
        let game = Game::default();

        let mut not_to_say = unsayable(&folder, &folders);

        if named.folder.is_absolute() {
            not_to_say.insert(
                0,
                (named.folder.to_string_lossy().into_owned(), THE_PROJECT),
            );
        }

        Ok(Self {
            project,
            registry: game.registry().clone(),
            scripting: game.scripting(),
            folders,
            messages,
            seeing: Seeing::default(),
            open: Vec::new(),
            uses: 0,
            not_to_say,
        })
    }

    pub fn files(&self) -> Files {
        Files::within(&[&self.project.folder])
    }

    pub fn inside(&self, path: &str) -> Result<(String, PathBuf)> {
        let name = within(path).ok_or_else(|| Refusal::OutsideTheProject {
            path: path.to_owned(),
        })?;
        let full = self.project.folder.join(&name);

        if !truly(&full).is_some_and(|truly| truly.starts_with(&self.project.folder)) {
            return Err(Refusal::LinkedOutOfTheProject { path: name });
        }

        Ok((name, full))
    }

    pub fn file(&self, path: &str, kind: Kind) -> Result<(String, PathBuf)> {
        let (name, full) = self.inside(path)?;

        if !files::is_file(&full) {
            let files = self.files();
            let near = Near::to(&name, files.of(kind).map(|found| found.file.as_str()));

            return Err(Refusal::NoSuchFile { path: name, near });
        }

        Ok((name, full))
    }

    pub fn found_from(&self, scene: &str, file: &str) -> Result<String> {
        let name = within(file).ok_or_else(|| Refusal::OutsideTheProject {
            path: file.to_owned(),
        })?;
        let beside = Path::new(scene)
            .parent()
            .map(|folder| folder.join(&name).to_string_lossy().into_owned())
            .filter(|beside| files::is_file(&self.project.folder.join(beside)));

        self.file(beside.as_deref().unwrap_or(&name), Kind::Scene)?;

        Ok(name)
    }

    pub fn leads_to(&self, scene: &str, file: &str) -> Option<PathBuf> {
        let folder = &self.project.folder;

        [folder.join(scene).parent()?.join(file), folder.join(file)]
            .into_iter()
            .find(|path| files::is_file(path))
    }

    pub fn all_open(&self) -> &[Open] {
        &self.open
    }

    pub fn unsaved(&self) -> Vec<&str> {
        self.open
            .iter()
            .filter(|open| open.document.is_unsaved())
            .map(|open| open.scene.as_str())
            .collect()
    }

    fn makes_room(&mut self) -> Result<()> {
        if self.open.len() < MOST_OPEN {
            return Ok(());
        }

        let least_lately_used = self
            .open
            .iter()
            .enumerate()
            .filter(|(_, open)| !open.document.is_unsaved())
            .min_by_key(|(_, open)| open.used)
            .map(|(at, _)| at)
            .ok_or(Refusal::TooManyUnsaved { most: MOST_OPEN })?;

        self.open.remove(least_lately_used);

        Ok(())
    }

    fn opens(&mut self, scene: String, path: &Path) -> Result<Open> {
        let mut prefabs = PrefabFiles::beside(path, &self.folders);

        let written = prefabs.opened(path, &self.registry)?;

        Ok(Open {
            scene,
            document: Document::of(path, written, prefabs, self.registry.clone()),
            used: self.uses,
        })
    }

    pub fn takes(&mut self, scene: &str) -> Result<Open> {
        let (name, path) = self.inside(scene)?;

        self.uses += 1;

        if let Some(at) = self.open.iter().position(|open| open.scene == name) {
            self.open[at]
                .document
                .takes_up_what_was_written_elsewhere()?;

            let mut open = self.open.remove(at);

            open.used = self.uses;

            return Ok(open);
        }

        self.file(scene, Kind::Scene)?;
        self.makes_room()?;
        self.opens(name, &path)
    }

    pub fn puts_back(&mut self, open: Open) {
        self.open.push(open);
    }

    #[cfg(test)]
    pub fn closes_all(&mut self) {
        self.open.clear();
    }

    #[cfg(test)]
    pub fn takes_back_the_last_deed(&mut self) -> bool {
        self.open
            .iter_mut()
            .find(|open| open.document.can_undo().is_some())
            .map(|open| open.document.undo())
            .is_some()
    }

    pub fn without_places_on_this_machine(&self, text: &str) -> String {
        let mut said = text.to_owned();

        for (path, called) in &self.not_to_say {
            if *called == THE_PROJECT {
                said = said.replace(&format!("{path}/"), "");
            }

            said = said.replace(path, called);
        }

        said
    }

    pub fn discreet(&self, value: &mut Value) {
        match value {
            Value::String(text) => *text = self.without_places_on_this_machine(text),
            Value::Array(all) => all.iter_mut().for_each(|one| self.discreet(one)),
            Value::Object(all) => all.values_mut().for_each(|one| self.discreet(one)),
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

pub fn entity_in<'a>(scene: &str, document: &'a Document, id: &Id) -> Result<&'a Written> {
    let entities = &document.scene().entities;

    entities.get(id).ok_or_else(|| Refusal::NoSuchEntity {
        scene: scene.to_owned(),
        id: id.to_string(),
        near: Near::to(id.as_str(), entities.keys().map(Id::as_str)),
    })
}
