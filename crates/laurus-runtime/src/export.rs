use std::{
    collections::{BTreeMap, BTreeSet},
    fs, iter,
    path::{self, Path, PathBuf},
};

use laurus_asset::{Library, Pack, Packing, files, imported, links_of};
use laurus_interface::{Picture, Words};
use laurus_scene::{Ground, Model, Registry, Scene, Strewn, Terrain};
use laurus_script::{Script, files_used_by};

use crate::{
    error::{Error, Result},
    game::Game,
    motion::Motion,
    project::Opened,
    roots::Roots,
    sound::Sound,
    stage::Folders,
};

pub const COOKED: &str = "cooked";
pub const GAME: &str = "game.laurus";

const TEXTURES: &str = "textures";
const DEEPEST: usize = 32;
const LONGEST_NAME: usize = 60;
const NAMELESS: &str = "game";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub folder: PathBuf,
    pub files: usize,
    pub bytes: u64,
    pub missing: BTreeSet<String>,
}

struct Export<'a> {
    opened: &'a Opened,
    sources: &'a Path,
    library: Library,
    registry: Registry,
    packed: BTreeMap<String, PathBuf>,
    missing: BTreeSet<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    Scene,
    Model,
    Script,
    Plain,
}

fn kind_of(path: &Path) -> Is {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("gltf" | "glb") => Is::Model,
        Some("toml") => Is::Scene,
        Some("rhai") => Is::Script,
        _ => Is::Plain,
    }
}

fn named_within(folder: &Path, path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = path
        .strip_prefix(folder)
        .ok()?
        .iter()
        .map(|part| part.to_str())
        .collect();

    Some(parts?.join("/"))
}

fn files_in(folder: &Path, but_not: &Path, deep: usize, all: &mut Vec<PathBuf>) -> Result<()> {
    let reading = |source| Error::ReadingAFolder {
        path: folder.to_owned(),
        source,
    };

    for entry in fs::read_dir(folder).map_err(reading)? {
        let entry = entry.map_err(reading)?;
        let path = entry.path();
        let is = entry.file_type().map_err(reading)?;
        let is_hidden = entry.file_name().as_encoded_bytes().starts_with(b".");

        if is_hidden || path == but_not {
            continue;
        }

        if is.is_file() {
            all.push(path);
        } else if is.is_dir() && deep < DEEPEST && !path.join(GAME).is_file() {
            files_in(&path, but_not, deep + 1, all)?;
        }
    }

    Ok(())
}

fn files_asked_for(scene: &Scene) -> BTreeSet<String> {
    scene
        .entities
        .values()
        .flat_map(|entity| {
            let ground = entity.part::<Ground>().unwrap_or_default();
            let strewn = entity.part::<Strewn>().unwrap_or_default();

            [
                entity.part::<Terrain>().map(|terrain| terrain.heights),
                Some(ground.colour),
                Some(ground.relief),
                Some(ground.rough),
                Some(ground.painted),
                Some(strewn.model),
                Some(strewn.painted),
                entity.from.clone(),
                entity.part::<Model>().map(|model| model.file),
                entity.part::<Motion>().map(|motion| motion.clips_of),
                entity.part::<Sound>().map(|sound| sound.file),
                entity.part::<Script>().map(|script| script.file),
                entity.part::<Words>().map(|words| words.font),
                entity.part::<Picture>().map(|picture| picture.file),
            ]
        })
        .flatten()
        .filter(|file| !file.is_empty())
        .collect()
}

impl Export<'_> {
    fn model(&mut self, name: String, path: &Path) -> Result<()> {
        let cooked = imported(path, &self.library).map_err(|source| Error::Asset { source })?;

        for texture in &cooked.it.textures {
            let file = self.library.path_of_texture(texture);

            if let Some(hash) = file.file_name().and_then(|hash| hash.to_str()) {
                self.packed
                    .insert(format!("{COOKED}/{TEXTURES}/{hash}"), file);
            }
        }

        self.packed
            .insert(name, self.library.path_of_model(&cooked.name));

        Ok(())
    }

    fn takes(&mut self, name: String, path: PathBuf) -> Result<()> {
        if self.packed.contains_key(&name) {
            return Ok(());
        }

        match kind_of(&path) {
            Is::Model => self.model(name, &path),

            Is::Scene => {
                let asked_for = files::read_to_string(&path)
                    .ok()
                    .and_then(|text| Scene::read(&text, &self.registry).ok())
                    .map(|scene| files_asked_for(&scene))
                    .unwrap_or_default();

                self.packed.insert(name, path.clone());

                self.takes_what_is_asked_for(&path, asked_for)
            }

            Is::Script => {
                let used = files::read_to_string(&path)
                    .map(|text| files_used_by(&text).into_iter().collect())
                    .unwrap_or_default();

                self.packed.insert(name, path.clone());

                self.takes_what_is_asked_for(&path, used)
            }

            Is::Plain => {
                self.packed.insert(name, path);

                Ok(())
            }
        }
    }

    fn takes_what_is_asked_for(&mut self, by: &Path, asked_for: BTreeSet<String>) -> Result<()> {
        let within_the_project = by
            .ancestors()
            .take_while(|above| *above != self.opened.folder);
        let beside: Vec<Roots> = iter::once(by)
            .chain(within_the_project.skip(1))
            .map(|by| Roots::of(by, Some(self.opened), self.sources))
            .collect();

        for file in asked_for {
            let found = beside.iter().find_map(|roots| roots.found(&file).ok());

            match found {
                Some(path) if path.starts_with(&self.opened.folder) => {}
                Some(path) => self.takes(file, path)?,

                None => {
                    self.missing.insert(file);
                }
            }
        }

        Ok(())
    }
}

fn program_of(name: &str) -> String {
    let short: String = name.chars().take(LONGEST_NAME).collect();

    let words: Vec<String> = short
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();

    if words.is_empty() {
        NAMELESS.to_owned()
    } else {
        words.join("-")
    }
}

pub fn packed_beside(program: &Path) -> Option<PathBuf> {
    let pack = program.parent()?.join(GAME);

    pack.is_file().then_some(pack)
}

pub fn exported(
    project: &Path,
    into: &Path,
    folders: &Folders,
    program: &Path,
) -> Result<Exported> {
    let absolute = |path: &Path| {
        path::absolute(path).map_err(|source| Error::ReadingAFolder {
            path: path.to_owned(),
            source,
        })
    };
    let into = &absolute(into)?;

    let opened = Opened::at(&absolute(project)?)?;
    let first = opened.first_scene()?;

    if !files::is_file(&first) {
        return Err(Error::NoSuchFile { path: first });
    }

    let mut found = Vec::new();

    files_in(&opened.folder, into, 0, &mut found)?;
    found.sort();

    let mut linked = BTreeSet::new();

    for model in found.iter().filter(|path| kind_of(path) == Is::Model) {
        linked.extend(links_of(model).map_err(|source| Error::Asset { source })?);
    }

    found.retain(|path| !linked.contains(path));

    let mut export = Export {
        opened: &opened,
        sources: &folders.sources,
        library: Library::in_folder(&folders.library),
        registry: Game::default().registry().clone(),
        packed: BTreeMap::new(),
        missing: BTreeSet::new(),
    };

    for path in found {
        if let Some(name) = named_within(&opened.folder, &path) {
            export.takes(name, path)?;
        }
    }

    let Export {
        packed, missing, ..
    } = export;
    let packed: Vec<Packing> = packed
        .into_iter()
        .map(|(name, from)| Packing { name, from })
        .collect();

    let bytes =
        Pack::written(&into.join(GAME), &packed).map_err(|source| Error::Asset { source })?;
    let runs = into.join(program_of(&opened.project.name));

    fs::copy(program, &runs).map_err(|source| Error::CopyingTheProgram { path: runs, source })?;

    Ok(Exported {
        folder: into.to_owned(),
        files: packed.len(),
        bytes,
        missing,
    })
}
