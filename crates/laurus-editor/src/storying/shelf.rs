use std::{
    collections::BTreeMap,
    path::Path,
    time::{Duration, Instant, SystemTime},
};

use laurus_scene::{StoryFile, story::Does};

use crate::{
    bench::Bench,
    document::OwnFile,
    files::{Kind, is_a_story},
};

const LOOKS_AGAIN_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfAStory {
    pub cast: String,
    pub lines: usize,
    pub answers: usize,
    pub is_misread: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Is {
    Story(OfAStory),
    Cast,
}

#[derive(Default)]
pub struct Shelf {
    looked_at: Option<(Instant, u64)>,
    read: BTreeMap<String, (Option<SystemTime>, Is)>,
}

impl OfAStory {
    pub fn of(story: &StoryFile) -> Self {
        let mut counted = Self {
            cast: story.cast.clone(),
            ..Self::default()
        };

        for node in story.nodes.values() {
            match &node.does {
                Does::Talk { lines, .. } => counted.lines += lines.len(),

                Does::Question { answers, .. } => {
                    counted.lines += 1;
                    counted.answers += answers.len();
                }

                _ => {}
            }
        }

        counted
    }
}

fn is(path: &Path) -> Is {
    if !is_a_story(path) {
        return Is::Cast;
    }

    Is::Story(<StoryFile as OwnFile>::read(path).map_or(
        OfAStory {
            is_misread: true,
            ..OfAStory::default()
        },
        |story| OfAStory::of(&story),
    ))
}

impl Shelf {
    pub fn stories(&self) -> impl Iterator<Item = (&str, &OfAStory)> {
        self.read.iter().filter_map(|(file, (_, is))| match is {
            Is::Story(counted) => Some((file.as_str(), counted)),
            Is::Cast => None,
        })
    }

    pub fn casts(&self) -> impl Iterator<Item = &str> {
        self.read
            .iter()
            .filter(|(_, (_, is))| *is == Is::Cast)
            .map(|(file, _)| file.as_str())
    }
}

impl Bench {
    pub fn looks_over_the_stories(&mut self) {
        let revision = self.files.revision();
        let is_fresh = self
            .storying
            .shelf
            .looked_at
            .is_some_and(|(at, of)| of == revision && at.elapsed() < LOOKS_AGAIN_EVERY);

        if is_fresh {
            return;
        }

        let files: Vec<String> = self
            .files
            .of(Kind::Story)
            .map(|found| found.file.clone())
            .collect();
        let mut read = BTreeMap::new();

        for file in files {
            let Some(stands) = self.stands_of(&file) else {
                continue;
            };
            let held = self
                .document
                .as_ref()
                .and_then(|document| document.story(&file));

            let known = match held {
                Some(story) => (None, Is::Story(OfAStory::of(story))),

                None => {
                    let changed = stands
                        .path
                        .metadata()
                        .and_then(|about| about.modified())
                        .ok();

                    self.storying
                        .shelf
                        .read
                        .get(&file)
                        .filter(|(at, _)| at.is_some() && *at == changed)
                        .cloned()
                        .unwrap_or_else(|| (changed, is(&stands.path)))
                }
            };

            read.insert(file, known);
        }

        self.storying.shelf = Shelf {
            looked_at: Some((Instant::now(), revision)),
            read,
        };
    }

    pub fn casts_there(&mut self) -> Vec<String> {
        self.looks_over_the_stories();
        self.storying.shelf.casts().map(str::to_owned).collect()
    }
}
