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
    resource::Resource,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_asset::files;
use laurus_audio::Falls;
use laurus_core::{Reading, span};
use laurus_interface::{
    Emphasis, Emphasised, Given, Interface, Keys, Language, Panel, Rect, Shows, Speech,
    UNITS_DOWN_THE_SCREEN, Words, values_written,
};
use laurus_video::{Cue, MOST_BYTES_OF_SUBTITLES, Subtitles};

use crate::{
    cutscenes::{SKIP, SKIPPING_WAITS, SKIPPING_WAITS_FOR_YOU, SaidIn, Voices, who_waits_to_skip},
    error::{Error, Result},
    interface::{keys_of, rows::is_one_told_beside, says_what_is_not_said},
    roots::Roots,
    settings::{language_of_the_system, languages},
    sound::ways::QUIETEST_WELL_HEARD,
    speech::{engine::EngineWords, is_spoken_in},
    voices::Spoken,
    watch::{Eye, Watcher},
};

pub const EXTENSION: &str = "vtt";
const SPOKEN_IN: [&str; 7] = ["ogg", "opus", "wav", "flac", "mp3", "webm", "mkv"];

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
const ABOVE_WHAT_IS_TYPED_WITH: f32 = 16.0;
const BELOW_EVERY_LINE: i32 = i32::MAX;
const AROUND_THE_WORDS: f32 = 12.0;
const ROUND: f32 = 8.0;
const SIZE_OF_A_NOTE: f32 = 28.0;
const TOLD_APART_BY: u64 = 1 << 61;
const TOP_RIGHT: &str = "top-right";
const BOTTOM: &str = "bottom";
const MIDDLE: &str = "middle";
const DOWN: &str = "down";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HeardFrom {
    Everywhere,
    At {
        at: DVec3,
        decibels: f32,
        falls: Option<Falls>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Speaking {
    pub file: String,
    pub seconds: f64,
    pub heard: HeardFrom,
    pub heard_in: Option<Language>,
    pub spoken: Option<Arc<Spoken>>,
    pub begins_after: f64,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct Heard {
    file: String,
    language: Option<Language>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimedBy {
    TheVoiceThatIsHeard,
    TheVoiceOf(Option<Language>),
}

#[derive(Debug)]
struct Beside {
    timed_by: TimedBy,
    language: Option<Language>,
    subtitles: Subtitles,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Asked {
    pub on: bool,
    pub larger: f32,
    pub language: Option<&'static str>,
}

#[derive(Debug, Default)]
pub(crate) struct Subtitled {
    said: Vec<Beside>,
    read_from: Vec<String>,
}

#[derive(Default)]
struct Held {
    here: Option<Arc<Subtitled>>,
    is_looked_for: bool,
    is_to_be_looked_for_again: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Said {
    says: String,
    emphasised: Emphasised,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TypedWith {
    pub room_below: f32,
    pub into: Option<Rect>,
}

type WasFound = (Heard, Subtitled);

pub(crate) struct Captions {
    roots: Roots,
    held: HashMap<Heard, Held>,
    says: Sender<WasFound>,
    said: Receiver<WasFound>,
    eye: Eye,
    written_again: Receiver<String>,
    speaking: HashSet<Heard>,
    of_the_system: Option<&'static str>,
    shown: Vec<Said>,
    larger: f32,
    font: String,
    world: World,
    root: Option<Entity>,
    foot: Option<Entity>,
    words: Vec<Entity>,
    noted: Option<WaitNoted>,
    note: Option<Entity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WaitNoted {
    pub says: EngineWords,
    pub voices: Voices,
    pub keys: Vec<Shows>,
}

impl WaitNoted {
    pub fn of(world: &World, speech: &Speech) -> Option<Self> {
        let waits = who_waits_to_skip(world)?;

        let says = if waits.have_asked_here {
            SKIPPING_WAITS
        } else {
            SKIPPING_WAITS_FOR_YOU
        };
        let is_left_to_the_game = says.said_by(speech).trim().is_empty();

        (!is_left_to_the_game).then(|| Self {
            says,
            voices: waits.voices,
            keys: keys_of(world, SKIP).unwrap_or_default(),
        })
    }
}

#[derive(Default, Resource)]
struct KeysToSkip(Vec<Shows>);

fn keys_to_skip(world: &World, action: &str) -> Option<Vec<Shows>> {
    let KeysToSkip(keys) = world.get_resource()?;

    (action == SKIP).then(|| keys.clone())
}

fn backed() -> Panel {
    Panel {
        within: AROUND_THE_WORDS,
        round: ROUND,
        colour: BACKING,
        opacity: BACKING_OPACITY,
        ..Panel::default()
    }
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

pub fn names_beside(file: &str) -> impl Iterator<Item = (Option<&'static str>, String)> + use<> {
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

impl From<&Cue> for Said {
    fn from(cue: &Cue) -> Self {
        let (says, emphasised) = Emphasised::read(cue.spans.iter().map(|span| {
            let emphasis = Emphasis {
                leans: span.style.italic,
                is_heavy: span.style.bold,
                is_underlined: span.style.underlined,
                ..Emphasis::default()
            };

            (span.text.as_str(), emphasis)
        }));

        Self { says, emphasised }
    }
}

impl Subtitled {
    fn found_beside(roots: &Roots, heard: &Heard, eye: &Eye) -> Self {
        let of_the_voice = heard.language.map(|voice| {
            let of_its_own = format!("{}.{voice}.{EXTENSION}", stem_of(&heard.file));

            names_beside(&of_its_own)
                .filter(|(words, _)| words.is_some())
                .map(|(words, name)| (TimedBy::TheVoiceThatIsHeard, words, name))
        });

        let found: Vec<(TimedBy, Option<Language>, String)> = of_the_voice
            .into_iter()
            .flatten()
            .chain(
                names_beside(&heard.file)
                    .map(|(words, name)| (TimedBy::TheVoiceOf(words), words, name)),
            )
            .filter(|(.., name)| roots.found(name).is_ok())
            .collect();

        for (.., name) in &found {
            eye.on(name);
        }

        let said = found
            .iter()
            .filter_map(|(timed_by, language, name)| match read(roots, name)? {
                Ok(subtitles) => Some(Beside {
                    timed_by: *timed_by,
                    language: *language,
                    subtitles,
                }),

                Err(error) => {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "subtitles are left out"
                    );

                    None
                }
            })
            .collect();

        Self {
            said,
            read_from: found.into_iter().map(|(.., name)| name).collect(),
        }
    }

    fn in_language(&self, wanted: Option<&str>) -> Option<&Beside> {
        let of = |language: Option<&str>| self.said.iter().find(|one| one.language == language);

        wanted
            .and_then(|wanted| of(Some(wanted)))
            .or_else(|| of(None))
            .or_else(|| self.said.first())
    }
}

impl Beside {
    fn at(&self, speaking: &Speaking) -> Vec<&Cue> {
        let seconds = match (self.timed_by, speaking.spoken.as_deref()) {
            (TimedBy::TheVoiceOf(language), Some(spoken)) => {
                spoken.as_timed_in(language, speaking.seconds) + spoken.begins_after_in(language)
            }

            (TimedBy::TheVoiceThatIsHeard, Some(spoken)) => {
                speaking.seconds + spoken.begins_after_in(spoken.heard_in)
            }

            (_, None) => speaking.seconds + speaking.begins_after,
        };

        self.subtitles.at(seconds)
    }
}

impl Speaking {
    fn as_heard(&self) -> Heard {
        Heard {
            file: self.file.clone(),
            language: self.heard_in,
        }
    }
}

impl HeardFrom {
    fn loudness(self, ears: DVec3) -> f32 {
        match self {
            Self::Everywhere => f32::INFINITY,

            Self::At {
                at,
                decibels,
                falls,
            } => {
                let away = at.distance(ears) as f32;

                let spread = match falls {
                    Some(Falls::Evenly { .. }) => 1.0,
                    _ => away.max(1.0),
                };
                let kept = falls.map_or(1.0, |falls| falls.kept_at(away));

                decibels - 20.0 * spread.log10() + 20.0 * kept.log10()
            }
        }
    }
}

impl Captions {
    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (says, said) = channel();
        let (eye, written_again) = watcher.eye();
        let mut world = World::new();

        world.insert_resource(Interface::default());
        world.insert_resource(Keys(keys_to_skip));

        Self {
            roots,
            held: HashMap::new(),
            says,
            said,
            eye,
            written_again,
            speaking: HashSet::new(),
            of_the_system: language_of_the_system(|variable| env::var(variable).ok()),
            shown: Vec::new(),
            larger: 1.0,
            font: String::new(),
            world,
            root: None,
            foot: None,
            words: Vec::new(),
            noted: None,
            note: None,
        }
    }

    fn is_found(&mut self, (heard, subtitled): WasFound) {
        let Some(held) = self.held.get_mut(&heard) else {
            return;
        };

        held.here = Some(Arc::new(subtitled));
        held.is_looked_for = false;

        if held.is_to_be_looked_for_again {
            self.looks_for(&heard);
        }
    }

    fn takes_what_was_found(&mut self) {
        while let Ok(found) = self.said.try_recv() {
            self.is_found(found);
        }
    }

    fn looks_for(&mut self, heard: &Heard) {
        let held = self.held.entry(heard.clone()).or_default();

        if held.is_looked_for {
            held.is_to_be_looked_for_again = true;

            return;
        }

        held.is_looked_for = true;
        held.is_to_be_looked_for_again = false;

        let (roots, says, eye) = (self.roots.clone(), self.says.clone(), self.eye.clone());
        let heard = heard.clone();

        rayon::spawn(move || {
            let _reads = span("read subtitles");
            let subtitled = Subtitled::found_beside(&roots, &heard, &eye);

            says.send((heard, subtitled)).ok();
        });
    }

    fn looks_for_all_of(&mut self, speaking: &[Speaking]) {
        self.takes_what_was_found();

        let written_again: HashSet<String> = self.written_again.try_iter().collect();
        let changed: Vec<Heard> = self
            .held
            .iter()
            .filter(|(_, held)| {
                held.here.as_ref().is_some_and(|subtitled| {
                    subtitled
                        .read_from
                        .iter()
                        .any(|name| written_again.contains(name))
                })
            })
            .map(|(heard, _)| heard.clone())
            .collect();

        for heard in changed {
            self.looks_for(&heard);
        }

        let speaking: HashSet<Heard> = speaking.iter().map(Speaking::as_heard).collect();

        for heard in &speaking {
            let begins = !self.speaking.contains(heard);
            let may_have_changed = begins && !self.roots.are_packed();

            if may_have_changed || !self.held.contains_key(heard) {
                self.looks_for(heard);
            }
        }

        self.speaking = speaking;
    }

    fn subtitled(&self, heard: &Heard) -> Option<Arc<Subtitled>> {
        self.held.get(heard)?.here.clone()
    }

    pub fn are_said_in(&self, language: Language) -> bool {
        self.held
            .values()
            .filter_map(|held| held.here.as_ref())
            .flat_map(|subtitled| &subtitled.said)
            .any(|one| one.language == Some(language))
    }

    pub fn follow(
        &mut self,
        (speaking, lines): (&[Speaking], &[SaidIn]),
        ears: DVec3,
        asked: Asked,
        (speech, font): (&Speech, &str),
    ) {
        self.looks_for_all_of(speaking);
        is_spoken_in(&mut self.world, speech.clone());

        let mut said: Vec<(f32, Said)> = Vec::new();

        for one in speaking {
            let Some(subtitled) = self.subtitled(&one.as_heard()) else {
                continue;
            };
            let loudness = one.heard.loudness(ears);

            if !asked.on || loudness < QUIETEST_WELL_HEARD {
                continue;
            }

            let Some(subtitles) = subtitled.in_language(asked.language.or(self.of_the_system))
            else {
                continue;
            };

            said.extend(
                subtitles
                    .at(one)
                    .into_iter()
                    .map(|cue| (loudness, Said::from(cue)))
                    .filter(|(_, said)| !said.says.trim().is_empty()),
            );
        }

        said.extend(
            lines
                .iter()
                .filter(|line| (asked.on || line.always) && !line.says.trim().is_empty())
                .map(|line| {
                    let said = Said {
                        says: line.says.clone(),
                        ..Said::default()
                    };

                    (f32::INFINITY, said)
                }),
        );

        let mut seen = HashSet::new();

        said.sort_by(|(loudness, one), (other_loudness, other)| {
            other_loudness
                .total_cmp(loudness)
                .then_with(|| one.says.cmp(&other.says))
        });
        said.retain(|(_, one)| seen.insert(one.says.clone()));
        said.truncate(MOST_SAID_AT_ONCE);

        let shown: Vec<Said> = said.into_iter().map(|(_, one)| one).collect();

        if shown != self.shown || asked.larger != self.larger || font != self.font {
            self.shown = shown;
            self.larger = asked.larger;
            font.clone_into(&mut self.font);
            self.lays_them_out_anew();
        }
    }

    pub fn notes(&mut self, noted: Option<WaitNoted>) {
        if noted == self.noted {
            return;
        }

        if let Some(before) = self.note.take() {
            self.world.despawn(before);
        }

        self.noted.clone_from(&noted);

        let Some(noted) = noted else {
            return;
        };
        let values = [("asked", noted.voices.asked), ("of", noted.voices.of)]
            .map(|(name, count)| (name.to_owned(), Given::number(count.into())));

        self.world.insert_resource(KeysToSkip(noted.keys));

        let note = self.world.spawn((
            Panel {
                stands: TOP_RIGHT.to_owned(),
                apart: ABOVE_THE_BOTTOM,
                speaks_up: true,
                ..backed()
            },
            Words {
                key: noted.says.key().to_owned(),
                given: values_written(&values.into()),
                size: SIZE_OF_A_NOTE,
                colour: INK,
                ..Words::default()
            },
        ));

        self.note = Some(note.id());
    }

    pub fn is_told_with(&self, reading: &mut Reading) {
        if let Some(note) = self.note {
            is_one_told_beside(reading, &self.world, note, TOLD_APART_BY);
        }
    }

    pub fn wait_for_all_of(&mut self, speaking: &[Speaking]) {
        let began = Instant::now();

        self.looks_for_all_of(speaking);

        while began.elapsed() < LONGEST_WAIT && self.held.values().any(|held| held.is_looked_for) {
            match self.said.recv_timeout(LOOKS_AGAIN_AFTER) {
                Ok(found) => self.is_found(found),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {}
            }
        }
    }

    #[cfg(test)]
    pub fn said(&self) -> Vec<&str> {
        self.shown.iter().map(|one| one.says.as_str()).collect()
    }

    pub fn starts_over(&mut self) {
        self.held.clear();
        self.speaking.clear();
        self.shown.clear();
        self.lets_them_go();
        self.notes(None);
    }

    fn lets_them_go(&mut self) {
        self.words.clear();
        self.foot = None;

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

        for (rank, one) in self.shown.iter().enumerate() {
            let words = self.world.spawn((
                Panel {
                    rank: rank as i32,
                    ..backed()
                },
                Words {
                    says: one.says.clone(),
                    size: SIZE,
                    font: self.font.clone(),
                    colour: INK,
                    stands: MIDDLE.to_owned(),
                    ..Words::default()
                },
                one.emphasised.clone(),
                ChildOf(root),
            ));

            self.words.push(words.id());
        }
    }

    fn stands_clear_of(&mut self, pixels: f32, screen: [u32; 2]) {
        let units = pixels * UNITS_DOWN_THE_SCREEN / screen[1].max(1) as f32;
        let high = units + ABOVE_WHAT_IS_TYPED_WITH - ABOVE_THE_BOTTOM - BETWEEN;

        if let Some(foot) = self.foot.take() {
            self.world.despawn(foot);
        }

        if let Some(root) = self.root
            && pixels > 0.0
            && high > 0.0
        {
            let foot = self.world.spawn((
                Panel {
                    rank: BELOW_EVERY_LINE,
                    high: Some(high),
                    ..Panel::default()
                },
                ChildOf(root),
            ));

            self.foot = Some(foot.id());
        }
    }

    fn lays_out(&mut self, screen: [u32; 2], brings_a_font: &dyn Fn(&str, &mut Interface)) {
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
            });
    }

    fn lies_over(&self, other: &Rect) -> bool {
        self.laid_in()
            .iter()
            .any(|(_, rect)| rect.cut_to(Some(other)).size.iter().all(|side| *side > 0.0))
    }

    pub fn shows(
        &mut self,
        screen: [u32; 2],
        typed: Option<TypedWith>,
        ink: &dyn Fn([f32; 3], f32) -> [f32; 4],
        brings_a_font: &dyn Fn(&str, &mut Interface),
    ) -> Option<&Interface> {
        if self.shown.is_empty() && self.note.is_none() {
            return None;
        }

        self.stands_clear_of(typed.map_or(0.0, |typed| typed.room_below), screen);
        self.lays_out(screen, brings_a_font);

        if let Some(into) = typed.and_then(|typed| typed.into)
            && self.lies_over(&into)
        {
            self.stands_clear_of(screen[1] as f32 - into.at[1], screen);
            self.lays_out(screen, brings_a_font);
        }

        let mut interface = self.world.resource_mut::<Interface>();

        says_what_is_not_said(&mut interface);
        interface.draws(ink);

        Some(self.world.resource::<Interface>())
    }

    pub fn takes_a_font_again(&mut self, file: &str, brings_a_font: &dyn Fn(&str, &mut Interface)) {
        brings_a_font(file, &mut self.world.resource_mut::<Interface>());
    }

    pub fn laid_in(&self) -> Vec<(String, Rect)> {
        let interface = self.world.resource::<Interface>();

        self.shown
            .iter()
            .zip(&self.words)
            .filter_map(|(one, words)| Some((one.says.clone(), interface.is_laid_in(*words)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests;
