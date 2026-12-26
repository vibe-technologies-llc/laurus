use std::fmt;

use toml::{Table, value::Array};

use crate::{
    any_of::{AnyOf, MOST_ENTITIES, MOST_FILES},
    id::Id,
    keys::{Keys, Unkeyed},
    project::is_a_group_name,
    tiles::WrittenTiles,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nothing,
    Flag(bool),
    Number(f64),
    Three([f64; 3]),
    Text(String),
    Texts(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Flag,
    Number {
        least: f64,
        most: f64,
        unit: &'static str,
    },
    Place,
    Turn,
    Size,
    Colour,
    Channels {
        least: f64,
        most: f64,
    },
    Text,
    Entity,
    Entities,
    Keys,
    Files,
    OneOf(&'static [&'static str]),
    Group(&'static [&'static str]),
    Names,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub kind: Kind,
    pub says: &'static str,
    pub may_be_nothing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("is of another kind")]
    OfAnotherKind,
    #[error("is past what can be used")]
    OutOfRange,
    #[error("holds no keys: {0}")]
    Unkeyed(Unkeyed),
    #[error("names more than {most} files")]
    TooManyFiles { most: usize },
    #[error("names more than {most} entities")]
    TooManyEntities { most: usize },
    #[error("holds more than {most} names")]
    TooManyNames { most: usize },
    #[error("holds what is no name: small letters, digits and dashes, at most {longest} of them")]
    NotAName { longest: usize },
}

const NOTHING: &str = "nothing";
const FARTHEST: f64 = 1e7;
const THINNEST: f64 = 1e-4;
const HALF_A_TURN: f64 = 180.0;
pub const MOST_NAMES: usize = 16;
pub const LONGEST_A_NAME: usize = 64;
pub const ALL_GROUPS: &str = "all";

fn is_a_group_of_a_project(text: &str) -> bool {
    text != ALL_GROUPS && is_a_group_name(text)
}

pub fn is_a_name(text: &str) -> bool {
    text.len() <= LONGEST_A_NAME && Id::new(text).is_some_and(|id| !id.is_inside())
}

impl Kind {
    pub const fn number(least: f64, most: f64, unit: &'static str) -> Self {
        Self::Number { least, most, unit }
    }

    pub fn held(self, value: &Value) -> Value {
        let three = |three: &[f64; 3], least: f64, most: f64| {
            Value::Three(three.map(|part| part.clamp(least, most)))
        };

        match (self, value) {
            (Self::Number { least, most, .. }, Value::Number(number)) => {
                Value::Number(number.clamp(least, most))
            }

            (Self::Place, Value::Three(said)) => three(said, -FARTHEST, FARTHEST),
            (Self::Turn, Value::Three(said)) => three(said, -HALF_A_TURN, HALF_A_TURN),
            (Self::Size, Value::Three(said)) => three(said, THINNEST, FARTHEST),
            (Self::Colour, Value::Three(said)) => three(said, 0.0, 1.0),
            (Self::Channels { least, most }, Value::Three(said)) => three(said, least, most),
            _ => value.clone(),
        }
    }

    pub(crate) fn refuses(self, value: &Value) -> Option<Refused> {
        let fits = match (self, value) {
            (Self::Flag, Value::Flag(_)) | (Self::Text | Self::Entity, Value::Text(_)) => true,

            (Self::Number { least, most, .. }, Value::Number(number)) => {
                (least..=most).contains(number)
            }

            (Self::Place, Value::Three(three)) => three.iter().all(|part| part.abs() <= FARTHEST),

            (Self::Turn, Value::Three(three)) => three.iter().all(|part| part.abs() <= HALF_A_TURN),

            (Self::Size, Value::Three(three)) => three
                .iter()
                .all(|part| (THINNEST..=FARTHEST).contains(part)),

            (Self::Colour, Value::Three(three)) => {
                three.iter().all(|part| (0.0..=1.0).contains(part))
            }

            (Self::Channels { least, most }, Value::Three(three)) => {
                three.iter().all(|part| (least..=most).contains(part))
            }

            (Self::Keys, Value::Text(text)) => {
                return Keys::read(text).err().map(Refused::Unkeyed);
            }

            (Self::Files, Value::Text(text)) => {
                return (AnyOf::read(text).len() > MOST_FILES)
                    .then_some(Refused::TooManyFiles { most: MOST_FILES });
            }

            (Self::Entities, Value::Text(text)) => {
                return (AnyOf::read(text).len() > MOST_ENTITIES).then_some(
                    Refused::TooManyEntities {
                        most: MOST_ENTITIES,
                    },
                );
            }

            (Self::OneOf(choices), Value::Text(text)) => choices.contains(&text.as_str()),

            (Self::Group(firsts), Value::Text(text)) => {
                firsts.contains(&text.as_str()) || is_a_group_of_a_project(text)
            }

            (Self::Names, Value::Texts(names)) => {
                if names.len() > MOST_NAMES {
                    return Some(Refused::TooManyNames { most: MOST_NAMES });
                }

                return (!names.iter().all(|name| is_a_name(name))).then_some(Refused::NotAName {
                    longest: LONGEST_A_NAME,
                });
            }

            _ => return Some(Refused::OfAnotherKind),
        };

        (!fits).then_some(Refused::OutOfRange)
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flag => formatter.write_str("true or false"),

            Self::Number {
                least,
                most,
                unit: "",
            } => write!(formatter, "{least} to {most}"),

            Self::Number { least, most, unit } => write!(formatter, "{least} to {most} {unit}"),
            Self::Place => formatter.write_str("three numbers, in metres"),

            Self::Turn => {
                formatter.write_str("three numbers, for bearing, pitch and roll, in degrees")
            }

            Self::Size => formatter.write_str("three lengths, in metres"),
            Self::Colour => formatter.write_str("three numbers from 0 to 1"),

            Self::Channels { least, most } => write!(
                formatter,
                "three numbers from {least} to {most}, for red, green and blue"
            ),

            Self::Text => formatter.write_str("text"),
            Self::Entity => formatter.write_str("the id of an entity"),
            Self::Entities => formatter.write_str("the id of an entity, or of several, one a line"),
            Self::Keys => formatter.write_str("keys, one a line"),
            Self::Files => formatter.write_str("a file, or several, one a line"),
            Self::OneOf(choices) => formatter.write_str(&choices.join(" or ")),

            Self::Group(firsts) => write!(
                formatter,
                "{}, or a group of the project's own",
                firsts.join(" or ")
            ),
            Self::Names => formatter.write_str("a list of names"),
        }
    }
}

impl fmt::Display for Field {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.name, self.kind)?;

        if self.may_be_nothing {
            formatter.write_str(", or nothing")?;
        }

        Ok(())
    }
}

impl Field {
    pub fn refuses(&self, value: &Value) -> Option<Refused> {
        match value {
            Value::Nothing if self.may_be_nothing => None,
            _ => self.kind.refuses(value),
        }
    }
}

impl Value {
    pub fn read(written: &toml::Value) -> Option<Self> {
        let number = |written: &toml::Value| match written {
            toml::Value::Float(number) => Some(*number),
            toml::Value::Integer(number) => Some(*number as f64),
            _ => None,
        };

        match written {
            toml::Value::Boolean(flag) => Some(Self::Flag(*flag)),
            toml::Value::String(text) => Some(Self::Text(text.clone())),

            toml::Value::Array(array) => {
                let texts: Option<Vec<String>> = array
                    .iter()
                    .map(|written| written.as_str().map(str::to_owned))
                    .collect();

                if let Some(texts) = texts {
                    return Some(Self::Texts(texts));
                }

                let three: Vec<f64> = array.iter().map(number).collect::<Option<_>>()?;

                Some(Self::Three(three.try_into().ok()?))
            }

            toml::Value::Table(table) => {
                let is_nothing = table.len() == 1
                    && table
                        .get(NOTHING)
                        .is_some_and(|nothing| nothing.as_bool() == Some(true));

                is_nothing.then_some(Self::Nothing)
            }

            written => number(written).map(Self::Number),
        }
    }

    pub fn said(&self) -> toml::Value {
        self.written()
            .unwrap_or_else(|| Table::from_iter([(NOTHING.to_owned(), true.into())]).into())
    }

    pub fn written(&self) -> Option<toml::Value> {
        match self {
            Self::Nothing => None,
            Self::Flag(flag) => Some(toml::Value::Boolean(*flag)),
            Self::Number(number) => Some(toml::Value::Float(*number)),

            Self::Three(three) => Some(toml::Value::Array(
                three
                    .iter()
                    .copied()
                    .map(toml::Value::Float)
                    .collect::<Array>(),
            )),

            Self::Text(text) => Some(toml::Value::String(text.clone())),

            Self::Texts(texts) => Some(toml::Value::Array(
                texts.iter().cloned().map(toml::Value::String).collect(),
            )),
        }
    }
}

pub trait Holds: Sized {
    const MAY_BE_NOTHING: bool = false;

    fn shown(&self) -> Value;
    fn taken(value: &Value) -> Option<Self>;

    fn grid(&self) -> Option<&WrittenTiles> {
        None
    }

    fn laid(_grid: &WrittenTiles) -> Option<Self> {
        None
    }
}

pub(crate) fn as_it_is_said(number: f32) -> f64 {
    number
        .to_string()
        .parse()
        .unwrap_or_else(|_| f64::from(number))
}

impl Holds for bool {
    fn shown(&self) -> Value {
        Value::Flag(*self)
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Flag(flag) => Some(*flag),
            _ => None,
        }
    }
}

impl Holds for f64 {
    fn shown(&self) -> Value {
        Value::Number(*self)
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Number(number) => Some(*number),
            _ => None,
        }
    }
}

impl Holds for f32 {
    fn shown(&self) -> Value {
        Value::Number(as_it_is_said(*self))
    }

    fn taken(value: &Value) -> Option<Self> {
        f64::taken(value).map(|number| number as Self)
    }
}

impl Holds for u32 {
    fn shown(&self) -> Value {
        Value::Number(f64::from(*self))
    }

    fn taken(value: &Value) -> Option<Self> {
        let number = f64::taken(value)?;

        (number.fract() == 0.0 && (0.0..=f64::from(Self::MAX)).contains(&number))
            .then_some(number as Self)
    }
}

impl Holds for i32 {
    fn shown(&self) -> Value {
        Value::Number(f64::from(*self))
    }

    fn taken(value: &Value) -> Option<Self> {
        let number = f64::taken(value)?;

        (number.fract() == 0.0 && (f64::from(Self::MIN)..=f64::from(Self::MAX)).contains(&number))
            .then_some(number as Self)
    }
}

impl Holds for [f64; 3] {
    fn shown(&self) -> Value {
        Value::Three(*self)
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Three(three) => Some(*three),
            _ => None,
        }
    }
}

impl Holds for [f32; 3] {
    fn shown(&self) -> Value {
        Value::Three(self.map(as_it_is_said))
    }

    fn taken(value: &Value) -> Option<Self> {
        <[f64; 3]>::taken(value).map(|three| three.map(|part| part as f32))
    }
}

impl Holds for String {
    fn shown(&self) -> Value {
        Value::Text(self.clone())
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Text(text) => Some(text.clone()),
            _ => None,
        }
    }
}

impl Holds for Vec<String> {
    fn shown(&self) -> Value {
        Value::Texts(self.clone())
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Texts(texts) => Some(texts.clone()),
            _ => None,
        }
    }
}

impl<T: Holds> Holds for Option<T> {
    const MAY_BE_NOTHING: bool = true;

    fn shown(&self) -> Value {
        self.as_ref().map_or(Value::Nothing, Holds::shown)
    }

    fn taken(value: &Value) -> Option<Self> {
        match value {
            Value::Nothing => Some(None),
            value => T::taken(value).map(Some),
        }
    }
}

pub type Step = fn(Table) -> Table;
