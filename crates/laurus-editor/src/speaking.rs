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
const MARKED: &str = "marked";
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

pub fn is_marked_words(written: &OfAnEntity) -> bool {
    written
        .parts
        .get(WORDS)
        .and_then(|words| words.get(MARKED))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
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
        self.says_as(key, given, false)
    }

    pub fn says_as(&self, key: &str, given: &str, is_marked: bool) -> Answer {
        let values = values_read(given).unwrap_or_default();

        if is_marked {
            self.speech.says_without_marks(key, &values)
        } else {
            self.speech.says(key, &values)
        }
    }

    fn shown_for(&self, written: &OfAnEntity) -> Vec<String> {
        let given = said(written, WORDS, GIVEN).unwrap_or_default();
        let is_marked = is_marked_words(written);

        [
            (WORDS, KEY, given, is_marked),
            (FIELD, HINT_KEY, "", false),
            (PANEL, CALLED_KEY, "", false),
        ]
        .into_iter()
        .filter_map(|(part, field, given, is_marked)| {
            self.says_as(said(written, part, field)?, given, is_marked)
                .says
        })
        .collect()
    }

    pub fn wants_drawn(&mut self, says: &str) {
        self.wanted.insert(says.to_owned());
    }

    pub fn drawn(&self, says: &str) -> Option<&Drawn> {
        self.drawn.get(says)
    }

    #[cfg(test)]
    pub fn keep_drawn(&mut self, says: &str, drawn: Drawn) {
        self.drawn.insert(says.to_owned(), drawn);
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
            .flat_map(|written| self.shown_for(written))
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

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use laurus_runtime::{Speech, Tongue, Vocabulary};
    use laurus_scene::Written as OfAnEntity;
    use toml::Table;

    use super::{Speaking, is_marked_words};

    fn speaking(language: Option<&'static str>) -> Speaking {
        let tongue = |language, body| Tongue {
            language,
            of_the_game: vec![Arc::new(
                Vocabulary::read(&format!("laurus = \"words\"\nversion = 1\n{body}"))
                    .expect("words"),
            )],
            of_the_engine: None,
        };
        let speech = Speech::of(
            vec![
                tongue(
                    "en",
                    r#"
greet = "<b>Hi</b> <c warn>{who}</c> << here"
tip = "<b>Tip</b>"
close = "<u>Close</u>"
"#,
                ),
                tongue(
                    "ar",
                    r#"
greet = "<c warn>فاكهة</c>"
tip = "<b>نصيحة</b>"
close = "<u>إغلاق</u>"
"#,
                ),
            ],
            None,
            [].into(),
        )
        .speaking(language);

        Speaking {
            speech,
            ..Speaking::default()
        }
    }

    fn entity(marked: bool) -> OfAnEntity {
        let mut parts = BTreeMap::new();
        let mut words = Table::new();
        let mut field = Table::new();
        let mut panel = Table::new();

        words.insert("key".to_owned(), toml::Value::String("greet".to_owned()));
        words.insert(
            "given".to_owned(),
            toml::Value::String("who = \"Ada\"".to_owned()),
        );
        words.insert("marked".to_owned(), toml::Value::Boolean(marked));
        field.insert("hint_key".to_owned(), toml::Value::String("tip".to_owned()));
        panel.insert(
            "called_key".to_owned(),
            toml::Value::String("close".to_owned()),
        );

        parts.insert("words".to_owned(), words);
        parts.insert("field".to_owned(), field);
        parts.insert("panel".to_owned(), panel);

        OfAnEntity {
            parts,
            ..OfAnEntity::default()
        }
    }

    #[test]
    fn a_marked_words_entity_previews_without_marks_and_keeps_them_for_unmarked_hints_and_panel_names()
     {
        let english = speaking(None);
        let arabic = speaking(Some("ar"));

        let marked = entity(true);
        let unmarked = entity(false);

        assert!(is_marked_words(&marked));
        assert!(!is_marked_words(&unmarked));
        assert_eq!(
            english
                .says_as("greet", "who = \"<c warn>Ada</c>\"", true)
                .says
                .as_deref(),
            Some("Hi <c warn>Ada</c> < here")
        );
        assert_eq!(
            english
                .says_as("greet", "who = \"<c warn>Ada</c>\"", false)
                .says
                .as_deref(),
            Some("<b>Hi</b> <c warn><c warn>Ada</c></c> << here")
        );
        assert_eq!(
            english.shown_for(&marked),
            ["Hi Ada < here", "<b>Tip</b>", "<u>Close</u>"]
        );
        assert_eq!(
            english.shown_for(&unmarked),
            [
                "<b>Hi</b> <c warn>Ada</c> << here",
                "<b>Tip</b>",
                "<u>Close</u>"
            ]
        );
        assert_eq!(
            arabic.shown_for(&marked),
            ["فاكهة", "\u{200f}<b>نصيحة</b>", "\u{200f}<u>إغلاق</u>"]
        );
        assert_eq!(
            arabic.shown_for(&unmarked),
            [
                "\u{200f}<c warn>فاكهة</c>",
                "\u{200f}<b>نصيحة</b>",
                "\u{200f}<u>إغلاق</u>"
            ]
        );
    }
}
