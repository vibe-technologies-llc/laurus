#[cfg(test)]
mod tests;

use std::{
    collections::BTreeMap,
    slice,
    sync::{Arc, mpsc::Receiver},
};

use bevy_ecs::resource::Resource;
use laurus_asset::{Film, Goes, Tag, film_at};
use laurus_scene::{Clip, SHARE_OF_A_FRAME_FORGIVEN};
use parking_lot::Mutex;

use crate::{
    error::{Error, Result},
    roots::Roots,
    watch::{Eye, Watcher},
};

pub const CLIP_OF_ALL_FRAMES: &str = "all";
const MOST_FILMS_KEPT: usize = 1024;
const MILLISECONDS_A_SECOND: f64 = 1000.0;

type Kept = Option<Arc<[Arc<TaggedClip>]>>;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    frame: u32,
    begins: u64,
    reached_at: f64,
}

#[derive(Debug, PartialEq)]
pub struct TaggedClip {
    name: String,
    steps: Vec<Step>,
    round: u64,
    ends: Option<End>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct End {
    lasts: u64,
    reached_at: f64,
    on: u32,
}

#[derive(Clone, Debug)]
pub enum Played {
    Written(Clip),
    Tagged(Arc<TaggedClip>),
}

struct Within {
    roots: Roots,
    eye: Eye,
    written_again: Mutex<Receiver<String>>,
}

#[derive(Default, Resource)]
pub struct TagsOfFiles {
    within: Option<Within>,
    kept: BTreeMap<String, Kept>,
}

fn frames_of_a_round(tag: &Tag) -> Vec<u32> {
    let forward = tag.from..=tag.to;
    let between = tag.from + 1..tag.to;

    match tag.goes {
        Goes::Forward => forward.collect(),
        Goes::Backward => forward.rev().collect(),
        Goes::ToAndFro => forward.chain(between.rev()).collect(),
        Goes::FroAndTo => forward.rev().chain(between).collect(),
    }
}

fn frames_shown_in(tag: &Tag, times: u32) -> u64 {
    let across = u64::from(tag.to - tag.from + 1);
    let times = u64::from(times);

    match tag.goes {
        Goes::Forward | Goes::Backward => across * times,
        Goes::ToAndFro | Goes::FroAndTo => across + (times - 1) * (across - 1).max(1),
    }
}

impl TaggedClip {
    fn of(tag: &Tag, milliseconds: &[u32]) -> Self {
        let lasts_for = |frame: u32| {
            milliseconds
                .get(frame as usize)
                .map_or(1, |lasts| u64::from((*lasts).max(1)))
        };
        let forgiven = |milliseconds: u64| milliseconds as f64 * SHARE_OF_A_FRAME_FORGIVEN;
        let frames = frames_of_a_round(tag);

        let mut steps = Vec::with_capacity(frames.len());
        let mut begins = 0;
        let mut early = 0.0;

        for frame in frames {
            steps.push(Step {
                frame,
                begins,
                reached_at: begins as f64 - early,
            });
            begins += lasts_for(frame);
            early = forgiven(lasts_for(frame));
        }

        let round = begins;
        let ends = tag.times.filter(|times| *times > 0).map(|times| {
            let shown = frames_shown_in(tag, times);
            let in_a_round = steps.len() as u64;

            let last = steps[((shown - 1) % in_a_round) as usize];
            let lasts = (shown - 1) / in_a_round * round + last.begins + lasts_for(last.frame);

            End {
                lasts,
                reached_at: lasts as f64 - forgiven(lasts_for(last.frame)),
                on: last.frame,
            }
        });

        Self {
            name: tag.name.clone(),
            steps,
            round,
            ends,
        }
    }

    fn frame_at(&self, seconds: f32) -> u32 {
        let passed = f64::from(seconds.max(0.0)) * MILLISECONDS_A_SECOND;

        if let Some(end) = self.ends.filter(|end| passed >= end.reached_at) {
            return end.on;
        }

        let along = passed % self.round as f64;
        let begins_again_at = self.steps.last().map_or(0.0, |last| {
            let lasts = self.round - last.begins;

            self.round as f64 - lasts as f64 * SHARE_OF_A_FRAME_FORGIVEN
        });

        if along >= begins_again_at {
            return self.steps[0].frame;
        }

        let reached = self.steps.partition_point(|step| step.reached_at <= along);

        self.steps[reached.saturating_sub(1)].frame
    }

    fn has_ended_at(&self, seconds: f32) -> bool {
        self.ends
            .is_some_and(|end| f64::from(seconds) * MILLISECONDS_A_SECOND >= end.reached_at)
    }

    fn seconds(&self) -> f32 {
        let lasts = self.ends.map_or(self.round, |end| end.lasts);

        (lasts as f64 / MILLISECONDS_A_SECOND) as f32
    }
}

impl Played {
    pub fn name(&self) -> &str {
        match self {
            Self::Written(clip) => &clip.name,
            Self::Tagged(clip) => &clip.name,
        }
    }

    pub fn loops(&self) -> bool {
        match self {
            Self::Written(clip) => clip.loops,
            Self::Tagged(clip) => clip.ends.is_none(),
        }
    }

    pub fn frame_at(&self, seconds: f32) -> u32 {
        match self {
            Self::Written(clip) => clip.frame_at(seconds),
            Self::Tagged(clip) => clip.frame_at(seconds),
        }
    }

    pub fn has_ended_at(&self, seconds: f32) -> bool {
        match self {
            Self::Written(clip) => clip.has_ended_at(seconds),
            Self::Tagged(clip) => clip.has_ended_at(seconds),
        }
    }

    pub fn seconds(&self) -> f32 {
        match self {
            Self::Written(clip) => clip.seconds(),
            Self::Tagged(clip) => clip.seconds(),
        }
    }
}

pub fn clips_in(film: &Film) -> Vec<Arc<TaggedClip>> {
    let of_all_frames = Tag {
        name: CLIP_OF_ALL_FRAMES.to_owned(),
        from: 0,
        to: film.frames() - 1,
        goes: Goes::Forward,
        times: None,
    };
    let tags = if film.tags.is_empty() {
        slice::from_ref(&of_all_frames)
    } else {
        &film.tags[..]
    };

    tags.iter()
        .filter(|tag| !tag.name.is_empty())
        .map(|tag| Arc::new(TaggedClip::of(tag, &film.milliseconds)))
        .collect()
}

impl Within {
    fn read(&self, file: &str) -> Result<Arc<[Arc<TaggedClip>]>> {
        let path = self.roots.found(file)?;
        let film = film_at(&path).map_err(|source| Error::Asset { source })?;

        for (at, tag) in film.tags.iter().enumerate() {
            if film.tags[..at].iter().any(|before| before.name == tag.name) {
                tracing::warn!(
                    file,
                    tag = tag.name,
                    "two tags have one name, and the first of them is played"
                );
            }
        }

        Ok(clips_in(&film).into())
    }

    fn read_or_told(&self, file: &str) -> Kept {
        self.read(file)
            .inspect_err(|error| {
                tracing::error!(
                    error = error as &dyn std::error::Error,
                    file,
                    "the tags of a file of Aseprite cannot be read"
                );
            })
            .ok()
    }
}

impl TagsOfFiles {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            within: Some(Within {
                roots,
                eye,
                written_again: Mutex::new(written_again),
            }),
            kept: BTreeMap::new(),
        }
    }

    pub fn follows_its_files(&mut self) -> bool {
        let Some(within) = &self.within else {
            return false;
        };
        let written_again: Vec<String> = within.written_again.lock().try_iter().collect();
        let mut are_others = false;

        for file in written_again {
            if let Some(kept) = self.kept.get_mut(&file)
                && let Some(clips) = within.read_or_told(&file)
            {
                *kept = Some(clips);
                are_others = true;
            }
        }

        are_others
    }

    pub fn clip_named(&mut self, file: &str, name: &str) -> Option<Arc<TaggedClip>> {
        if !self.kept.contains_key(file) {
            let within = self.within.as_ref()?;

            if self.kept.len() == MOST_FILMS_KEPT {
                self.kept.clear();
            }

            within.eye.on(file);
            self.kept.insert(file.to_owned(), within.read_or_told(file));
        }

        self.kept
            .get(file)?
            .as_ref()?
            .iter()
            .find(|clip| clip.name == name)
            .cloned()
    }
}
