mod scripted;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{self, Path, PathBuf},
    sync::{Arc, OnceLock},
};

use bevy_ecs::{resource::Resource, world::World};
use laurus_asset::files;
use laurus_audio::Piece;
use laurus_core::span;
use laurus_interface::Language;
use parking_lot::Mutex;

pub use self::scripted::VERBS;
use crate::{
    error::{Error, Result},
    roots::Roots,
    settings::languages,
    sound::recorded_at,
    subtitles::may_be_subtitled,
    tailored::{Fitted, Tailor},
    watch::Eye,
};

const FILMS: [&str; 2] = ["webm", "mkv"];
const SECONDS_APART_THAT_ARE_IN_STEP: f64 = 0.02;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct HeardIn {
    pub asked: Option<Language>,
    pub made_in: Option<Language>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Resource)]
pub struct AlsoHeardIn {
    pub others: BTreeSet<Option<Language>>,
    pub nobody_hears_it_here: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub enum VoicedIn {
    #[default]
    WhatThePersonChose,
    This(Language),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Resource)]
pub(crate) struct VoicesWished(pub Option<Language>);

#[derive(Clone, Debug, Default, Resource)]
pub struct VoicesOfTheGame {
    made_in: Option<Language>,
    project: Option<PathBuf>,
    beside_what_was_heard: BTreeSet<Language>,
    there: Arc<OnceLock<BTreeSet<Language>>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoken {
    pub heard_in: Option<Language>,
    lasts: BTreeMap<Option<Language>, f64>,
    begins_after: BTreeMap<Option<Language>, f64>,
    files: BTreeMap<Language, String>,
}

pub(crate) struct Heard {
    pub piece: Piece,
    pub begins_after: f64,
    pub spoken: Option<Arc<Spoken>>,
}

#[derive(Clone, Default)]
pub(crate) struct Dubbed {
    pub sound: Option<Piece>,
    pub spoken: Option<Arc<Spoken>>,
}

#[derive(Clone, Copy)]
enum Heeds {
    WhatIsAskedOfIt,
    TheFilmItIsBeside,
}

struct Told {
    lasts: f64,
    begins_after: f64,
}

type InLanguages = BTreeMap<Language, Vec<String>>;

type Listing = HashMap<String, InLanguages>;

struct Beside {
    folders: Mutex<HashMap<String, Arc<Listing>>>,
    said: Mutex<HashSet<(String, Language)>>,
}

#[derive(Clone)]
pub(crate) struct Voices {
    roots: Roots,
    eye: Eye,
    tailor: Tailor,
    beside: Arc<Beside>,
}

pub(crate) fn voices_asked_for_in(world: &World) -> HeardIn {
    world.get_resource::<HeardIn>().copied().unwrap_or_default()
}

pub(crate) fn hears_voices_in(world: &mut World, asked: Option<Language>) {
    let heard_in = voices_asked_for_in(world);

    if heard_in.asked != asked {
        world.insert_resource(HeardIn { asked, ..heard_in });
    }
}

pub(crate) fn known(code: &str) -> Option<Language> {
    languages()
        .iter()
        .copied()
        .find(|language| *language == code)
}

fn parted(file: &str) -> (&str, &str) {
    file.rsplit_once('/').unwrap_or(("", file))
}

pub(crate) fn folder_of(file: &str) -> &str {
    parted(file).0
}

fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

fn stem_and_form(name: &str) -> Option<(&str, &str)> {
    name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty())
}

pub(crate) fn told_in(name: &str) -> Option<(&str, Language)> {
    if !may_be_subtitled(name) {
        return None;
    }

    let (stem, _) = stem_and_form(name)?;
    let (stem, code) = stem_and_form(stem)?;

    Some((stem, known(code)?))
}

fn is_a_film(file: &str) -> bool {
    stem_and_form(parted(file).1)
        .is_some_and(|(_, form)| FILMS.iter().any(|film| form.eq_ignore_ascii_case(film)))
}

fn listed(names: impl IntoIterator<Item = String>) -> Listing {
    let mut listing = Listing::new();

    for name in names {
        if let Some((stem, language)) = told_in(&name) {
            listing
                .entry(stem.to_owned())
                .or_default()
                .entry(language)
                .or_default()
                .push(name);
        }
    }

    listing
}

fn chosen(named: &str, there: &[String]) -> Option<String> {
    let form = stem_and_form(named)?.1;
    let is_of_its_form = |name: &&String| {
        stem_and_form(name).is_some_and(|(_, other)| other.eq_ignore_ascii_case(form))
    };

    there
        .iter()
        .find(is_of_its_form)
        .or_else(|| there.first())
        .cloned()
}

pub fn beside_each(names: &BTreeSet<String>) -> BTreeMap<String, BTreeMap<Language, String>> {
    let mut folders: BTreeMap<&str, Vec<String>> = BTreeMap::new();

    for name in names {
        let (folder, name) = parted(name);

        folders.entry(folder).or_default().push(name.to_owned());
    }

    folders
        .into_iter()
        .flat_map(|(folder, names)| {
            let listing = listed(names.iter().cloned());

            names
                .into_iter()
                .filter(|name| may_be_subtitled(name))
                .filter_map(|name| {
                    let there = listing.get(stem_and_form(&name)?.0)?;
                    let voices: BTreeMap<Language, String> = there
                        .iter()
                        .filter_map(|(language, there)| {
                            Some((*language, joined(folder, &chosen(&name, there)?)))
                        })
                        .collect();

                    Some((joined(folder, &name), voices))
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn voices_of_films(names: &BTreeSet<String>) -> BTreeSet<String> {
    beside_each(names)
        .into_iter()
        .filter(|(file, _)| is_a_film(file))
        .flat_map(|(_, voices)| voices.into_values())
        .collect()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voicing {
    pub lacking: BTreeMap<Language, BTreeSet<String>>,
    pub left_out: BTreeSet<String>,
}

impl Voicing {
    pub fn of(
        names: &BTreeSet<String>,
        spoken: &BTreeSet<String>,
        (listed, made_in): (&[String], Language),
    ) -> Self {
        let there = beside_each(names);

        let of_the_game: BTreeSet<Language> = if listed.is_empty() {
            there.values().flat_map(BTreeMap::keys).copied().collect()
        } else {
            listed
                .iter()
                .filter_map(|said| known_or_said(said))
                .collect()
        };
        let voices: BTreeSet<&String> = there.values().flat_map(BTreeMap::values).collect();
        let beside: BTreeSet<(&str, Language)> = there
            .iter()
            .filter_map(|(line, voices)| Some((stem_and_form(line)?.0, voices)))
            .flat_map(|(stem, voices)| voices.keys().map(move |language| (stem, *language)))
            .collect();
        let lines: BTreeSet<&String> = there
            .keys()
            .chain(spoken)
            .filter(|line| !voices.contains(line))
            .collect();

        let lacks = |line: &str, language: Language| {
            there
                .get(line)
                .is_none_or(|voices| !voices.contains_key(language))
        };
        let lacking = of_the_game
            .iter()
            .filter(|language| **language != made_in)
            .map(|language| {
                let lines = lines
                    .iter()
                    .filter(|line| lacks(line, language))
                    .map(|line| (*line).clone())
                    .collect();

                (*language, lines)
            })
            .filter(|(_, lines): &(Language, BTreeSet<String>)| !lines.is_empty())
            .collect();
        let left_out = names
            .iter()
            .filter(|name| {
                told_in(name).is_some_and(|(_, language)| {
                    language != made_in && !of_the_game.contains(language)
                })
            })
            .filter(|name| told_in(name).is_some_and(|told| beside.contains(&told)))
            .cloned()
            .collect();

        Self { lacking, left_out }
    }
}

fn known_or_said(said: &str) -> Option<Language> {
    let language = known(said);

    if language.is_none() {
        tracing::warn!(
            language = said,
            "a project lists voices in a language laurus does not know"
        );
    }

    language
}

pub fn languages_within(folder: &Path) -> BTreeSet<Language> {
    beside_each(&files::names_under(folder))
        .into_values()
        .flat_map(BTreeMap::into_keys)
        .collect()
}

impl VoicesOfTheGame {
    pub fn looked_for_in(project: Option<&Path>, made_in: Language) -> Self {
        let looked_for = Self {
            made_in: Some(made_in),
            project: project.map(Path::to_owned),
            ..Self::default()
        };

        if project.is_some() {
            let looks = looked_for.clone();

            rayon::spawn(move || {
                let _looks = span("look for the voices of a game");

                looks.in_the_project();
            });
        }

        looked_for
    }

    fn in_the_project(&self) -> &BTreeSet<Language> {
        self.there.get_or_init(|| {
            self.project
                .as_deref()
                .map(languages_within)
                .unwrap_or_default()
        })
    }

    fn with_what_it_is_made_in(&self, there: &BTreeSet<Language>) -> BTreeSet<Language> {
        let others: BTreeSet<Language> =
            there.union(&self.beside_what_was_heard).copied().collect();

        if others.is_empty() {
            others
        } else {
            others.into_iter().chain(self.made_in).collect()
        }
    }

    pub fn all(&self) -> BTreeSet<Language> {
        self.with_what_it_is_made_in(self.in_the_project())
    }

    pub fn known_by_now(&self) -> BTreeSet<Language> {
        let nothing_yet = BTreeSet::new();

        self.with_what_it_is_made_in(self.there.get().unwrap_or(&nothing_yet))
    }

    pub fn are_also(&mut self, heard: BTreeSet<Language>) {
        self.beside_what_was_heard.extend(heard);
    }

    pub fn is_made_in(&mut self, made_in: Language) {
        self.made_in = Some(made_in);
    }
}

impl HeardIn {
    pub fn in_turn(self) -> impl Iterator<Item = Language> {
        self.asked
            .into_iter()
            .chain(self.made_in.filter(|made_in| Some(*made_in) != self.asked))
    }

    const fn as_asked_by(self, asked: Option<Language>) -> Self {
        Self { asked, ..self }
    }
}

impl Spoken {
    fn in_language_for(&self, heard: HeardIn) -> Option<Language> {
        heard
            .in_turn()
            .find(|language| self.lasts.contains_key(&Some(*language)))
    }

    pub fn is_as_asked(&self, heard: HeardIn) -> bool {
        self.in_language_for(heard) == self.heard_in
    }

    pub fn languages(&self) -> impl Iterator<Item = Language> {
        self.lasts.keys().copied().flatten()
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.values().map(String::as_str)
    }

    pub fn lasts_in(&self, language: Option<Language>) -> f64 {
        self.lasts
            .get(&language)
            .or_else(|| self.lasts.get(&None))
            .copied()
            .unwrap_or_default()
    }

    pub fn begins_after_in(&self, language: Option<Language>) -> f64 {
        let language = language.filter(|_| self.lasts.contains_key(&language));

        self.begins_after
            .get(&language)
            .copied()
            .unwrap_or_default()
    }

    pub fn lasts_as_named(&self) -> f64 {
        self.lasts_in(None)
    }

    pub fn lasts_for_all(&self, heard: HeardIn, also: &AlsoHeardIn) -> f64 {
        let here = (!also.nobody_hears_it_here || also.others.is_empty()).then_some(self.heard_in);

        also.others
            .iter()
            .map(|asked| self.in_language_for(heard.as_asked_by(*asked)))
            .chain(here)
            .map(|language| self.lasts_in(language))
            .fold(0.0, f64::max)
    }

    pub fn as_timed_in(&self, words: Option<Language>, seconds: f64) -> f64 {
        let heard = self.lasts_in(self.heard_in);
        let timed = self.lasts_in(words);

        if heard > 0.0 {
            seconds * timed / heard
        } else {
            seconds
        }
    }

    pub fn is_in_step(&self) -> bool {
        let named = self.lasts_as_named();

        self.lasts
            .values()
            .all(|lasts| (lasts - named).abs() <= SECONDS_APART_THAT_ARE_IN_STEP)
    }

    fn keeps_what_is_in_step(&mut self, file: &str) {
        let named = self.lasts_as_named();

        self.lasts.retain(|language, lasts| {
            let is_in_step = (*lasts - named).abs() <= SECONDS_APART_THAT_ARE_IN_STEP;

            if !is_in_step {
                tracing::warn!(
                    file,
                    language,
                    lasts,
                    named,
                    "a voice of a piece of music lasts otherwise than the piece, and is left out"
                );
            }

            is_in_step
        });
    }
}

impl Voices {
    pub fn within(roots: Roots, eye: Eye) -> Self {
        Self {
            roots,
            eye,
            tailor: Tailor::default(),
            beside: Arc::new(Beside {
                folders: Mutex::default(),
                said: Mutex::default(),
            }),
        }
    }

    pub fn kept_in(self, library: PathBuf) -> Self {
        Self {
            tailor: Tailor::kept_in(library),
            ..self
        }
    }

    pub const fn roots(&self) -> &Roots {
        &self.roots
    }

    fn listing(&self, folder: &str) -> Arc<Listing> {
        if let Some(listing) = self.beside.folders.lock().get(folder) {
            return Arc::clone(listing);
        }

        let places = self.roots.places_of(folder);

        for place in &places {
            if let Some(place) = path::absolute(place).ok().as_deref().and_then(Path::to_str) {
                self.eye.on(place);
            }
        }

        let names: BTreeSet<String> = places
            .iter()
            .flat_map(|place| files::names_in(place))
            .collect();
        let listing = Arc::new(listed(names));

        self.beside
            .folders
            .lock()
            .insert(folder.to_owned(), Arc::clone(&listing));

        listing
    }

    pub fn forgets_what_lies_in(&self, place: &str) -> Option<String> {
        let mut folders = self.beside.folders.lock();

        let folder = folders
            .keys()
            .find(|folder| {
                self.roots
                    .places_of(folder)
                    .iter()
                    .any(|there| path::absolute(there).is_ok_and(|there| there == Path::new(place)))
            })?
            .clone();

        folders.remove(&folder);

        Some(folder)
    }

    pub fn beside(&self, file: &str) -> BTreeMap<Language, String> {
        let (folder, name) = parted(file);

        if !may_be_subtitled(name) {
            return BTreeMap::new();
        }

        let Some((stem, _)) = stem_and_form(name) else {
            return BTreeMap::new();
        };

        self.listing(folder)
            .get(stem)
            .into_iter()
            .flatten()
            .filter_map(|(language, there)| {
                Some((*language, joined(folder, &chosen(name, there)?)))
            })
            .collect()
    }

    fn says_once_what_it_lacks(&self, file: &str, spoken: &Spoken, heard: HeardIn) {
        let Some(asked) = heard.asked.filter(|asked| Some(*asked) != heard.made_in) else {
            return;
        };

        let is_lacking = spoken.heard_in != Some(asked);

        if is_lacking && self.beside.said.lock().insert((file.to_owned(), asked)) {
            tracing::warn!(
                file,
                language = asked,
                heard_in = spoken.heard_in,
                "a voice is not there in the language asked for"
            );
        }
    }

    fn fitted(&self, file: &str, heeds: Heeds) -> Result<Fitted> {
        let path = self.roots.found(file)?;

        match heeds {
            Heeds::WhatIsAskedOfIt => self.tailor.fitted(path),
            Heeds::TheFilmItIsBeside => Ok(Fitted {
                path,
                begins_after: 0.0,
            }),
        }
    }

    fn told(&self, file: &str, heeds: Heeds) -> Result<Told> {
        let Fitted { path, begins_after } = self.fitted(file, heeds)?;

        Piece::told_to_last(&path, recorded_at)
            .map(|lasts| Told {
                lasts: lasts.as_secs_f64(),
                begins_after,
            })
            .map_err(|source| Error::Sound { path, source })
    }

    fn piece(&self, file: &str, heeds: Heeds) -> Result<(Piece, f64)> {
        let Fitted { path, begins_after } = self.fitted(file, heeds)?;

        Piece::read_through(&path, recorded_at)
            .map(|piece| (piece, begins_after))
            .map_err(|source| Error::Sound { path, source })
    }

    fn spoken_beside(
        &self,
        file: &str,
        heeds: Heeds,
        told_as_named: impl FnOnce() -> Result<Told>,
    ) -> Result<Option<Spoken>> {
        let files = self.beside(file);

        if files.is_empty() {
            return Ok(None);
        }

        for file in files.values() {
            self.eye.on(file);
        }

        let Told {
            lasts,
            begins_after,
        } = told_as_named()?;

        let mut spoken = Spoken {
            heard_in: None,
            lasts: BTreeMap::from([(None, lasts)]),
            begins_after: BTreeMap::from([(None, begins_after)]),
            files,
        };

        for (language, file) in &spoken.files {
            match self.told(file, heeds) {
                Ok(told) => {
                    spoken.lasts.insert(Some(*language), told.lasts);
                    spoken
                        .begins_after
                        .insert(Some(*language), told.begins_after);
                }

                Err(error) => tracing::error!(
                    error = &error as &dyn std::error::Error,
                    file,
                    "a voice is left out"
                ),
            }
        }

        Ok(Some(spoken))
    }

    fn piece_in_a_language(
        &self,
        file: &str,
        spoken: &mut Spoken,
        (heard, heeds): (HeardIn, Heeds),
    ) -> Option<Piece> {
        while let Some(language) = spoken.in_language_for(heard) {
            match self.piece(&spoken.files[language], heeds) {
                Ok((piece, _)) => {
                    spoken.heard_in = Some(language);

                    return Some(piece);
                }

                Err(error) => {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        file,
                        language,
                        "a voice is left out"
                    );
                    spoken.lasts.remove(&Some(language));
                }
            }
        }

        None
    }

    pub fn read(&self, file: &str, heard: HeardIn, goes_in_step: bool) -> Result<Heard> {
        let heeds = Heeds::WhatIsAskedOfIt;
        let Some(mut spoken) = self.spoken_beside(file, heeds, || self.told(file, heeds))? else {
            return self.piece(file, heeds).map(|(piece, begins_after)| Heard {
                piece,
                begins_after,
                spoken: None,
            });
        };

        if goes_in_step {
            spoken.keeps_what_is_in_step(file);
        }

        let piece = match self.piece_in_a_language(file, &mut spoken, (heard, heeds)) {
            Some(piece) => piece,
            None => self.piece(file, heeds)?.0,
        };

        self.says_once_what_it_lacks(file, &spoken, heard);

        Ok(Heard {
            piece,
            begins_after: spoken.begins_after_in(None),
            spoken: Some(Arc::new(spoken)),
        })
    }

    pub fn read_for_a_film(&self, file: &str, film_lasts: f64, heard: HeardIn) -> Dubbed {
        let heeds = Heeds::TheFilmItIsBeside;
        let mut spoken = self
            .spoken_beside(file, heeds, || {
                Ok(Told {
                    lasts: film_lasts,
                    begins_after: 0.0,
                })
            })
            .unwrap_or_default();

        let in_a_language = spoken
            .as_mut()
            .and_then(|spoken| self.piece_in_a_language(file, spoken, (heard, heeds)));
        let sound = in_a_language.or_else(|| {
            self.piece(file, heeds)
                .map(|(piece, _)| piece)
                .inspect_err(|error| {
                    tracing::info!(
                        error = error as &dyn std::error::Error,
                        file,
                        "a video is shown without its sound"
                    );
                })
                .ok()
        });

        if let Some(spoken) = &spoken {
            self.says_once_what_it_lacks(file, spoken, heard);
        }

        Dubbed {
            sound,
            spoken: spoken.map(Arc::new),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
