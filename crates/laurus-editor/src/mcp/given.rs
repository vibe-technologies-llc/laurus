use std::{collections::BTreeSet, fmt};

use laurus_scene::Id;
use serde_json::{Map, Value, json};

use super::refusal::{Near, Refusal, Result};
use crate::document::Unfit;

const FARTHEST: f64 = 1e7;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Text,
    Flag,
    Whole {
        least: u32,
        most: u32,
    },
    Number {
        least: f64,
        most: f64,
    },
    Three,
    Two,
    OneOf(&'static [&'static str]),
    Texts {
        most: usize,
    },
    Parts,
    Object,
    Each {
        takes: &'static [Takes],
        most: usize,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Takes {
    pub name: &'static str,
    pub kind: Kind,
    pub says: &'static str,
    pub is_needed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Given<'a> {
    of: &'a Map<String, Value>,
    takes: &'static [Takes],
}

impl Takes {
    pub const fn needed(name: &'static str, kind: Kind, says: &'static str) -> Self {
        Self {
            name,
            kind,
            says,
            is_needed: true,
        }
    }

    pub const fn may(name: &'static str, kind: Kind, says: &'static str) -> Self {
        Self {
            name,
            kind,
            says,
            is_needed: false,
        }
    }

    fn schema(&self) -> Value {
        let mut schema = self.kind.schema();

        schema["description"] = Value::from(self.says);
        schema
    }
}

pub fn schema_of(takes: &[Takes]) -> Value {
    let properties: Map<String, Value> = takes
        .iter()
        .map(|takes| (takes.name.to_owned(), takes.schema()))
        .collect();
    let needed: Vec<&str> = takes
        .iter()
        .filter(|takes| takes.is_needed)
        .map(|takes| takes.name)
        .collect();

    let mut schema = json!({ "type": "object", "additionalProperties": false });

    if !properties.is_empty() {
        schema["properties"] = Value::Object(properties);
    }

    if !needed.is_empty() {
        schema["required"] = Value::from(needed);
    }

    schema
}

fn whole_of(value: &Value) -> Option<u32> {
    let number = value.as_f64()?;

    (number.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&number))
        .then_some(number as u32)
}

fn is_a_place(value: &Value) -> bool {
    value.as_f64().is_some_and(|along| along.abs() <= FARTHEST)
}

impl Kind {
    fn schema(self) -> Value {
        match self {
            Self::Text => json!({ "type": "string" }),
            Self::Flag => json!({ "type": "boolean" }),

            Self::Whole { least, most } => {
                json!({ "type": "integer", "minimum": least, "maximum": most })
            }

            Self::Number { least, most } => {
                json!({ "type": "number", "minimum": least, "maximum": most })
            }

            Self::Three => json!({
                "type": "array",
                "items": { "type": "number", "minimum": -FARTHEST, "maximum": FARTHEST },
                "minItems": 3,
                "maxItems": 3,
            }),

            Self::Two => json!({
                "type": "array",
                "items": { "type": "number", "minimum": -FARTHEST, "maximum": FARTHEST },
                "minItems": 2,
                "maxItems": 2,
            }),

            Self::OneOf(choices) => json!({ "type": "string", "enum": choices }),

            Self::Texts { most } => json!({
                "type": "array",
                "items": { "type": "string" },
                "minItems": 1,
                "maxItems": most,
            }),

            Self::Parts => json!({
                "type": "object",
                "additionalProperties": { "type": "object" },
            }),

            Self::Object => json!({ "type": "object" }),

            Self::Each { takes, most } => json!({
                "type": "array",
                "items": schema_of(takes),
                "minItems": 1,
                "maxItems": most,
            }),
        }
    }

    fn holds(self, value: &Value) -> bool {
        let is_within = |count: usize, most: usize| (1..=most).contains(&count);

        match (self, value) {
            (Self::Text, Value::String(_)) | (Self::Flag, Value::Bool(_)) => true,

            (Self::Whole { least, most }, value) => {
                whole_of(value).is_some_and(|number| (least..=most).contains(&number))
            }

            (Self::Number { least, most }, value) => value
                .as_f64()
                .is_some_and(|number| (least..=most).contains(&number)),

            (Self::Three, Value::Array(three)) => three.len() == 3 && three.iter().all(is_a_place),

            (Self::Two, Value::Array(two)) => two.len() == 2 && two.iter().all(is_a_place),

            (Self::OneOf(choices), Value::String(text)) => choices.contains(&text.as_str()),

            (Self::Texts { most }, Value::Array(texts)) => {
                is_within(texts.len(), most) && texts.iter().all(Value::is_string)
            }

            (Self::Parts, Value::Object(parts)) => parts.values().all(Value::is_object),

            (Self::Object, Value::Object(_)) => true,

            (Self::Each { most, .. }, Value::Array(each)) => {
                is_within(each.len(), most) && each.iter().all(Value::is_object)
            }

            _ => false,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text => formatter.write_str("a text"),
            Self::Flag => formatter.write_str("true or false"),

            Self::Whole { least, most } => {
                write!(formatter, "a whole number from {least} to {most}")
            }

            Self::Number { least, most } => write!(formatter, "a number from {least} to {most}"),
            Self::Three => write!(formatter, "three numbers from -{FARTHEST} to {FARTHEST}"),
            Self::Two => write!(formatter, "two numbers from -{FARTHEST} to {FARTHEST}"),
            Self::OneOf(choices) => write!(formatter, "one of {}", choices.join(", ")),
            Self::Texts { most } => write!(formatter, "a list of 1 to {most} texts"),
            Self::Parts => formatter.write_str("an object of parts, each an object of its fields"),
            Self::Object => formatter.write_str("an object"),
            Self::Each { most, .. } => write!(formatter, "a list of 1 to {most} objects"),
        }
    }
}

impl<'a> Given<'a> {
    pub fn to(takes: &'static [Takes], of: &'a Map<String, Value>) -> Result<Self> {
        Self::read(takes, of, "")
    }

    fn read(takes: &'static [Takes], of: &'a Map<String, Value>, within: &str) -> Result<Self> {
        for name in of.keys() {
            if !takes.iter().any(|takes| takes.name == name) {
                return Err(Refusal::NoSuchArgument {
                    argument: format!("{within}{name}"),
                    near: Near::to(name, takes.iter().map(|takes| takes.name)),
                });
            }
        }

        for one in takes {
            let argument = || format!("{within}{}", one.name);

            let Some(value) = of.get(one.name).filter(|value| !value.is_null()) else {
                if one.is_needed {
                    return Err(Refusal::NoArgument {
                        argument: argument(),
                        says: one.says,
                    });
                }

                continue;
            };

            if !one.kind.holds(value) {
                return Err(Refusal::ArgumentOfAnotherKind {
                    argument: argument(),
                    takes: one.kind.to_string(),
                });
            }

            if let (Kind::Each { takes, .. }, Value::Array(each)) = (one.kind, value) {
                for (index, one) in each.iter().filter_map(Value::as_object).enumerate() {
                    Self::read(takes, one, &format!("{}[{index}].", argument()))?;
                }
            }
        }

        Ok(Self { of, takes })
    }

    fn missing(&self, name: &str) -> Refusal {
        Refusal::NoArgument {
            argument: name.to_owned(),
            says: self
                .takes
                .iter()
                .find(|takes| takes.name == name)
                .map_or("", |takes| takes.says),
        }
    }

    pub fn says(&self, name: &str) -> Option<&'a str> {
        self.of.get(name)?.as_str()
    }

    pub fn text(&self, name: &str) -> Result<&'a str> {
        self.says(name).ok_or_else(|| self.missing(name))
    }

    pub fn flag(&self, name: &str) -> bool {
        self.of.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn whole(&self, name: &str) -> Option<u32> {
        whole_of(self.of.get(name)?)
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        self.of.get(name)?.as_f64()
    }

    pub fn three(&self, name: &str) -> Option<[f64; 3]> {
        let three: Vec<f64> = self
            .of
            .get(name)?
            .as_array()?
            .iter()
            .filter_map(Value::as_f64)
            .collect();

        three.try_into().ok()
    }

    pub fn two(&self, name: &str) -> Option<[f64; 2]> {
        let two: Vec<f64> = self
            .of
            .get(name)?
            .as_array()?
            .iter()
            .filter_map(Value::as_f64)
            .collect();

        two.try_into().ok()
    }

    pub fn texts(&self, name: &str) -> impl Iterator<Item = &'a str> + use<'a> {
        self.of
            .get(name)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    pub fn has(&self, name: &str) -> bool {
        self.of.get(name).is_some_and(|value| !value.is_null())
    }

    pub fn fields(&self, name: &str) -> impl Iterator<Item = (&'a String, &'a Value)> + use<'a> {
        self.of
            .get(name)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
    }

    pub fn each(&self, name: &str) -> Vec<Self> {
        let takes = self
            .takes
            .iter()
            .find(|takes| takes.name == name)
            .and_then(|takes| match takes.kind {
                Kind::Each { takes, .. } => Some(takes),
                _ => None,
            })
            .unwrap_or_default();

        self.of
            .get(name)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
            .map(|of| Self { of, takes })
            .collect()
    }

    pub fn id(&self, name: &str) -> Result<Option<Id>> {
        self.says(name).map(id_of).transpose()
    }

    pub fn ids(&self, name: &str) -> Result<BTreeSet<Id>> {
        if !self.has(name) {
            return Err(self.missing(name));
        }

        self.texts(name).map(id_of).collect()
    }
}

pub fn id_of(word: &str) -> Result<Id> {
    Id::new(word).ok_or_else(|| Refusal::IdUnfit {
        id: word.to_owned(),
        unfit: Unfit::NotAnId,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Given, Kind, Takes, schema_of};

    const EACH: &[Takes] = &[Takes::needed("entity", Kind::Text, "The entity to change.")];
    const TAKES: &[Takes] = &[
        Takes::needed("scene", Kind::Text, "The scene."),
        Takes::may("limit", Kind::Whole { least: 1, most: 9 }, "How many."),
        Takes::may("at", Kind::Three, "Where."),
        Takes::may(
            "changes",
            Kind::Each {
                takes: EACH,
                most: 2,
            },
            "What.",
        ),
    ];

    fn refused(given: &Value) -> Option<String> {
        Given::to(TAKES, given.as_object().expect("an object"))
            .err()
            .map(|refusal| refusal.to_string())
    }

    #[test]
    fn what_is_given_is_held_to_what_is_taken_and_a_refusal_says_which_and_why() {
        assert_eq!(
            refused(
                &json!({"scene": "a", "limit": 9, "at": [0, 1.5, -2], "changes": [{"entity": "b"}]})
            ),
            None
        );
        assert_eq!(refused(&json!({"scene": "a", "limit": null})), None);
        assert_eq!(refused(&json!({"scene": "a", "limit": 3.0})), None);

        for (given, says) in [
            (json!({}), "scene is needed: The scene."),
            (
                json!({"scen": "a"}),
                "there is no argument scen; near it: scene",
            ),
            (json!({"scene": 4}), "scene takes a text"),
            (
                json!({"scene": "a", "limit": 10}),
                "limit takes a whole number from 1 to 9",
            ),
            (
                json!({"scene": "a", "limit": -1}),
                "limit takes a whole number from 1 to 9",
            ),
            (
                json!({"scene": "a", "at": [1, 2]}),
                "at takes three numbers from -10000000 to 10000000",
            ),
            (
                json!({"scene": "a", "changes": []}),
                "changes takes a list of 1 to 2 objects",
            ),
            (
                json!({"scene": "a", "changes": [{"entity": "b"}, {}]}),
                "changes[1].entity is needed: The entity to change.",
            ),
        ] {
            assert_eq!(refused(&given).as_deref(), Some(says));
        }
    }

    #[test]
    fn a_schema_says_what_each_argument_is_and_which_are_needed() {
        let schema = schema_of(TAKES);

        assert_eq!(schema["required"], json!(["scene"]));
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(
            schema["properties"]["limit"],
            json!({"type": "integer", "minimum": 1, "maximum": 9, "description": "How many."})
        );
        assert_eq!(
            schema["properties"]["changes"]["items"]["required"],
            json!(["entity"])
        );
        assert_eq!(
            schema_of(&[]),
            json!({"type": "object", "additionalProperties": false})
        );
    }
}
