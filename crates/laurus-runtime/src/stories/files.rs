use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
};

use bevy_ecs::resource::Resource;
use laurus_asset::files;
use laurus_scene::{CastFile, StoryFile};
use parking_lot::Mutex;

use crate::{
    error::{Error, Result},
    net::files::{FilesPlayed, Holds},
    roots::Roots,
    watch::{Eye, Watcher},
};

const MOST_BYTES_OF_A_STORY: u64 = 4 << 20;

#[derive(Clone, Default)]
pub struct StoryDrafts(Arc<Mutex<Drafted>>);

#[derive(Default)]
struct Drafted {
    stories: BTreeMap<String, Arc<StoryFile>>,
    casts: BTreeMap<String, Arc<CastFile>>,
}

#[derive(Default, Resource)]
pub struct StoryFiles {
    within: Option<Within>,
    drafts: StoryDrafts,
    stories: BTreeMap<String, Option<Arc<StoryFile>>>,
    casts: BTreeMap<String, Option<Arc<CastFile>>>,
}

struct Within {
    roots: Roots,
    eye: Eye,
    written_again: Mutex<Receiver<String>>,
}

fn text_at(path: &Path) -> Result<String> {
    let reading = |source| Error::ReadingAStory {
        path: path.to_owned(),
        source,
    };

    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_STORY {
        return Err(Error::StoryTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    files::read_to_string(path).map_err(reading)
}

impl Within {
    fn read<T>(
        &self,
        file: &str,
        (played, holds): (Option<&FilesPlayed>, Holds),
        read: impl FnOnce(&str) -> laurus_scene::Result<T>,
    ) -> Result<(PathBuf, T)> {
        self.eye.on(file);

        let path = self.roots.found(file)?;
        let text = text_at(&path)?;

        if let Some(played) = played {
            played.holds(file, holds, &text);
        }

        match read(&text) {
            Ok(read) => Ok((path, read)),
            Err(source) => Err(Error::Story { path, source }),
        }
    }
}

fn or_said<T>(file: &str, read: Result<(PathBuf, T)>) -> Option<(PathBuf, Arc<T>)> {
    read.inspect_err(|error| {
        tracing::error!(
            error = error as &dyn std::error::Error,
            file,
            "a story or its cast is left out until it is written again"
        );
    })
    .ok()
    .map(|(path, read)| (path, Arc::new(read)))
}

fn drafts<File>(drafted: &mut BTreeMap<String, Arc<File>>, file: &str, draft: Option<File>) {
    match draft {
        Some(draft) => drafted.insert(file.to_owned(), Arc::new(draft)),
        None => drafted.remove(file),
    };
}

impl StoryDrafts {
    pub fn drafts_a_story(&self, file: &str, draft: Option<StoryFile>) {
        drafts(&mut self.0.lock().stories, file, draft);
    }

    pub fn drafts_a_cast(&self, file: &str, draft: Option<CastFile>) {
        drafts(&mut self.0.lock().casts, file, draft);
    }

    fn story(&self, file: &str) -> Option<Arc<StoryFile>> {
        self.0.lock().stories.get(file).cloned()
    }

    fn cast(&self, file: &str) -> Option<Arc<CastFile>> {
        self.0.lock().casts.get(file).cloned()
    }
}

impl StoryFiles {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            within: Some(Within {
                roots,
                eye,
                written_again: Mutex::new(written_again),
            }),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn drafted_by(mut self, drafts: &StoryDrafts) -> Self {
        self.drafts = drafts.clone();
        self
    }

    #[cfg(test)]
    pub fn holds(&mut self, file: &str, story: StoryFile) {
        self.stories.insert(file.to_owned(), Some(Arc::new(story)));
    }

    #[cfg(test)]
    pub fn holds_a_cast(&mut self, file: &str, cast: CastFile) {
        self.casts.insert(file.to_owned(), Some(Arc::new(cast)));
    }

    pub fn follows_its_files(&mut self) {
        let written_again: Vec<String> = self
            .within
            .iter()
            .flat_map(|within| within.written_again.lock().try_iter().collect::<Vec<_>>())
            .collect();

        for file in &written_again {
            self.stories.remove(file);
            self.casts.remove(file);
        }
    }

    pub fn story(&mut self, file: &str, played: Option<&FilesPlayed>) -> Option<Arc<StoryFile>> {
        if let Some(draft) = self.drafts.story(file) {
            self.stories.remove(file);

            return Some(draft);
        }

        if let Some(known) = self.stories.get(file) {
            return known.clone();
        }

        let within = self.within.as_ref()?;
        let read = or_said(
            file,
            within.read(file, (played, Holds::AStory), StoryFile::read),
        );

        let story = read.map(|(path, story)| {
            for fault in story.faults() {
                tracing::warn!(story = %path.display(), "{fault}");
            }

            story
        });

        self.stories.insert(file.to_owned(), story.clone());

        story
    }

    pub fn cast(&mut self, file: &str, played: Option<&FilesPlayed>) -> Option<Arc<CastFile>> {
        if file.is_empty() {
            return None;
        }

        if let Some(draft) = self.drafts.cast(file) {
            self.casts.remove(file);

            return Some(draft);
        }

        if let Some(known) = self.casts.get(file) {
            return known.clone();
        }

        let within = self.within.as_ref()?;
        let cast = or_said(
            file,
            within.read(file, (played, Holds::ACast), CastFile::read),
        )
        .map(|(_, cast)| cast);

        self.casts.insert(file.to_owned(), cast.clone());

        cast
    }
}
