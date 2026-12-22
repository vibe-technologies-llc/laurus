#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::mpsc::Receiver,
};

use bevy_ecs::world::{Mut, World};
use laurus_asset::{files, write_whole};
use laurus_scene::Registry;
use laurus_script::{DEFINITIONS, Scripting, Scripts, files_used_by};

use crate::{
    error::{Error, Result},
    net::files::{FilesPlayed, Holds},
    roots::Roots,
    watch::{Eye, Watcher},
};

const MOST_BYTES_OF_A_SCRIPT: u64 = 1 << 20;
const REFERENCE_IN_MARKDOWN: &str = "scripting.md";
const REFERENCE_IN_HTML: &str = "scripting.html";

pub fn scripting(registry: &Registry, scripts: &Scripts) -> Scripting {
    Scripting::of(registry, scripts.verbs())
}

fn written(path: PathBuf, text: &str) -> Result<PathBuf> {
    write_whole(&path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })?;

    Ok(path)
}

pub fn reference_written(scripting: &Scripting, folder: &Path) -> Result<[PathBuf; 2]> {
    Ok([
        written(
            folder.join(REFERENCE_IN_MARKDOWN),
            &scripting.reference_in_markdown(),
        )?,
        written(
            folder.join(REFERENCE_IN_HTML),
            &scripting.reference_in_html(),
        )?,
    ])
}

pub fn definitions_written(scripting: &Scripting, folder: &Path) -> Result<PathBuf> {
    written(folder.join(DEFINITIONS), &scripting.definitions())
}

pub fn definitions_kept(scripting: &Scripting, folder: &Path) -> Result<bool> {
    let path = folder.join(DEFINITIONS);
    let wanted = scripting.definitions();

    if files::read_to_string(&path).is_ok_and(|held| held == wanted) {
        return Ok(false);
    }

    written(path, &wanted).map(|_| true)
}

pub struct ScriptFiles {
    roots: Roots,
    eye: Eye,
    written_again: Receiver<String>,
}

impl ScriptFiles {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            roots,
            eye,
            written_again,
        }
    }

    fn text(&self, file: &str) -> Result<String> {
        let path = self.roots.found(file)?;
        let reading = |source| Error::ReadingAScript {
            path: path.clone(),
            source,
        };

        let bytes = files::bytes_of(&path).map_err(reading)?;

        if bytes > MOST_BYTES_OF_A_SCRIPT {
            return Err(Error::ScriptTooLarge { path, bytes });
        }

        files::read_to_string(&path).map_err(reading)
    }

    pub fn with_all_they_use<'a>(
        &self,
        files: impl IntoIterator<Item = &'a str>,
    ) -> BTreeMap<String, String> {
        let mut texts = BTreeMap::new();
        let mut reached: Vec<String> = files.into_iter().map(str::to_owned).collect();

        while let Some(file) = reached.pop() {
            if !texts.contains_key(&file)
                && let Ok(text) = self.text(&file)
            {
                reached.extend(files_used_by(&text));
                texts.insert(file, text);
            }
        }

        texts
    }

    fn bring(&self, file: &str, world: &mut World) {
        self.eye.on(file);

        let played = world.get_resource::<FilesPlayed>().cloned();
        let scripts = &mut world.resource_mut::<Scripts>();

        let read = self.text(file).and_then(|text| {
            if let Some(played) = played {
                played.holds(file, Holds::AScript, &text);
            }

            scripts
                .read(file, &text)
                .map_err(|source| Error::Script { source })
        });

        match read {
            Ok(()) => tracing::info!(file, "read a script"),

            Err(error) => {
                scripts.is_missing(file);
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a script is left out until it is written again"
                );
            }
        }
    }

    pub fn bring_what_is_asked_for(&mut self, world: &mut World) {
        let written_again: BTreeSet<String> = self.written_again.try_iter().collect();

        for file in &written_again {
            self.bring(file, world);
        }

        loop {
            let wanted =
                world.resource_scope(|world, scripts: Mut<'_, Scripts>| scripts.not_read(world));

            if wanted.is_empty() {
                return;
            }

            for file in &wanted {
                self.bring(file, world);
            }
        }
    }
}
