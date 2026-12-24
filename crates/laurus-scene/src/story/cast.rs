use std::collections::{BTreeMap, BTreeSet};

use toml::Table;

use super::fields::{Fields, LONGEST_NAME, Misspelt, named, text_put};
use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    id::Id,
    nodes::Misread,
    value::Step,
};

const KIND: &str = "cast";
const STEPS: &[Step] = &[];

const PEOPLE: &str = "people";
const KEY: &str = "key";
const NAME: &str = "name";
const GROUP: &str = "group";
const PORTRAIT: &str = "portrait";
const MOODS: &str = "moods";

pub const MOST_PEOPLE: usize = 1024;
pub const MOST_MOODS: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CastFile {
    pub people: BTreeMap<Id, Person>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    pub key: String,
    pub name: String,
    pub group: String,
    pub portrait: String,
    pub moods: BTreeMap<Id, String>,
}

impl Person {
    pub(super) fn read(written: toml::Value) -> std::result::Result<Self, Misspelt> {
        let mut fields = Fields::read(written).map_err(|why| (PEOPLE.to_owned(), why))?;

        let person = Self {
            key: fields.name(KEY)?,
            name: fields.name(NAME)?,
            group: fields.name(GROUP)?,
            portrait: fields.name(PORTRAIT)?,
            moods: fields
                .table(MOODS, MOST_MOODS)?
                .into_iter()
                .map(|(mood, picture)| {
                    let wrong = |why| (format!("the portrait for {mood}"), why);
                    let picture = picture
                        .as_str()
                        .ok_or_else(|| wrong(Misread::IsOfAnotherKind))?;

                    if picture.len() > LONGEST_NAME {
                        return Err(wrong(Misread::IsTooLong));
                    }

                    Ok((named(&mood).map_err(wrong)?, picture.to_owned()))
                })
                .collect::<std::result::Result<_, _>>()?,
        };

        fields.say_no_more()?;

        Ok(person)
    }

    pub(super) fn table(&self) -> Table {
        let mut table = Table::new();

        text_put(&mut table, KEY, &self.key);
        text_put(&mut table, NAME, &self.name);
        text_put(&mut table, GROUP, &self.group);
        text_put(&mut table, PORTRAIT, &self.portrait);

        if !self.moods.is_empty() {
            let moods: Table = self
                .moods
                .iter()
                .map(|(mood, picture)| (mood.to_string(), picture.as_str().into()))
                .collect();

            table.insert(MOODS.to_owned(), moods.into());
        }

        table
    }

    pub fn portrait_in(&self, mood: &str) -> &str {
        self.moods
            .iter()
            .find(|(of, _)| of.as_str() == mood)
            .map_or(&self.portrait, |(_, picture)| picture)
    }

    fn pictures_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.moods.values_mut().chain([&mut self.portrait])
    }
}

impl CastFile {
    pub fn is_one(beginning: &str) -> bool {
        is_headed_as(beginning, KIND)
    }

    pub fn read(text: &str) -> Result<Self> {
        let of_the_file = |(field, why)| Error::FileSaysWrong {
            kind: KIND,
            field,
            why,
        };
        let mut fields = Fields::of(undated(text, KIND, STEPS)?);

        let written = fields.table(PEOPLE, MOST_PEOPLE).map_err(of_the_file)?;

        fields.say_no_more().map_err(of_the_file)?;

        let people = written
            .into_iter()
            .map(|(id, written)| {
                let of_the_person = |(field, why)| Error::PersonSaysWrong {
                    person: id.clone(),
                    field,
                    why,
                };

                let person = Person::read(written).map_err(of_the_person)?;
                let id = named(&id).map_err(|why| of_the_person((id.clone(), why)))?;

                Ok((id, person))
            })
            .collect::<Result<_>>()?;

        Ok(Self { people })
    }

    pub fn written(&self) -> String {
        let mut says = Table::new();

        if !self.people.is_empty() {
            let people: Table = self
                .people
                .iter()
                .map(|(id, person)| (id.to_string(), person.table().into()))
                .collect();

            says.insert(PEOPLE.to_owned(), people.into());
        }

        format!("{}{says}", headed(KIND, STEPS))
    }

    pub fn portraits(&self) -> BTreeSet<String> {
        self.people
            .values()
            .flat_map(|person| person.moods.values().chain([&person.portrait]))
            .filter(|picture| !picture.is_empty())
            .cloned()
            .collect()
    }

    pub fn keys(&self) -> impl Iterator<Item = (&Id, &str)> {
        self.people
            .iter()
            .map(|(id, person)| (id, person.key.as_str()))
            .filter(|(_, key)| !key.is_empty())
    }

    pub fn renamed(&self, called: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let mut renamed = self.clone();

        for person in renamed.people.values_mut() {
            for picture in person.pictures_mut() {
                if let Some(called) = called(picture).filter(|_| !picture.is_empty()) {
                    *picture = called;
                }
            }
        }

        (renamed != *self).then_some(renamed)
    }
}
