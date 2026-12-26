use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use laurus_scene::{KeyInCode, Keyed, Keys, Registry, Scene, Written, key_in_code};
use rayon::prelude::*;
use toml::{Table, Value};

use super::{
    PLACES_OF_WORDS, SCRIPT, TEXT, files_of,
    read::{Is, Key, Read, read, text_of},
};
use crate::{
    error::Result, named::scripts::texts_of_a_script, project::Opened, speech::is_a_table_of_words,
};

const WORDS: &str = "words";
const FONT: &str = "font";
const VARIABLES: &str = "script";
const LANE: &str = "lane";
const SETS: &str = "sets";
const KEYS: &str = "keys";
const BENEATH: char = '.';

#[derive(Debug, Default)]
pub struct Asking {
    keys: BTreeSet<String>,
    beginnings: BTreeSet<String>,
    pub fonts: BTreeSet<String>,
}

pub fn scenes_and_scripts_of(
    folder: &Path,
    opened: Option<&Opened>,
) -> Result<BTreeMap<String, PathBuf>> {
    let mut found = files_of(folder, opened)?;

    found.retain(|_, path| {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| [TEXT, SCRIPT].contains(&extension))
    });

    Ok(found)
}

fn every_text_of(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(values) => values.iter().for_each(|value| every_text_of(value, found)),
        Value::Table(table) => every_text_in(table, found),
        _ => {}
    }
}

fn every_text_in(table: &Table, found: &mut Vec<String>) {
    table.values().for_each(|value| every_text_of(value, found));
}

fn keys_of_a_lane(lane: &Table) -> Vec<String> {
    let said_by = |field| lane.get(field).and_then(Value::as_str);
    let sets_a_key = said_by(SETS)
        .and_then(|sets| sets.split_once(BENEATH))
        .is_some_and(|(part, field)| {
            PLACES_OF_WORDS
                .iter()
                .any(|place| place.part == part && place.key_in == field)
        });

    said_by(KEYS)
        .filter(|_| sets_a_key)
        .and_then(|keys| Keys::read(keys).ok())
        .map_or_else(Vec::new, |keys| {
            keys.iter()
                .filter_map(|key| match &key.is {
                    Keyed::Text(text) => Some(text.to_string()),
                    Keyed::Flag(_) | Keyed::Number(_) | Keyed::Three(_) => None,
                })
                .collect()
        })
}

impl Asking {
    fn takes_text(&mut self, text: String) {
        if text.ends_with(BENEATH) {
            self.beginnings.insert(text.clone());
        }

        self.keys.insert(text);
    }

    fn takes_an_entity(&mut self, written: &Written) {
        let font = written
            .parts
            .get(WORDS)
            .and_then(|words| words.get(FONT)?.as_str())
            .filter(|font| !font.is_empty());

        self.fonts.extend(font.map(str::to_owned));

        let mut texts = written
            .parts
            .get(LANE)
            .map_or_else(Vec::new, keys_of_a_lane);

        if let Some(variables) = written.parts.get(VARIABLES) {
            every_text_in(variables, &mut texts);
        }

        texts.into_iter().for_each(|text| self.takes_text(text));
    }

    fn takes_a_script(&mut self, text: &str) {
        let texts = texts_of_a_script(text);

        self.beginnings
            .extend(texts.beginnings.into_iter().filter(|text| !text.is_empty()));
        texts
            .whole
            .into_iter()
            .for_each(|text| self.takes_text(text));
    }

    fn takes_all_of(&mut self, text: &str) {
        let Ok(table) = text.parse::<Table>() else {
            return;
        };
        let mut texts = Vec::new();

        every_text_in(&table, &mut texts);
        texts.into_iter().for_each(|text| self.takes_text(text));
    }

    fn takes_a_scene(&mut self, keys: Vec<Key>, scene: &Scene) {
        self.keys.extend(keys.into_iter().map(|key| key.key));
        scene
            .entities
            .values()
            .for_each(|written| self.takes_an_entity(written));
    }

    pub fn takes_what_the_code_asks_for(&mut self, said: &[String]) {
        for key in said.iter().filter_map(|said| key_in_code(said)) {
            match key {
                KeyInCode::Whole(key) => self.keys.insert(key.to_owned()),
                KeyInCode::Beginning(beginning) => self.beginnings.insert(beginning.to_owned()),
            };
        }
    }

    pub fn of(files: &BTreeMap<String, PathBuf>, (registry, folder): (&Registry, &Path)) -> Self {
        let read_each: Vec<(Option<Read>, &PathBuf)> = files
            .par_iter()
            .map(|(file, path)| {
                let is_authored = path.extension().is_some_and(|extension| extension == TEXT);
                let read = is_authored.then(|| read(file, path, (registry, folder)));

                (read, path)
            })
            .collect();
        let mut asking = Self::default();

        for (read, path) in read_each {
            let is_of_words = |read: &Read| read.is == Is::Said && is_a_table_of_words(path);

            match read {
                Some(read) if is_of_words(&read) => {}

                Some(Read {
                    scene: Some(scene),
                    keys,
                    ..
                }) => asking.takes_a_scene(keys, &scene),

                Some(read) => {
                    asking.keys.extend(read.keys.into_iter().map(|key| key.key));

                    if let Ok(text) = text_of(path) {
                        asking.takes_all_of(&text);
                    }
                }

                None => {
                    if let Ok(text) = text_of(path) {
                        asking.takes_a_script(&text);
                    }
                }
            }
        }

        asking
    }

    pub fn asks_for(&self, key: &str) -> bool {
        self.keys.contains(key)
            || self
                .beginnings
                .iter()
                .any(|beginning| key.starts_with(beginning.as_str()))
    }

    pub const fn keys(&self) -> &BTreeSet<String> {
        &self.keys
    }
}
