use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    path::{Component, Path},
};

use laurus_core::is_named_as_a_model;
use toml::{Table, Value};

use crate::{
    altered::altered_by,
    error::{Error, Result},
    header::{headed, undated},
    made_clip::name_of_a_made_clip,
    release::Release,
    value::Step,
};

const KIND: &str = "pack";
const NAME: &str = "name";
const RELEASE: &str = "release";
const PICTURE: &str = "picture";
const VALUES: &str = "values";
const FROM: &str = "from";
const BY: &str = "by";
const LICENCE: &str = "licence";
const TEXT: &str = "text";
const FILES: &str = "files";
const IS: &str = "is";
const MOD: &str = "mod";
const GAME: &str = "game";
const FROM_RELEASE: &str = "from_release";
const TO_RELEASE: &str = "to_release";
const NEEDS: &str = "needs";
const CANNOT_BE_WITH: &str = "cannot_be_with";
const LONGEST_TITLE: usize = 64;
const MOST_OTHERS_NAMED: usize = 64;
const LONGEST_LICENCE: usize = 256;
const OPERATORS: [&str; 3] = ["AND", "OR", "WITH"];

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Licence(String);

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sort {
    Model,
    Material,
    Sound,
    Prefab,
    Script,
    Picture,
    Font,
    #[default]
    Other,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Credit {
    pub from: Option<String>,
    pub by: Option<String>,
    pub licence: Option<Licence>,
    pub text: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub is: Sort,
    pub credit: Credit,
    besides: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Modifies {
    pub game: String,
    pub from_release: Option<Release>,
    pub to_release: Option<Release>,
    pub needs: Vec<String>,
    pub cannot_be_with: Vec<String>,
    besides: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub release: Option<String>,
    pub picture: Option<String>,
    pub values: Option<String>,
    pub credit: Credit,
    pub modifies: Option<Modifies>,
    pub files: BTreeMap<String, Item>,
    besides: Table,
}

fn is_an_id(word: &str) -> bool {
    !OPERATORS.contains(&word)
        && word
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '.' | '-' | '+' | ':'))
}

fn is_an_expression(text: &str) -> bool {
    let spaced = text.replace('(', " ( ").replace(')', " ) ");
    let mut depth = 0_usize;
    let mut wants_an_id = true;

    for word in spaced.split_whitespace() {
        match word {
            "(" if wants_an_id => depth += 1,
            ")" if !wants_an_id && depth > 0 => depth -= 1,
            operator if !wants_an_id && OPERATORS.contains(&operator) => wants_an_id = true,
            id if wants_an_id && is_an_id(id) => wants_an_id = false,
            _ => return false,
        }
    }

    depth == 0 && !wants_an_id
}

impl Licence {
    pub fn read(text: &str) -> Option<Self> {
        (text.len() <= LONGEST_LICENCE && is_an_expression(text)).then(|| Self(text.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for Licence {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Sort {
    pub const ALL: [Self; 8] = [
        Self::Model,
        Self::Material,
        Self::Sound,
        Self::Prefab,
        Self::Script,
        Self::Picture,
        Self::Font,
        Self::Other,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Material => "material",
            Self::Sound => "sound",
            Self::Prefab => "prefab",
            Self::Script => "script",
            Self::Picture => "picture",
            Self::Font => "font",
            Self::Other => "other",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|is| is.word() == word)
    }

    pub fn of(file: &str) -> Self {
        let extension = Path::new(file)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();

        match extension.as_str() {
            _ if is_named_as_a_model(Path::new(file)) => Self::Model,
            "ogg" | "opus" | "wav" | "flac" | "mp3" => Self::Sound,
            "toml" if altered_by(file).is_some() => Self::Other,
            "toml" if name_of_a_made_clip(Path::new(file)).is_none() => Self::Prefab,
            "rhai" => Self::Script,
            "png" | "jpg" | "jpeg" | "webp" | "ktx2" | "dds" | "aseprite" | "ase" | "exr"
            | "hdr" => Self::Picture,
            "ttf" | "otf" => Self::Font,
            _ => Self::Other,
        }
    }
}

pub fn is_a_name_within(file: &str) -> bool {
    let mut parts = Vec::new();

    for part in Path::new(file).components() {
        let Component::Normal(part) = part else {
            return false;
        };

        parts.push(part.to_str());
    }

    let joined: Option<Vec<&str>> = parts.into_iter().collect();

    joined.is_some_and(|parts| !parts.is_empty() && parts.join("/") == file)
}

fn said<T>(
    table: &mut Table,
    key: &'static str,
    understood: impl FnOnce(Value) -> Option<T>,
) -> Result<Option<T>> {
    table
        .remove(key)
        .map(|said| understood(said).ok_or(Error::SaysWrong { kind: KIND, key }))
        .transpose()
}

fn text(said: Value) -> Option<String> {
    match said {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn file_within(table: &mut Table, key: &'static str) -> Result<Option<String>> {
    let file = said(table, key, text)?;

    match file {
        Some(path) if !is_a_name_within(&path) => Err(Error::LeadsOut { path }),
        file => Ok(file),
    }
}

pub fn is_a_title(text: &str) -> bool {
    text.len() <= LONGEST_TITLE
        && text.chars().any(char::is_alphanumeric)
        && !text.chars().any(char::is_control)
}

fn titles(said: Value) -> Option<Vec<String>> {
    let Value::Array(said) = said else {
        return None;
    };

    if said.len() > MOST_OTHERS_NAMED {
        return None;
    }

    said.into_iter()
        .map(|title| text(title).filter(|title| is_a_title(title)))
        .collect()
}

fn written_into(table: &mut Table, key: &str, said: Option<&str>) {
    if let Some(said) = said {
        table.insert(key.to_owned(), Value::String(said.to_owned()));
    }
}

impl Credit {
    fn read(table: &mut Table) -> Result<Self> {
        Ok(Self {
            from: said(table, FROM, text)?,
            by: said(table, BY, text)?,
            licence: said(table, LICENCE, |said| Licence::read(said.as_str()?))?,
            text: file_within(table, TEXT)?,
        })
    }

    fn written_into(&self, table: &mut Table) {
        written_into(table, FROM, self.from.as_deref());
        written_into(table, BY, self.by.as_deref());
        written_into(table, LICENCE, self.licence.as_ref().map(Licence::as_str));
        written_into(table, TEXT, self.text.as_deref());
    }

    pub fn over(&self, beneath: &Self) -> Self {
        Self {
            from: self.from.clone().or_else(|| beneath.from.clone()),
            by: self.by.clone().or_else(|| beneath.by.clone()),
            licence: self.licence.clone().or_else(|| beneath.licence.clone()),
            text: self.text.clone().or_else(|| beneath.text.clone()),
        }
    }
}

impl Modifies {
    pub fn the_game(game: &str) -> Self {
        Self {
            game: game.to_owned(),
            ..Self::default()
        }
    }

    fn read(mut table: Table) -> Result<Self> {
        let wrong = |key| Error::SaysWrong { kind: KIND, key };
        let release = |said: Value| Release::read(said.as_str()?);

        let game = said(&mut table, GAME, text)?
            .filter(|game| is_a_title(game))
            .ok_or_else(|| wrong(GAME))?;
        let from_release = said(&mut table, FROM_RELEASE, release)?;
        let to_release = said(&mut table, TO_RELEASE, release)?;

        let suits_none = from_release
            .as_ref()
            .is_some_and(|lowest| !lowest.lies_between(None, to_release.as_ref()));

        if suits_none {
            return Err(wrong(TO_RELEASE));
        }

        Ok(Self {
            game,
            from_release,
            to_release,
            needs: said(&mut table, NEEDS, titles)?.unwrap_or_default(),
            cannot_be_with: said(&mut table, CANNOT_BE_WITH, titles)?.unwrap_or_default(),
            besides: table,
        })
    }

    fn written(&self) -> Table {
        let mut table = self.besides.clone();

        written_into(&mut table, GAME, Some(&self.game));

        for (key, release) in [
            (FROM_RELEASE, &self.from_release),
            (TO_RELEASE, &self.to_release),
        ] {
            let release = release.as_ref().map(Release::to_string);

            written_into(&mut table, key, release.as_deref());
        }

        for (key, others) in [(NEEDS, &self.needs), (CANNOT_BE_WITH, &self.cannot_be_with)] {
            if !others.is_empty() {
                table.insert(
                    key.to_owned(),
                    Value::Array(others.iter().cloned().map(Value::String).collect()),
                );
            }
        }

        table
    }
}

impl Item {
    pub fn of(file: &str) -> Self {
        Self {
            is: Sort::of(file),
            ..Self::default()
        }
    }

    fn read(file: &str, written: Value) -> Result<Self> {
        let Value::Table(mut table) = written else {
            return Err(Error::SaysWrong {
                kind: KIND,
                key: FILES,
            });
        };

        Ok(Self {
            is: said(&mut table, IS, |said| Sort::named(said.as_str()?))?
                .unwrap_or_else(|| Sort::of(file)),
            credit: Credit::read(&mut table)?,
            besides: table,
        })
    }

    fn written(&self) -> Table {
        let mut table = self.besides.clone();

        table.insert(IS.to_owned(), Value::String(self.is.word().to_owned()));
        self.credit.written_into(&mut table);

        table
    }
}

impl Manifest {
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    pub fn read(written: &str) -> Result<Self> {
        let mut says = undated(written, KIND, STEPS)?;

        let name = said(&mut says, NAME, text)?.unwrap_or_default();
        let release = said(&mut says, RELEASE, text)?;
        let picture = file_within(&mut says, PICTURE)?;
        let values = file_within(&mut says, VALUES)?;
        let credit = Credit::read(&mut says)?;
        let modifies = said(&mut says, MOD, |said| match said {
            Value::Table(table) => Some(table),
            _ => None,
        })?
        .map(Modifies::read)
        .transpose()?;

        if modifies.is_some() && !is_a_title(&name) {
            return Err(Error::SaysWrong {
                kind: KIND,
                key: NAME,
            });
        }

        let listed = said(&mut says, FILES, |said| match said {
            Value::Table(table) => Some(table),
            _ => None,
        })?
        .unwrap_or_default();

        let mut files = BTreeMap::new();

        for (file, written) in listed {
            if !is_a_name_within(&file) {
                return Err(Error::LeadsOut { path: file });
            }

            let item = Item::read(&file, written)?;

            files.insert(file, item);
        }

        Ok(Self {
            name,
            release,
            picture,
            values,
            credit,
            modifies,
            files,
            besides: says,
        })
    }

    pub fn written(&self) -> String {
        let mut says = Table::from_iter([(NAME.to_owned(), Value::String(self.name.clone()))]);

        written_into(&mut says, RELEASE, self.release.as_deref());
        written_into(&mut says, PICTURE, self.picture.as_deref());
        written_into(&mut says, VALUES, self.values.as_deref());
        self.credit.written_into(&mut says);

        if let Some(modifies) = &self.modifies {
            says.insert(MOD.to_owned(), Value::Table(modifies.written()));
        }

        if !self.files.is_empty() {
            let files = self
                .files
                .iter()
                .map(|(file, item)| (file.clone(), Value::Table(item.written())))
                .collect();

            says.insert(FILES.to_owned(), Value::Table(files));
        }

        says.extend(self.besides.clone());

        format!("{}\n{says}", headed(KIND, STEPS))
    }

    pub fn credit_of(&self, file: &str) -> Credit {
        self.files.get(file).map_or_else(
            || self.credit.clone(),
            |item| item.credit.over(&self.credit),
        )
    }

    pub fn licence_texts(&self) -> impl Iterator<Item = &str> {
        let mut texts: Vec<&str> = self
            .files
            .values()
            .map(|item| &item.credit)
            .chain([&self.credit])
            .filter_map(|credit| credit.text.as_deref())
            .collect();

        texts.sort_unstable();
        texts.dedup();
        texts.into_iter()
    }

    pub fn how_many(&self, is: Sort) -> usize {
        self.files.values().filter(|item| item.is == is).count()
    }
}

#[cfg(test)]
mod tests;
