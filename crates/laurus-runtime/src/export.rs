use std::{
    collections::BTreeSet,
    fs,
    path::{self, Path, PathBuf},
};

use laurus_asset::{Library, Pack, Packing, files};

use crate::{
    cook::{Is, all_cooked, to_cook},
    entry::entry_written,
    error::{Error, Result},
    gathered::{Gathered, named_within},
    project::Opened,
    stage::Folders,
};

pub const COOKED: &str = "cooked";
pub const GAME: &str = "game.laurus";

const LONGEST_NAME: usize = 60;
const NAMELESS: &str = "game";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub folder: PathBuf,
    pub files: usize,
    pub bytes: u64,
    pub missing: BTreeSet<String>,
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

    let library = Library::in_folder(&folders.library);

    let Gathered {
        plain: mut packed,
        models,
        pictures,
        missing,
    } = Gathered::of(&opened, &folders.sources, Some(into))?;

    let all = to_cook(models, pictures);

    for (one, done) in all.iter().zip(all_cooked(&all, &library, |_, _| {})) {
        let shelved = match done {
            Ok(shelved) => shelved,

            Err(error) if matches!(one.is, Is::Picture(_)) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    file = one.named,
                    "a picture of the ground is left out"
                );

                continue;
            }

            Err(error) => return Err(error),
        };

        let beside = match one.is {
            Is::Model => {
                packed.insert(one.named.clone(), shelved.path);

                shelved.textures
            }

            Is::Picture(_) => vec![shelved.path],
        };

        for path in beside {
            if let Some(name) = named_within(library.folder(), &path) {
                packed.insert(format!("{COOKED}/{name}"), path);
            }
        }
    }

    let packed: Vec<Packing> = packed
        .into_iter()
        .map(|(name, from)| Packing { name, from })
        .collect();

    let bytes =
        Pack::written(&into.join(GAME), &packed).map_err(|source| Error::Asset { source })?;
    let runs = into.join(program_of(&opened.project.name));

    fs::copy(program, &runs).map_err(|source| Error::CopyingTheProgram {
        path: runs.clone(),
        source,
    })?;
    entry_written(&opened, into, &runs)?;

    Ok(Exported {
        folder: into.to_owned(),
        files: packed.len(),
        bytes,
        missing,
    })
}
