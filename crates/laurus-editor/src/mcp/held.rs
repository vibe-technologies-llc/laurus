use std::{
    collections::BTreeSet,
    env,
    path::{Path, PathBuf},
};

use laurus_runtime::{
    Folders, Game, Opened, PrefabFiles, Stops, is_a_mods_folder, looks_again_at_what_it_changes,
};
use laurus_scene::{Id, Registry, Written};
use laurus_script::Scripting;
use serde_json::Value;

use super::{
    ground::Ground,
    modding::lays_its_game_beneath,
    refusal::{Near, Refusal, Result},
    seeing::Seeing,
};
use crate::{document::Document, error::Error, files::Kind, log::Messages};

const MOST_OPEN: usize = 8;
const HOME: &str = "HOME";
const THE_PROJECT: &str = "the project";
const THE_GAME: &str = "the game";

#[derive(Clone, Debug, Default)]
pub struct Halt(Stops);

pub struct Open {
    pub scene: String,
    pub document: Document,
    used: u64,
}

pub struct Held {
    pub project: Opened,
    pub modded: Option<Opened>,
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
        self.0.asks();
    }

    pub fn is_asked(&self) -> bool {
        self.0.is_asked()
    }

    pub const fn stops(&self) -> &Stops {
        &self.0
    }

    pub fn goes_on(&self) -> Result<()> {
        if self.is_asked() {
            Err(Refusal::GivenUp)
        } else {
            Ok(())
        }
    }
}

fn unsayable(
    project: &Path,
    folders: &Folders,
    game: Option<&Path>,
) -> Vec<(String, &'static str)> {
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
        (game, THE_GAME),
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
        over: Option<&Path>,
        folders: Folders,
        messages: Messages,
    ) -> crate::error::Result<Self> {
        let runtime = |source| Error::Runtime {
            source: Box::new(source),
        };
        let canonical = |path: &Path| {
            path.canonicalize()
                .map_err(|source| Error::ReadingTheProjectsFolder {
                    path: path.to_owned(),
                    source,
                })
        };
        let game = Game::default();

        let project = if is_a_mods_folder(project) {
            canonical(project)?
        } else {
            project.to_owned()
        };
        let modded = lays_its_game_beneath(&project, over, (&folders, game.registry()), &messages)?;
        let named = Opened::at(&project).map_err(runtime)?;
        let folder = canonical(&named.folder)?;

        let project = Opened::at(&folder).map_err(runtime)?;
        let game_at = modded.as_ref().map(|(at, _)| at.as_path());

        let mut not_to_say = unsayable(&folder, &folders, game_at);

        if named.folder.is_absolute() {
            not_to_say.insert(
                0,
                (named.folder.to_string_lossy().into_owned(), THE_PROJECT),
            );
        }

        Ok(Self {
            project,
            modded: modded.map(|(_, modded)| modded.project),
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

    pub fn looks_again(&self) {
        looks_again_at_what_it_changes(&self.project.folder);
    }

    pub fn ground(&self) -> Ground {
        Ground {
            folder: self.project.folder.clone(),
            messages: self.messages.clone(),
        }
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

    pub fn unsaved_files(&self) -> Vec<String> {
        let relative = |path: &Path| {
            path.strip_prefix(&self.project.folder)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned()
        };
        let mut files = BTreeSet::new();

        for open in self.open.iter().filter(|open| open.document.is_unsaved()) {
            let document = &open.document;

            files.insert(open.scene.clone());
            files.extend(
                document
                    .changed_prefabs()
                    .iter()
                    .map(|drafted| relative(&drafted.stands.path)),
            );
            files.extend(
                document
                    .changed_clips()
                    .iter()
                    .map(|clip| relative(&clip.path)),
            );
            files.extend(
                document
                    .changed_pictures()
                    .into_iter()
                    .map(|drawn| drawn.file),
            );
        }

        files.into_iter().collect()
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
        let ground = self.ground();
        let (name, path) = ground.inside(scene)?;

        self.uses += 1;

        if let Some(at) = self.open.iter().position(|open| open.scene == name) {
            self.open[at]
                .document
                .takes_up_what_was_written_elsewhere()?;

            let mut open = self.open.remove(at);

            open.used = self.uses;

            return Ok(open);
        }

        ground.file(scene, Kind::Scene)?;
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
