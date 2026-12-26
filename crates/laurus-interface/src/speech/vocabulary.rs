mod amended;

use std::{collections::BTreeMap, fmt};

use laurus_scene::{Step, undated};
use toml::{Table, Value};

pub use self::amended::Said;
pub(super) use self::amended::quoted;
use super::{
    language::Form,
    phrase::{NamesNoValue, Phrase},
};
use crate::{
    error::{Error, Result},
    marked::said_but_for_marks,
};

pub const MOST_BYTES_OF_WORDS: usize = 1 << 24;
pub const KIND: &str = "words";

const STEPS: &[Step] = &[];
const BY: &str = "by";
pub const MOST_KEYS: usize = 1 << 17;
pub const MOST_BYTES_OF_ONE: usize = 1 << 14;
const DEEPEST: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    NoText,
    NoFormForTheOthers,
    NamesNoValue,
    CountsWhatIsNoName,
    SaidTwice,
    TooLong,
    TooDeep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub key: String,
    pub wrong: Wrong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saying {
    Plain(Phrase),
    Counted {
        by: Option<String>,
        forms: BTreeMap<Form, Phrase>,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vocabulary {
    says: BTreeMap<String, Saying>,
    faults: Vec<Fault>,
}

impl fmt::Display for Wrong {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoText => formatter.write_str("is neither a text nor a table of keys"),
            Self::NoFormForTheOthers => formatter.write_str(
                "has forms for some counts and none called other, which stands for the rest",
            ),
            Self::NamesNoValue => formatter.write_str(
                "has a brace that names no value; a brace that is meant is written twice",
            ),

            Self::CountsWhatIsNoName => {
                formatter.write_str("counts by something other than the name of a value")
            }

            Self::SaidTwice => formatter.write_str("is said twice"),
            Self::TooLong => write!(formatter, "is longer than {MOST_BYTES_OF_ONE} bytes"),
            Self::TooDeep => write!(formatter, "lies more than {DEEPEST} tables deep"),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "`{}` {}", self.key, self.wrong)
    }
}

impl Saying {
    pub fn counted_by(&self, is_a_number: impl Fn(&str) -> bool) -> Option<&str> {
        let Self::Counted { by, forms } = self else {
            return None;
        };

        by.as_deref().or_else(|| {
            forms
                .get(&Form::Other)?
                .names()
                .find(|name| is_a_number(name))
        })
    }

    pub fn phrases(&self) -> Vec<&Phrase> {
        match self {
            Self::Plain(phrase) => vec![phrase],
            Self::Counted { forms, .. } => forms.values().collect(),
        }
    }

    pub fn said_apart_from_values_and_marks(&self) -> Vec<String> {
        self.phrases()
            .into_iter()
            .map(|phrase| said_but_for_marks(&phrase.text_alone()))
            .collect()
    }

    pub fn as_written(&self) -> String {
        match self {
            Self::Plain(phrase) => phrase.as_written(),
            Self::Counted { forms, .. } => forms
                .get(&Form::Other)
                .map(Phrase::as_written)
                .unwrap_or_default(),
        }
    }
}

fn is_of_forms(table: &Table) -> bool {
    table.keys().any(|key| Form::named(key).is_some())
        && table
            .iter()
            .all(|(key, says)| says.is_str() && (Form::named(key).is_some() || key == BY))
}

impl Vocabulary {
    pub fn read(text: &str) -> Result<Self> {
        let table = undated(text, KIND, STEPS).map_err(|source| Error::NotWords {
            source: Box::new(source),
        })?;
        let mut read = Self::default();

        read.takes(String::new(), table, 0)?;

        Ok(read)
    }

    fn is_wrong(&mut self, key: &str, wrong: Wrong) {
        self.faults.push(Fault {
            key: key.to_owned(),
            wrong,
        });
    }

    fn takes(&mut self, above: String, table: Table, deep: usize) -> Result<()> {
        for (name, says) in table {
            let key = if above.is_empty() {
                name
            } else {
                format!("{above}.{name}")
            };

            let saying = match says {
                Value::String(text) => self.phrase(&key, &text).map(Saying::Plain),
                Value::Table(forms) if is_of_forms(&forms) => self.counted(&key, forms),

                Value::Table(within) => {
                    if deep < DEEPEST {
                        self.takes(key, within, deep + 1)?;
                    } else {
                        self.is_wrong(&key, Wrong::TooDeep);
                    }

                    continue;
                }

                _ => {
                    self.is_wrong(&key, Wrong::NoText);

                    continue;
                }
            };

            let Some(saying) = saying else {
                continue;
            };

            if self.says.contains_key(&key) {
                self.is_wrong(&key, Wrong::SaidTwice);

                continue;
            }

            if self.says.len() >= MOST_KEYS {
                return Err(Error::TooManyKeys { most: MOST_KEYS });
            }

            self.says.insert(key, saying);
        }

        Ok(())
    }

    fn phrase(&mut self, key: &str, text: &str) -> Option<Phrase> {
        if text.len() > MOST_BYTES_OF_ONE {
            self.is_wrong(key, Wrong::TooLong);

            return None;
        }

        let (phrase, wrong) = Phrase::read(text);

        if wrong == Some(NamesNoValue) {
            self.is_wrong(key, Wrong::NamesNoValue);
        }

        Some(phrase)
    }

    fn counted(&mut self, key: &str, table: Table) -> Option<Saying> {
        let mut by = None;
        let mut forms = BTreeMap::new();

        for (name, says) in table {
            let text = says.as_str().unwrap_or_default();

            if let Some(form) = Form::named(&name) {
                forms.insert(form, self.phrase(key, text)?);
            } else {
                by = Some(text.to_owned());
            }
        }

        if by.as_ref().is_some_and(String::is_empty) {
            self.is_wrong(key, Wrong::CountsWhatIsNoName);
            by = None;
        }

        if !forms.contains_key(&Form::Other) {
            self.is_wrong(key, Wrong::NoFormForTheOthers);

            return None;
        }

        Some(Saying::Counted { by, forms })
    }

    pub fn says(&self, key: &str) -> Option<&Saying> {
        self.says.get(key)
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.says.keys().map(String::as_str)
    }

    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }

    pub fn is_empty(&self) -> bool {
        self.says.is_empty()
    }
}
