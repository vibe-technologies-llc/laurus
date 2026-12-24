use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};
use laurus_runtime::{
    Answer, Inked, Language, MadeUp, Speech, SpokenIn, Stage, VoicedIn, values_read,
};
use laurus_scene::Written as OfAnEntity;

use crate::{
    look,
    panels::inspector::noded::{self, OF_A_STORY},
};

const WORDS: &str = "words";
const KEY: &str = "key";
const GIVEN: &str = "given";
const FIELD: &str = "field";
const HINT_KEY: &str = "hint_key";
const LINE: &str = "line";
const PANEL: &str = "panel";
const CALLED_KEY: &str = "called_key";
const UNTIL_A_TABLE_IS_READ: Duration = Duration::from_secs(4);

pub struct Written {
    pub says: String,
    pub at: Instant,
}

pub struct Drawn {
    pub texture: TextureHandle,
    pub runs_left: bool,
}

#[derive(Default)]
pub struct Speaking {
    pub looked_at_in: Option<Language>,
    pub voiced_in: Option<Language>,
    pub voices: BTreeSet<Language>,
    pub speech: Speech,
    pub lacking: BTreeMap<Language, Vec<String>>,
    pub written: BTreeMap<(Language, String), Written>,
    wanted: BTreeSet<String>,
    drawn: BTreeMap<String, Drawn>,
    drawn_at: f32,
}

pub fn is_a_key(part: &str, field: &str) -> bool {
    [
        (WORDS, KEY),
        (FIELD, HINT_KEY),
        (LINE, KEY),
        (PANEL, CALLED_KEY),
    ]
    .contains(&(part, field))
        || (part, field) == (OF_A_STORY, noded::KEY)
}

fn said<'a>(written: &'a OfAnEntity, part: &str, field: &str) -> Option<&'a str> {
    written.parts.get(part)?.get(field)?.as_str()
}

fn is_spoken_in(speech: &Speech, language: Language) -> bool {
    let of_the_game = speech.languages_of_the_game();

    of_the_game.contains(&language)
        || (!of_the_game.is_empty() && MadeUp::named(language).is_some())
}

fn lacking_in(speech: &Speech) -> BTreeMap<Language, Vec<String>> {
    let mut lacking: BTreeMap<Language, Vec<String>> = BTreeMap::new();

    for one in speech.incomplete() {
        lacking
            .entry(one.language)
            .or_default()
            .push(one.to_string());
    }

    lacking
}

fn image_of(inked: &Inked) -> ColorImage {
    let pixels = inked
        .pixels
        .iter()
        .map(|[red, green, blue, covers]| {
            Color32::from_rgba_premultiplied(*red, *green, *blue, *covers)
        })
        .collect();

    ColorImage::new(inked.size.map(|side| side as usize), pixels)
}

impl Speaking {
    pub const fn spoken_in(&self) -> SpokenIn {
        match self.looked_at_in {
            Some(language) => SpokenIn::This(language),
            None => SpokenIn::WhatThePersonChose,
        }
    }

    pub const fn heard_in(&self) -> VoicedIn {
        match self.voiced_in {
            Some(language) => VoicedIn::This(language),
            None => VoicedIn::WhatThePersonChose,
        }
    }

    pub fn spoken(&self) -> Language {
        self.looked_at_in
            .filter(|language| MadeUp::named(language).is_some())
            .unwrap_or_else(|| self.speech.language())
    }

    pub fn says(&self, key: &str, given: &str) -> Answer {
        let values = values_read(given).unwrap_or_default();

        self.speech.says(key, &values)
    }

    pub fn wants_drawn(&mut self, says: &str) {
        self.wanted.insert(says.to_owned());
    }

    pub fn drawn(&self, says: &str) -> Option<&Drawn> {
        self.drawn.get(says)
    }

    pub fn follows(
        &mut self,
        stage: &mut Stage,
        foremost: Option<&OfAnEntity>,
        (context, points_a_pixel): (&Context, f32),
    ) {
        let speech = stage.speech_as_asked();

        self.voices = stage.voice_languages();

        if self.speech != speech || self.drawn_at != points_a_pixel {
            self.looked_at_in = self
                .looked_at_in
                .filter(|language| is_spoken_in(&speech, language));
            self.lacking = lacking_in(&speech);
            self.speech = speech;
            self.drawn_at = points_a_pixel;
            self.drawn.clear();
        }

        self.written.retain(|(language, key), written| {
            let is_read = self
                .speech
                .saying_in(language, key)
                .is_some_and(|saying| saying.as_written() == written.says);

            !is_read && written.at.elapsed() < UNTIL_A_TABLE_IS_READ
        });

        let wanted = std::mem::take(&mut self.wanted);
        let shown: Vec<String> = foremost
            .into_iter()
            .flat_map(|written| {
                let given = said(written, WORDS, GIVEN).unwrap_or_default();

                [
                    (WORDS, KEY, given),
                    (FIELD, HINT_KEY, ""),
                    (PANEL, CALLED_KEY, ""),
                ]
                .into_iter()
                .filter_map(|(part, field, given)| {
                    self.says(said(written, part, field)?, given).says
                })
            })
            .chain(wanted)
            .filter(|says| !says.is_ascii())
            .collect();

        self.drawn.retain(|says, _| shown.contains(says));

        for says in shown {
            if self.drawn.contains_key(&says) {
                continue;
            }

            let inked = stage.inks(&says, look::BODY / points_a_pixel);

            if inked.size.contains(&0) {
                continue;
            }

            let texture =
                context.load_texture("what a key says", image_of(&inked), TextureOptions::NEAREST);

            self.drawn.insert(
                says,
                Drawn {
                    texture,
                    runs_left: inked.runs_left,
                },
            );
        }
    }
}
