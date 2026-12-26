use std::{collections::BTreeMap, fmt};

use glam::DVec3;
use laurus_scene::Value;

use crate::said::Said;

const MOST_ROWS: usize = 24;
const MOST_CHOICES: usize = 64;
const LONGEST_NAME: usize = 60;
const LONGEST_SENTENCE: usize = 400;
pub const LONGEST_TEXT_GIVEN: usize = 4096;
const FARTHEST: f64 = 1e7;
const BRIGHTEST: f64 = 100.0;

const NAME: &str = "name";
const SAYS: &str = "says";
const KEY: &str = "key";
const TAKES: &str = "takes";
const KIND: &str = "kind";
const FIRST: &str = "first";
const LEAST: &str = "least";
const MOST: &str = "most";
const OF: &str = "of";
const KINDS: &str = "number, whole, text, flag, colour, one_of, entity or chosen";

type Table = BTreeMap<String, Said>;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Number { least: f64, most: f64 },
    Whole { least: f64, most: f64 },
    Text,
    Flag,
    Colour,
    OneOf(Vec<String>),
    Entity,
    Chosen,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub says: String,
    pub kind: Kind,
    pub first: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub name: String,
    pub says: String,
    pub key: Option<String>,
    pub takes: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    TheTool,
    TheRowAt(usize),
    TheRow(String),
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Misdescribed {
    #[error("it has no function tool(), which says what the tool is")]
    SaysNothing,
    #[error("it has no function runs(given), which does what the tool is for")]
    RunsNothing,
    #[error("tool() has to give a table of name, says and takes")]
    NoTable,
    #[error("{whose} has to say its {what}")]
    Lacks { whose: Whose, what: &'static str },
    #[error("{what} of {whose} has to be {takes}")]
    OfAnotherKind {
        whose: Whose,
        what: &'static str,
        takes: &'static str,
    },
    #[error("{what} of {whose} is past {most} letters")]
    TooLong {
        whose: Whose,
        what: &'static str,
        most: usize,
    },
    #[error("{whose} has more than {most} {what}")]
    TooMany {
        whose: Whose,
        what: &'static str,
        most: usize,
    },
    #[error("{whose} takes no {word}")]
    TakesNo { whose: Whose, word: String },
    #[error("two rows are called {name}")]
    TwoOfOneName { name: String },
    #[error("{name} cannot be the name of a row: small letters, digits and _ are, a letter first")]
    NoNameOfARow { name: String },
    #[error("least is past most in {whose}")]
    LeastPastMost { whose: Whose },
    #[error("first of {whose} has to be {kind}")]
    NotToBeginWith { whose: Whose, kind: Box<Kind> },
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Ungiven {
    #[error("{row} takes {kind}")]
    Unfit { row: String, kind: Box<Kind> },
    #[error("it takes no {name}; it takes {}", all_of(there_are))]
    NoSuchRow {
        name: String,
        there_are: Vec<String>,
    },
    #[error("{row} is the entities chosen, and is given by choosing them")]
    GivenByChoosing { row: String },
    #[error("more than {most} entities are chosen")]
    TooManyChosen { most: usize },
}

fn all_of(names: &[String]) -> String {
    if names.is_empty() {
        "nothing".to_owned()
    } else {
        names.join(", ")
    }
}

impl fmt::Display for Whose {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TheTool => formatter.write_str("the tool"),
            Self::TheRowAt(nth) => write!(formatter, "row {nth}"),
            Self::TheRow(name) => write!(formatter, "the row {name}"),
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number { least, most } => write!(formatter, "a number from {least} to {most}"),

            Self::Whole { least, most } => {
                write!(formatter, "a whole number from {least} to {most}")
            }

            Self::Text => write!(formatter, "a text of at most {LONGEST_TEXT_GIVEN} bytes"),
            Self::Flag => formatter.write_str("true or false"),
            Self::Colour => formatter.write_str("a colour of three numbers"),
            Self::OneOf(choices) => write!(formatter, "one of {}", choices.join(", ")),
            Self::Entity => formatter.write_str("the id of an entity, or an empty text for none"),
            Self::Chosen => formatter.write_str("the entities chosen"),
        }
    }
}

fn refuses_unknown_words(table: &Table, whose: &Whose, known: &[&str]) -> Result<(), Misdescribed> {
    match table.keys().find(|word| !known.contains(&word.as_str())) {
        Some(word) => Err(Misdescribed::TakesNo {
            whose: whose.clone(),
            word: word.clone(),
        }),
        None => Ok(()),
    }
}

fn text(
    table: &Table,
    whose: &Whose,
    (what, most): (&'static str, usize),
) -> Result<Option<String>, Misdescribed> {
    let text = match table.get(what) {
        None | Some(Said::Nothing) => return Ok(None),
        Some(Said::Text(text)) if !text.chars().any(char::is_control) => text.trim().to_owned(),

        Some(_) => {
            return Err(Misdescribed::OfAnotherKind {
                whose: whose.clone(),
                what,
                takes: "a text on one line",
            });
        }
    };

    if text.chars().count() > most {
        return Err(Misdescribed::TooLong {
            whose: whose.clone(),
            what,
            most,
        });
    }

    Ok((!text.is_empty()).then_some(text))
}

fn text_needed(
    table: &Table,
    whose: &Whose,
    (what, most): (&'static str, usize),
) -> Result<String, Misdescribed> {
    text(table, whose, (what, most))?.ok_or_else(|| Misdescribed::Lacks {
        whose: whose.clone(),
        what,
    })
}

fn bound(
    table: &Table,
    whose: &Whose,
    (what, unsaid): (&'static str, f64),
) -> Result<f64, Misdescribed> {
    let number = match table.get(what) {
        None | Some(Said::Nothing) => return Ok(unsaid),
        Some(Said::Count(count)) => Some(*count as f64),
        Some(Said::Number(number)) => Some(*number),
        Some(_) => None,
    };

    number
        .filter(|number| number.abs() <= FARTHEST)
        .ok_or_else(|| Misdescribed::OfAnotherKind {
            whose: whose.clone(),
            what,
            takes: "a number no farther than ten million from zero",
        })
}

fn bounds(table: &Table, whose: &Whose) -> Result<[f64; 2], Misdescribed> {
    let least = bound(table, whose, (LEAST, -FARTHEST))?;
    let most = bound(table, whose, (MOST, FARTHEST))?;

    if least > most {
        return Err(Misdescribed::LeastPastMost {
            whose: whose.clone(),
        });
    }

    Ok([least, most])
}

fn choices(table: &Table, whose: &Whose) -> Result<Vec<String>, Misdescribed> {
    let of_another_kind = || Misdescribed::OfAnotherKind {
        whose: whose.clone(),
        what: OF,
        takes: "a list of texts, each another and none empty",
    };

    let Some(Said::List(all)) = table.get(OF) else {
        return Err(Misdescribed::Lacks {
            whose: whose.clone(),
            what: OF,
        });
    };

    if all.len() > MOST_CHOICES {
        return Err(Misdescribed::TooMany {
            whose: whose.clone(),
            what: "choices",
            most: MOST_CHOICES,
        });
    }

    let mut choices = Vec::new();

    for said in all {
        match said {
            Said::Text(choice)
                if !choice.is_empty()
                    && choice.chars().count() <= LONGEST_NAME
                    && !choice.chars().any(char::is_control)
                    && !choices.contains(choice) =>
            {
                choices.push(choice.clone());
            }

            _ => return Err(of_another_kind()),
        }
    }

    if choices.is_empty() {
        return Err(of_another_kind());
    }

    Ok(choices)
}

fn is_a_name_of_a_row(name: &str) -> bool {
    name.starts_with(|letter: char| letter.is_ascii_lowercase())
        && name
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '_')
}

impl Kind {
    fn read(table: &Table, whose: &Whose) -> Result<Self, Misdescribed> {
        let word = text_needed(table, whose, (KIND, LONGEST_NAME))?;

        let (kind, takes): (_, &[&str]) = match word.as_str() {
            "number" => {
                let [least, most] = bounds(table, whose)?;

                (Self::Number { least, most }, &[FIRST, LEAST, MOST])
            }

            "whole" => {
                let [least, most] = bounds(table, whose)?;

                let [least, most] = [least.ceil(), most.floor()];

                if least > most {
                    return Err(Misdescribed::LeastPastMost {
                        whose: whose.clone(),
                    });
                }

                (Self::Whole { least, most }, &[FIRST, LEAST, MOST])
            }

            "one_of" => (Self::OneOf(choices(table, whose)?), &[FIRST, OF]),
            "text" => (Self::Text, &[FIRST]),
            "flag" => (Self::Flag, &[FIRST]),
            "colour" => (Self::Colour, &[FIRST]),
            "entity" => (Self::Entity, &[FIRST]),
            "chosen" => (Self::Chosen, &[]),

            _ => {
                return Err(Misdescribed::OfAnotherKind {
                    whose: whose.clone(),
                    what: KIND,
                    takes: KINDS,
                });
            }
        };
        let known: Vec<&str> = [NAME, SAYS, KIND].iter().chain(takes).copied().collect();

        refuses_unknown_words(table, whose, &known)?;

        Ok(kind)
    }

    pub const fn word(&self) -> &'static str {
        match self {
            Self::Number { .. } => "number",
            Self::Whole { .. } => "whole",
            Self::Text => "text",
            Self::Flag => "flag",
            Self::Colour => "colour",
            Self::OneOf(_) => "one_of",
            Self::Entity => "entity",
            Self::Chosen => "chosen",
        }
    }

    fn unsaid(&self) -> Value {
        match self {
            Self::Number { least, most } | Self::Whole { least, most } => {
                Value::Number(0.0_f64.clamp(*least, *most))
            }

            Self::Text | Self::Entity => Value::Text(String::new()),
            Self::Flag => Value::Flag(false),
            Self::Colour => Value::Three([1.0; 3]),
            Self::OneOf(choices) => Value::Text(choices.first().cloned().unwrap_or_default()),
            Self::Chosen => Value::Nothing,
        }
    }

    fn said(&self, value: &Value) -> Option<Said> {
        match (self, value) {
            (Self::Number { least, most }, Value::Number(number)) => (*least..=*most)
                .contains(number)
                .then_some(Said::Number(*number)),

            (Self::Whole { least, most }, Value::Number(number)) => (number.fract() == 0.0
                && (*least..=*most).contains(number))
            .then_some(Said::Count(*number as i64)),

            (Self::Text, Value::Text(text)) => {
                (text.len() <= LONGEST_TEXT_GIVEN).then(|| Said::Text(text.clone()))
            }

            (Self::Flag, Value::Flag(flag)) => Some(Said::Flag(*flag)),

            (Self::Colour, Value::Three(three)) => three
                .iter()
                .all(|channel| channel.abs() <= BRIGHTEST)
                .then_some(Said::Vector(DVec3::from(*three))),

            (Self::OneOf(choices), Value::Text(text)) => {
                choices.contains(text).then(|| Said::Text(text.clone()))
            }

            (Self::Entity, Value::Text(id)) if id.is_empty() => Some(Said::Nothing),

            (Self::Entity, Value::Text(id)) => {
                (id.len() <= LONGEST_TEXT_GIVEN).then(|| Said::Text(id.clone()))
            }

            _ => None,
        }
    }
}

impl Row {
    fn read(said: &Said, nth: usize) -> Result<Self, Misdescribed> {
        let whose = Whose::TheRowAt(nth);
        let Said::Table(table) = said else {
            return Err(Misdescribed::OfAnotherKind {
                whose: Whose::TheTool,
                what: TAKES,
                takes: "a list of tables, each a row",
            });
        };

        let name = text_needed(table, &whose, (NAME, LONGEST_NAME))?;

        if !is_a_name_of_a_row(&name) {
            return Err(Misdescribed::NoNameOfARow { name });
        }

        let whose = Whose::TheRow(name.clone());
        let kind = Kind::read(table, &whose)?;

        let first = match table.get(FIRST) {
            None | Some(Said::Nothing) => kind.unsaid(),

            Some(first) => first
                .value()
                .filter(|first| kind.said(first).is_some())
                .ok_or_else(|| Misdescribed::NotToBeginWith {
                    whose: whose.clone(),
                    kind: Box::new(kind.clone()),
                })?,
        };

        Ok(Self {
            says: text(table, &whose, (SAYS, LONGEST_SENTENCE))?.unwrap_or_default(),
            name,
            kind,
            first,
        })
    }

    pub fn is_fit(&self, value: &Value) -> bool {
        self.kind.said(value).is_some()
    }
}

impl About {
    pub(super) fn read(said: Said) -> Result<Self, Misdescribed> {
        let whose = Whose::TheTool;
        let Said::Table(table) = said else {
            return Err(Misdescribed::NoTable);
        };

        refuses_unknown_words(&table, &whose, &[NAME, SAYS, KEY, TAKES])?;

        let rows: &[Said] = match table.get(TAKES) {
            None | Some(Said::Nothing) => &[],
            Some(Said::List(rows)) => rows,

            Some(_) => {
                return Err(Misdescribed::OfAnotherKind {
                    whose,
                    what: TAKES,
                    takes: "a list of tables, each a row",
                });
            }
        };

        if rows.len() > MOST_ROWS {
            return Err(Misdescribed::TooMany {
                whose,
                what: "rows",
                most: MOST_ROWS,
            });
        }

        let mut takes: Vec<Row> = Vec::new();

        for (index, said) in rows.iter().enumerate() {
            let row = Row::read(said, index + 1)?;

            if takes.iter().any(|before| before.name == row.name) {
                return Err(Misdescribed::TwoOfOneName { name: row.name });
            }

            takes.push(row);
        }

        Ok(Self {
            name: text_needed(&table, &whose, (NAME, LONGEST_NAME))?,
            says: text(&table, &whose, (SAYS, LONGEST_SENTENCE))?.unwrap_or_default(),
            key: text(&table, &whose, (KEY, LONGEST_NAME))?,
            takes,
        })
    }

    pub fn asks_for_anything(&self) -> bool {
        !self.takes.is_empty()
    }

    pub fn given(
        &self,
        values: &BTreeMap<String, Value>,
        chosen: &[String],
    ) -> Result<BTreeMap<String, Said>, Ungiven> {
        if chosen.len() > super::MOST_IN_A_LIST_OF_A_TOOL {
            return Err(Ungiven::TooManyChosen {
                most: super::MOST_IN_A_LIST_OF_A_TOOL,
            });
        }

        if let Some(name) = values
            .keys()
            .find(|name| self.takes.iter().all(|row| row.name != **name))
        {
            return Err(Ungiven::NoSuchRow {
                name: name.clone(),
                there_are: self.takes.iter().map(|row| row.name.clone()).collect(),
            });
        }

        self.takes
            .iter()
            .map(|row| {
                let value = values.get(&row.name);

                if row.kind == Kind::Chosen {
                    if value.is_some() {
                        return Err(Ungiven::GivenByChoosing {
                            row: row.name.clone(),
                        });
                    }

                    let chosen = chosen.iter().cloned().map(Said::Text).collect();

                    return Ok((row.name.clone(), Said::List(chosen)));
                }

                let said =
                    row.kind
                        .said(value.unwrap_or(&row.first))
                        .ok_or_else(|| Ungiven::Unfit {
                            row: row.name.clone(),
                            kind: Box::new(row.kind.clone()),
                        })?;

                Ok((row.name.clone(), said))
            })
            .collect()
    }
}
