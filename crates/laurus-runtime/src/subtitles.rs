use std::{
    collections::{HashMap, HashSet},
    env,
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_asset::files;
use laurus_core::span;
use laurus_interface::{Interface, Language, Panel, Rect, Speech, Words};
use laurus_video::{MOST_BYTES_OF_SUBTITLES, Subtitles};

use crate::{
    cutscenes::SaidIn,
    error::{Error, Result},
    interface::says_what_is_not_said,
    roots::Roots,
    settings::{language_of_the_system, languages},
    speech::is_spoken_in,
};

pub const EXTENSION: &str = "vtt";
const SPOKEN_IN: [&str; 7] = ["ogg", "opus", "wav", "flac", "mp3", "webm", "mkv"];

const QUIETEST_SUBTITLED: f32 = -20.0;
const MOST_SAID_AT_ONCE: usize = 3;
const LONGEST_WAIT: Duration = Duration::from_secs(10);
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(1);
const SIZE: f32 = 40.0;
const INK: [f32; 3] = [1.0; 3];
const BACKING: [f32; 3] = [0.0; 3];
const BACKING_OPACITY: f32 = 0.66;
const SHARE_OF_THE_SCREEN: f32 = 0.8;
const ABOVE_THE_BOTTOM: f32 = 54.0;
const BETWEEN: f32 = 10.0;
const AROUND_THE_WORDS: f32 = 12.0;
const ROUND: f32 = 8.0;
const BOTTOM: &str = "bottom";
const MIDDLE: &str = "middle";
const DOWN: &str = "down";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HeardFrom {
    Everywhere,
    At { at: DVec3, decibels: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Speaking {
    pub file: String,
    pub seconds: f64,
    pub heard: HeardFrom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Asked {
    pub on: bool,
    pub larger: f32,
    pub language: Option<&'static str>,
}

#[derive(Debug, Default)]
pub(crate) struct Subtitled {
    said: Vec<(Option<&'static str>, Subtitles)>,
}

enum Held {
    Looking,
    Here(Arc<Subtitled>),
}

type WasFound = (String, Subtitled);

pub(crate) struct Captions {
    roots: Roots,
    held: HashMap<String, Held>,
    says: Sender<WasFound>,
    said: Receiver<WasFound>,
    of_the_system: Option<&'static str>,
    shown: Vec<String>,
    larger: f32,
    world: World,
    root: Option<Entity>,
    words: Vec<Entity>,
}

fn stem_of(file: &str) -> &str {
    match file.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && !extension.contains('/') => stem,
        _ => file,
    }
}

pub fn may_be_subtitled(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, extension)| SPOKEN_IN.contains(&extension.to_ascii_lowercase().as_str()))
}

pub fn names_beside(file: &str) -> impl Iterator<Item = (Option<&'static str>, String)> {
    let stem = stem_of(file).to_owned();

    std::iter::once(None)
        .chain(languages().iter().copied().map(Some))
        .map(move |language| {
            let name = match language {
                Some(language) => format!("{stem}.{language}.{EXTENSION}"),
                None => format!("{stem}.{EXTENSION}"),
            };

            (language, name)
        })
}

fn read(roots: &Roots, name: &str) -> Option<Result<Subtitles>> {
    let path = roots.found(name).ok()?;
    let reading = |source| Error::ReadingSubtitles {
        path: path.clone(),
        source,
    };

    let read = files::bytes_of(&path)
        .map_err(reading)
        .and_then(|bytes| {
            if bytes > MOST_BYTES_OF_SUBTITLES as u64 {
                return Err(Error::SubtitlesTooLarge {
                    path: path.clone(),
                    bytes,
                });
            }

            files::read_to_string(&path).map_err(reading)
        })
        .and_then(|text| {
            Subtitles::read(&text).map_err(|source| Error::Subtitles {
                path: path.clone(),
                source,
            })
        });

    Some(read)
}

impl Subtitled {
    pub fn found_beside(roots: &Roots, file: &str) -> Self {
        let said = names_beside(file)
            .filter_map(|(language, name)| match read(roots, &name)? {
                Ok(subtitles) => Some((language, subtitles)),

                Err(error) => {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "subtitles are left out"
                    );

                    None
                }
            })
            .collect();

        Self { said }
    }

    pub fn in_language(&self, wanted: Option<&str>) -> Option<&Subtitles> {
        let of = |language: Option<&str>| {
            self.said
                .iter()
                .find(|(said_in, _)| *said_in == language)
                .map(|(_, subtitles)| subtitles)
        };

        wanted
            .and_then(|wanted| of(Some(wanted)))
            .or_else(|| of(None))
            .or_else(|| self.said.first().map(|(_, subtitles)| subtitles))
    }
}

impl HeardFrom {
    fn loudness(self, ears: DVec3) -> f32 {
        match self {
            Self::Everywhere => f32::INFINITY,

            Self::At { at, decibels } => {
                let metres = at.distance(ears).max(1.0) as f32;

                decibels - 20.0 * metres.log10()
            }
        }
    }
}

impl Captions {
    pub fn within(roots: Roots) -> Self {
        let (says, said) = channel();
        let mut world = World::new();

        world.insert_resource(Interface::default());

        Self {
            roots,
            held: HashMap::new(),
            says,
            said,
            of_the_system: language_of_the_system(|variable| env::var(variable).ok()),
            shown: Vec::new(),
            larger: 1.0,
            world,
            root: None,
            words: Vec::new(),
        }
    }

    fn takes_what_was_found(&mut self) {
        while let Ok((file, subtitled)) = self.said.try_recv() {
            self.held.insert(file, Held::Here(Arc::new(subtitled)));
        }
    }

    fn subtitled(&mut self, file: &str) -> Option<Arc<Subtitled>> {
        match self.held.get(file) {
            Some(Held::Here(subtitled)) => Some(Arc::clone(subtitled)),
            Some(Held::Looking) => None,

            None => {
                let (roots, says, file) = (self.roots.clone(), self.says.clone(), file.to_owned());

                self.held.insert(file.clone(), Held::Looking);
                rayon::spawn(move || {
                    let _reads = span("read subtitles");
                    let subtitled = Subtitled::found_beside(&roots, &file);

                    says.send((file, subtitled)).ok();
                });

                None
            }
        }
    }

    pub fn are_said_in(&self, language: Language) -> bool {
        self.held.values().any(|held| match held {
            Held::Looking => false,
            Held::Here(subtitled) => subtitled
                .said
                .iter()
                .any(|(said_in, _)| *said_in == Some(language)),
        })
    }

    pub fn follow(
        &mut self,
        (speaking, lines): (&[Speaking], &[SaidIn]),
        ears: DVec3,
        asked: Asked,
        speech: &Speech,
    ) {
        self.takes_what_was_found();
        is_spoken_in(&mut self.world, speech.clone());

        let mut said: Vec<(f32, String)> = Vec::new();

        for one in speaking {
            let Some(subtitled) = self.subtitled(&one.file) else {
                continue;
            };
            let loudness = one.heard.loudness(ears);

            if !asked.on || loudness < QUIETEST_SUBTITLED {
                continue;
            }

            let Some(subtitles) = subtitled.in_language(asked.language.or(self.of_the_system))
            else {
                continue;
            };

            said.extend(
                subtitles
                    .at(one.seconds)
                    .into_iter()
                    .map(|cue| (loudness, cue.plain()))
                    .filter(|(_, says)| !says.trim().is_empty()),
            );
        }

        said.extend(
            lines
                .iter()
                .filter(|line| (asked.on || line.always) && !line.says.trim().is_empty())
                .map(|line| (f32::INFINITY, line.says.clone())),
        );

        let mut seen = HashSet::new();

        said.sort_by(|one, other| other.0.total_cmp(&one.0).then_with(|| one.1.cmp(&other.1)));
        said.retain(|(_, says)| seen.insert(says.clone()));
        said.truncate(MOST_SAID_AT_ONCE);

        let shown: Vec<String> = said.into_iter().map(|(_, says)| says).collect();

        if shown != self.shown || asked.larger != self.larger {
            self.shown = shown;
            self.larger = asked.larger;
            self.lays_them_out_anew();
        }
    }

    pub fn wait_for_all_of(&mut self, speaking: &[Speaking]) {
        let began = Instant::now();

        self.takes_what_was_found();

        for one in speaking {
            self.subtitled(&one.file);
        }

        while began.elapsed() < LONGEST_WAIT
            && self.held.values().any(|held| matches!(held, Held::Looking))
        {
            match self.said.recv_timeout(LOOKS_AGAIN_AFTER) {
                Ok((file, subtitled)) => {
                    self.held.insert(file, Held::Here(Arc::new(subtitled)));
                }

                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
            }
        }
    }

    #[cfg(test)]
    pub fn said(&self) -> &[String] {
        &self.shown
    }

    pub fn starts_over(&mut self) {
        self.held.clear();
        self.shown.clear();
        self.lets_them_go();
    }

    fn lets_them_go(&mut self) {
        self.words.clear();

        if let Some(root) = self.root.take() {
            self.world.despawn(root);
        }
    }

    fn lays_them_out_anew(&mut self) {
        self.lets_them_go();
        self.world
            .resource_mut::<Interface>()
            .writes_larger(self.larger);

        if self.shown.is_empty() {
            return;
        }

        let root = self
            .world
            .spawn(Panel {
                stands: BOTTOM.to_owned(),
                holds: DOWN.to_owned(),
                gathers: MIDDLE.to_owned(),
                share: Some(SHARE_OF_THE_SCREEN),
                gap: BETWEEN,
                apart: ABOVE_THE_BOTTOM,
                ..Panel::default()
            })
            .id();

        self.root = Some(root);

        for (rank, says) in self.shown.iter().enumerate() {
            let words = self.world.spawn((
                Panel {
                    rank: rank as i32,
                    within: AROUND_THE_WORDS,
                    round: ROUND,
                    colour: BACKING,
                    opacity: BACKING_OPACITY,
                    ..Panel::default()
                },
                Words {
                    says: says.clone(),
                    size: SIZE,
                    colour: INK,
                    stands: MIDDLE.to_owned(),
                    ..Words::default()
                },
                ChildOf(root),
            ));

            self.words.push(words.id());
        }
    }

    pub fn shows(
        &mut self,
        screen: [u32; 2],
        ink: &dyn Fn([f32; 3], f32) -> [f32; 4],
        brings_a_font: &dyn Fn(&str, &mut Interface),
    ) -> Option<&Interface> {
        if self.shown.is_empty() {
            return None;
        }

        self.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.lays_out(world, screen, &|_| None);

                let lacking = interface.fonts_lacking();

                if !lacking.is_empty() {
                    for file in &lacking {
                        brings_a_font(file, &mut interface);
                    }

                    interface.lays_out(world, screen, &|_| None);
                }

                says_what_is_not_said(&mut interface);
                interface.draws(ink);
            });

        Some(self.world.resource::<Interface>())
    }

    pub fn laid_in(&self) -> Vec<(String, Rect)> {
        let interface = self.world.resource::<Interface>();

        self.shown
            .iter()
            .zip(&self.words)
            .filter_map(|(says, words)| Some((says.clone(), interface.is_laid_in(*words)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests;
