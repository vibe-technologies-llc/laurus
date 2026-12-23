use std::{
    fmt,
    sync::{Arc, LazyLock},
};

use laurus_interface::{ENGLISH, Language, Speech, Tongue, Values, Vocabulary};

const TABLES: [(Language, &str); 1] = [(ENGLISH, include_str!("../../words/en.toml"))];

static WORDS: LazyLock<Vec<(Language, Arc<Vocabulary>)>> = LazyLock::new(|| {
    TABLES
        .iter()
        .filter_map(|(language, text)| {
            let words = Vocabulary::read(text)
                .inspect_err(|error| {
                    tracing::error!(
                        error = error as &dyn std::error::Error,
                        language,
                        "a table of the words of the engine makes no sense"
                    );
                })
                .ok()?;

            Some((*language, Arc::new(words)))
        })
        .collect()
});

static IN_ENGLISH: LazyLock<Speech> = LazyLock::new(|| {
    let tongues = WORDS
        .iter()
        .filter(|(language, _)| *language == ENGLISH)
        .map(|(language, words)| Tongue {
            language,
            of_the_game: Vec::new(),
            of_the_engine: Some(Arc::clone(words)),
        })
        .collect();

    Speech::of(tongues, None, [].into())
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineWords(&'static str);

pub fn words_in(language: Language) -> Option<Arc<Vocabulary>> {
    WORDS
        .iter()
        .find(|(of, _)| *of == language)
        .map(|(_, words)| Arc::clone(words))
}

pub fn in_english() -> &'static Speech {
    &IN_ENGLISH
}

pub fn said_by(speech: &Speech, key: &str) -> Option<String> {
    speech.says(key, &Values::new()).says
}

pub fn said_by_the_name(speech: &Speech, of: &str, named: &str) -> Option<String> {
    let name: String = named
        .chars()
        .map(|letter| {
            if letter.is_alphanumeric() || letter == '_' {
                letter.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();

    said_by(speech, &format!("engine.{of}.{name}"))
}

impl EngineWords {
    pub const fn by(key: &'static str) -> Self {
        Self(key)
    }

    pub const fn key(self) -> &'static str {
        self.0
    }

    pub fn said_by(self, speech: &Speech) -> String {
        self.said_with(speech, &Values::new())
    }

    pub fn said_with(self, speech: &Speech, values: &Values) -> String {
        speech
            .says(self.0, values)
            .says
            .or_else(|| in_english().says(self.0, values).says)
            .unwrap_or_else(|| self.0.to_owned())
    }
}

impl fmt::Display for EngineWords {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.said_by(in_english()))
    }
}

#[cfg(test)]
pub fn tables() -> &'static [(Language, &'static str)] {
    &TABLES
}
