#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
};

use bevy_ecs::world::{Mut, World};
use laurus_asset::{files, write_whole};
use laurus_scene::Registry;
use laurus_script::{DEFINITIONS, Scripting, Scripts, files_used_by};

use crate::{
    error::{Error, Result},
    named::scripts::tables_named_in,
    net::files::{FilesPlayed, Holds},
    project_tables::ProjectTables,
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

fn brings_the_tables_named_in(file: &str, world: &mut World) {
    let named = world
        .resource::<Scripts>()
        .text_of(file)
        .map(|text| tables_named_in(&text))
        .unwrap_or_default();
    let played = world.get_resource::<FilesPlayed>().cloned();

    if let Some(mut tables) = world.get_resource_mut::<ProjectTables>() {
        tables.brings(named.iter().map(String::as_str), played.as_ref());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IsWritten {
    AsItWas,
    Otherwise,
}

pub struct ScriptFiles {
    roots: Roots,
    eye: Eye,
    written_again: Receiver<String>,
    to_take_up: BTreeSet<String>,
    left_out: BTreeMap<String, Error>,
    as_they_were: BTreeMap<String, Arc<str>>,
}

impl ScriptFiles {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            roots,
            eye,
            written_again,
            to_take_up: BTreeSet::new(),
            left_out: BTreeMap::new(),
            as_they_were: BTreeMap::new(),
        }
    }

    pub(crate) fn reads_as_they_were(&mut self, texts: BTreeMap<String, Arc<str>>) {
        self.as_they_were = texts;
    }

    pub fn take_what_was_left_out(&mut self) -> BTreeMap<String, Error> {
        mem::take(&mut self.left_out)
    }

    pub fn has_rewritten_any_of(&mut self, files: &[String]) -> bool {
        self.to_take_up.extend(self.written_again.try_iter());

        files.iter().any(|file| self.to_take_up.contains(file))
    }

    pub fn text(&self, file: &str) -> Result<String> {
        if let Some(text) = self.as_they_were.get(file) {
            return Ok(text.to_string());
        }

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

    fn bring(&mut self, file: &str, world: &mut World) -> IsWritten {
        self.eye.on(file);

        let played = world.get_resource::<FilesPlayed>().cloned();
        let scripts = &mut world.resource_mut::<Scripts>();
        let before = scripts.text_of(file);

        let read = self.text(file).and_then(|text| {
            if let Some(played) = played {
                played.holds(file, Holds::AScript, &text);
            }

            scripts
                .read(file, &text)
                .map_err(|source| Error::Script { source })
        });

        match read {
            Ok(()) => {
                self.left_out.remove(file);
                tracing::info!(file, "read a script");
            }

            Err(error) => {
                scripts.is_missing(file);
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a script is left out until it is written again"
                );
                self.left_out.insert(file.to_owned(), error);
            }
        }

        let is_written = if before
            .is_some_and(|before| scripts.text_of(file).is_some_and(|now| now != before))
        {
            IsWritten::Otherwise
        } else {
            IsWritten::AsItWas
        };

        brings_the_tables_named_in(file, world);

        is_written
    }

    pub fn bring_what_is_asked_for(&mut self, world: &mut World) -> BTreeSet<String> {
        let mut written_again = mem::take(&mut self.to_take_up);

        written_again.extend(self.written_again.try_iter());
        written_again.retain(|file| self.bring(file, world) == IsWritten::Otherwise);

        loop {
            let wanted =
                world.resource_scope(|world, scripts: Mut<'_, Scripts>| scripts.not_read(world));

            if wanted.is_empty() {
                return written_again;
            }

            for file in &wanted {
                self.bring(file, world);
            }
        }
    }
}
