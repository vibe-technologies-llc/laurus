pub mod engine;
mod scripted;
pub mod tables;

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_asset::files;
use laurus_core::span;
use laurus_interface::{
    ENGLISH, Gap, Language, MOST_BYTES_OF_WORDS, MadeUp, Speech, Tongue, Vocabulary, is_a_script,
};

pub use self::scripted::{LastHeard, VERBS, scripts_hear_the_language};
use crate::{
    error::{Error, Result},
    preferences::Preferences,
    project::Opened,
    roots::Roots,
    settings::{LANGUAGE, VOICE_LANGUAGE, language, language_of_the_system, languages, understood},
    voices::{HeardIn, VoicedIn},
    watch::{Eye, Watcher},
};

pub const WORDS: &str = "words";

const EXTENSION: &str = "toml";
const MOST_TOLD_AT_ONCE: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
struct SaidByTheProject {
    made_in: Option<Language>,
    fonts: BTreeMap<String, String>,
    subtitle_font: String,
    packs: Vec<String>,
    keeps_its_making_aids: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tells {
    WhatIsWrong,
    WhatIsMissingToo,
}

pub struct WordFiles {
    roots: Roots,
    project: SaidByTheProject,
    speech: Speech,
    of_the_system: Option<Language>,
    tells: Tells,
    told: BTreeSet<String>,
    _eye: Eye,
    written_again: Receiver<String>,
    reading: Option<Receiver<Speech>>,
    is_to_be_read_again: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub enum SpokenIn {
    #[default]
    WhatThePersonChose,
    WhatItIsMadeIn,
    This(Language),
}

impl SpokenIn {
    fn is_made_up(self) -> bool {
        matches!(self, Self::This(language) if MadeUp::named(language).is_some())
    }
}

impl SaidByTheProject {
    fn of(project: Option<&Opened>) -> Self {
        let Some(Opened { project, folder }) = project else {
            return Self::default();
        };

        let made_in = project.language.as_deref().and_then(|said| {
            let language = understood(said);

            if language.is_none() {
                tracing::warn!(
                    language = said,
                    project = %folder.display(),
                    "a project is made in a language laurus does not know, and English is taken for it"
                );
            }

            language
        });

        let fonts = project
            .fonts
            .iter()
            .filter(|(script, _)| {
                let is_known = is_a_script(script);

                if !is_known {
                    tracing::warn!(
                        script,
                        project = %folder.display(),
                        "a project names a font for what is no script, and it is left out"
                    );
                }

                is_known
            })
            .map(|(script, file)| (script.clone(), file.clone()))
            .collect();

        Self {
            made_in,
            fonts,
            subtitle_font: project.subtitle_font.clone().unwrap_or_default(),
            packs: project.packs.clone(),
            keeps_its_making_aids: project.making_aids,
        }
    }
}

pub fn language_made_in(project: Option<&Opened>) -> Language {
    SaidByTheProject::of(project).made_in.unwrap_or(ENGLISH)
}

pub fn file_of(language: Language) -> String {
    format!("{WORDS}/{language}.{EXTENSION}")
}

pub fn is_a_table_of_words(path: &Path) -> bool {
    let is_among_words = path
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|folder| folder == WORDS);

    is_among_words
        && languages()
            .iter()
            .any(|language| path.ends_with(file_of(language)))
}

fn read_with_its_text(path: &Path) -> Result<(Vocabulary, String)> {
    let reading = |source| Error::ReadingWords {
        path: path.to_owned(),
        source,
    };

    let bytes = files::bytes_of(path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_WORDS as u64 {
        return Err(Error::WordsTooLarge {
            path: path.to_owned(),
            bytes,
        });
    }

    let text = files::read_to_string(path).map_err(reading)?;

    let words = Vocabulary::read(&text).map_err(|source| Error::Words {
        path: path.to_owned(),
        source,
    })?;

    Ok((words, text))
}

fn tongue_of(language: Language, roots: &Roots, packs: &[String]) -> Option<Tongue> {
    let file = file_of(language);
    let of_the_packs = packs.iter().filter_map(|pack| {
        let within = Opened::under_a_pack(pack).join(&file);

        roots.found(within.to_str()?).ok()
    });

    let of_the_game: Vec<Arc<Vocabulary>> = roots
        .places_in_the_game_of(&file)
        .into_iter()
        .filter(|path| files::is_file(path))
        .chain(of_the_packs)
        .filter_map(|path| {
            read_with_its_text(&path)
                .inspect_err(|error| {
                    tracing::warn!(
                        error = error as &dyn std::error::Error,
                        "a table of words is left out"
                    );
                })
                .ok()
        })
        .map(|(words, _)| Arc::new(words))
        .collect();
    let of_the_engine = engine::words_in(language);

    (!of_the_game.is_empty() || of_the_engine.is_some()).then_some(Tongue {
        language,
        of_the_game,
        of_the_engine,
    })
}

fn speech_of(roots: &Roots, project: &SaidByTheProject) -> Speech {
    let tongues = languages()
        .iter()
        .filter_map(|language| tongue_of(language, roots, &project.packs))
        .collect();

    Speech::of(tongues, project.made_in, project.fonts.clone())
}

pub fn speech_within(roots: &Roots, project: Option<&Opened>) -> Speech {
    speech_of(roots, &SaidByTheProject::of(project))
}

impl WordFiles {
    pub fn within(roots: Roots, project: Option<&Opened>, watcher: &Watcher, tells: Tells) -> Self {
        let (eye, written_again) = watcher.eye();

        for language in languages() {
            for place in roots.places_in_the_game_of(&file_of(language)) {
                if let Some(place) = place.to_str() {
                    eye.on(place);
                }
            }
        }

        let project = SaidByTheProject::of(project);
        let mut files = Self {
            speech: speech_of(&roots, &project),
            roots,
            project,
            of_the_system: language_of_the_system(|variable| env::var(variable).ok()),
            tells,
            told: BTreeSet::new(),
            _eye: eye,
            written_again,
            reading: None,
            is_to_be_read_again: false,
        };

        files.tells_what_it_lacks();

        files
    }

    pub const fn made_in(&self) -> Language {
        match self.project.made_in {
            Some(language) => language,
            None => ENGLISH,
        }
    }

    pub fn spoken_by(&self, preferences: &Preferences) -> Option<Language> {
        language(preferences.value(LANGUAGE)).or(self.of_the_system)
    }

    fn is_being_made(&self) -> bool {
        self.project.keeps_its_making_aids || !self.roots.are_packed()
    }

    fn heeded(&self, spoken: SpokenIn) -> SpokenIn {
        if spoken.is_made_up() && !self.is_being_made() {
            SpokenIn::WhatThePersonChose
        } else {
            spoken
        }
    }

    pub fn as_nobody_made_up(&self, spoken: SpokenIn) -> SpokenIn {
        let heeded = self.heeded(spoken);

        if heeded.is_made_up() {
            SpokenIn::WhatItIsMadeIn
        } else {
            heeded
        }
    }

    pub fn asked_for(&self, spoken: SpokenIn, person: Option<&Preferences>) -> Option<Language> {
        match self.heeded(spoken) {
            SpokenIn::WhatThePersonChose => person.and_then(|person| self.spoken_by(person)),
            SpokenIn::WhatItIsMadeIn => None,
            SpokenIn::This(language) => Some(language),
        }
    }

    pub fn voices_asked_for(
        &self,
        spoken: SpokenIn,
        voiced: VoicedIn,
        person: Option<&Preferences>,
    ) -> HeardIn {
        let spoken = self.as_nobody_made_up(spoken);
        let words = self.asked_for(spoken, person);
        let chosen_apart = person
            .filter(|_| spoken == SpokenIn::WhatThePersonChose)
            .and_then(|person| language(person.value(VOICE_LANGUAGE)));

        let as_the_words = if matches!(spoken, SpokenIn::This(_))
            || self.speech.languages_of_the_game().is_empty()
        {
            words
        } else {
            Some(self.speech.speaking(words).language())
        };

        HeardIn {
            asked: match voiced {
                VoicedIn::This(language) => Some(language),
                VoicedIn::WhatThePersonChose => chosen_apart.or(as_the_words),
            },
            made_in: Some(self.made_in()),
        }
    }

    pub fn subtitle_font(&self) -> &str {
        &self.project.subtitle_font
    }

    pub const fn speech(&self) -> &Speech {
        &self.speech
    }

    pub fn is_of(&mut self, project: Option<&Opened>) {
        let project = SaidByTheProject::of(project);

        if self.project != project {
            self.project = project;
            self.speech = speech_of(&self.roots, &self.project);
            self.reading = None;
            self.tells_what_it_lacks();
        }
    }

    pub fn follows_its_files(&mut self) {
        self.is_to_be_read_again |= self.written_again.try_iter().count() > 0;

        if let Some(reading) = &self.reading
            && let Ok(speech) = reading.try_recv()
        {
            self.speech = speech;
            self.reading = None;
            self.tells_what_it_lacks();
        }

        if self.is_to_be_read_again && self.reading.is_none() {
            let (reads, read) = channel();
            let (roots, project) = (self.roots.clone(), self.project.clone());

            self.is_to_be_read_again = false;
            self.reading = Some(read);
            rayon::spawn(move || {
                let _reads = span("read the words of a project");

                reads.send(speech_of(&roots, &project)).ok();
            });
        }
    }

    fn tells_what_it_lacks(&mut self) {
        let lacking: BTreeSet<String> = self
            .speech
            .incomplete()
            .into_iter()
            .filter(|lacking| {
                self.tells == Tells::WhatIsMissingToo || matches!(lacking.gap, Gap::Wrong(_))
            })
            .map(|lacking| lacking.to_string())
            .collect();

        let newly: Vec<&String> = lacking.difference(&self.told).collect();

        for lacking in newly.iter().take(MOST_TOLD_AT_ONCE) {
            tracing::warn!("{lacking}");
        }

        if let Some(more) = newly.len().checked_sub(MOST_TOLD_AT_ONCE + 1) {
            tracing::warn!(more = more + 1, "tables of words lack more than is told");
        }

        self.told = lacking;
    }
}

pub fn is_spoken_in(world: &mut World, speech: Speech) {
    if world.get_resource::<Speech>() != Some(&speech) {
        world.insert_resource(speech);
    }
}

pub fn is_spoken_as_asked(world: &mut World, asked: Option<Language>) {
    let speech = world.get_resource_or_init::<Speech>().clone();

    if speech.asked() != asked {
        world.insert_resource(speech.speaking(asked));
    }
}

#[cfg(test)]
mod tests;
