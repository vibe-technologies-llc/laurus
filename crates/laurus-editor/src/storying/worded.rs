use std::{fmt::Write as _, path::PathBuf, time::Instant};

use laurus_asset::files;
use laurus_runtime::{Language, Saying, WordTables, settings::languages};
use laurus_scene::story::Does;

use crate::{bench::Bench, error::Error, panels::inspector::material::name_of, speaking::Written};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InATable {
    Nothing,
    Plain(String),
    Counted(String),
}

impl InATable {
    fn of(saying: Option<&Saying>) -> Self {
        match saying {
            None => Self::Nothing,
            Some(Saying::Plain(phrase)) => Self::Plain(phrase.as_written()),
            Some(counted @ Saying::Counted { .. }) => Self::Counted(counted.as_written()),
        }
    }
}

impl Bench {
    pub fn languages_of_words(&self) -> Vec<Language> {
        let speech = &self.speaking.speech;
        let made_in = speech.made_in();
        let there = speech.languages_of_the_game();

        languages()
            .iter()
            .copied()
            .filter(|language| *language == made_in)
            .chain(languages().iter().copied().filter(|language| {
                *language != made_in
                    && (there.contains(language) || self.storying.languages.contains(language))
            }))
            .collect()
    }

    pub fn is_said_in(&self, language: Language, key: &str) -> InATable {
        match self.speaking.written.get(&(language, key.to_owned())) {
            Some(written) => InATable::Plain(written.says.clone()),
            None => InATable::of(self.speaking.speech.saying_in(language, key)),
        }
    }

    pub fn has_a_key_say(&mut self, (language, key): (Language, &str), says: &str) -> bool {
        let Some(at) = self.where_words_are_kept() else {
            self.tried::<()>(Err(Error::NoProjectForWords));

            return false;
        };

        let written = WordTables::there(&at)
            .and_then(|tables| tables.says((language, key), says))
            .map_err(|source| Error::WritingWords {
                key: key.to_owned(),
                source: Box::new(source),
            });

        if self.tried(written).is_none() {
            return false;
        }

        self.speaking.written.insert(
            (language, key.to_owned()),
            Written {
                says: says.to_owned(),
                at: Instant::now(),
            },
        );

        true
    }

    fn where_words_are_kept(&self) -> Option<PathBuf> {
        let scene = self.document.as_ref()?.path();

        if files::is_file(scene) {
            return Some(scene.to_owned());
        }

        self.project.as_ref().map(|project| project.folder.clone())
    }

    fn is_a_key_of_somebody(&self, key: &str) -> bool {
        let is_said = self
            .languages_of_words()
            .into_iter()
            .any(|language| self.is_said_in(language, key) != InATable::Nothing);
        let is_named = self
            .what_was_told()
            .is_some_and(|told| told.story.nodes.values().any(|node| names(&node.does, key)));

        is_said || is_named
    }

    pub fn a_free_key(&self, file: &str, within: &str) -> String {
        let like = format!("{}.{within}", name_of(file).replace('.', "-"));
        let mut key = like.clone();
        let mut more = 2;

        while self.is_a_key_of_somebody(&key) {
            key.clone_from(&like);
            write!(key, "-{more}").ok();
            more += 1;
        }

        key
    }
}

fn names(does: &Does, key: &str) -> bool {
    let is_answered = match does {
        Does::Question { answers, .. } => answers.iter().any(|answer| answer.key == key),
        _ => false,
    };

    is_answered || does.spoken().iter().any(|spoken| spoken.key == key)
}
