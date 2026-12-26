use laurus_scene::{AnyOf, Id, Kind, Over, Registry, Scene, Stand, Written};
use toml::{Table, Value};

use super::super::{
    inspector::{after_a_number, label_of, names_a_file, written},
    picker,
};
use crate::look;

const NOTHING: &str = "Nothing";
const NOT_THERE: &str = "Not there";
const TAKEN_AWAY: &str = "Taken away";
const AS_IN_ITS_PREFAB: &str = "As in its prefab";

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub text: String,
    pub swatch: Option<[f64; 3]>,
    pub is_unsaid: bool,
}

pub struct Words<'a> {
    pub registry: &'a Registry,
    pub scenes: [Option<&'a Scene>; 3],
}

impl Said {
    pub const fn of(text: String) -> Self {
        Self {
            text,
            swatch: None,
            is_unsaid: false,
        }
    }

    fn unsaid(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            swatch: None,
            is_unsaid: true,
        }
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
}

fn three(value: &Value) -> Option<[f64; 3]> {
    let [x, y, z] = value.as_array()?.as_slice() else {
        return None;
    };

    Some([number(x)?, number(y)?, number(z)?])
}

fn in_a_row(three: [f64; 3]) -> String {
    three.map(written).join(", ")
}

fn file_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.replace('\n', ", "),
        Value::Float(number) => written(*number),
        Value::Boolean(true) => "Yes".to_owned(),
        Value::Boolean(false) => "No".to_owned(),

        Value::Array(values) => {
            let each: Vec<String> = values.iter().map(plain).collect();

            each.join(", ")
        }

        value => value.to_string(),
    }
}

fn each_of(held: &str, says: impl Fn(&str) -> String) -> String {
    let each: Vec<String> = AnyOf::read(held)
        .each()
        .filter(|one| !one.is_empty())
        .map(says)
        .collect();

    if each.is_empty() {
        NOTHING.to_owned()
    } else {
        each.join(", ")
    }
}

impl Words<'_> {
    pub fn written_of<'a>(&'a self, id: &'a Id) -> impl Iterator<Item = &'a Written> {
        self.scenes
            .into_iter()
            .flatten()
            .filter_map(move |scene| scene.entities.get(id))
    }

    pub fn name_of(&self, id: &Id) -> String {
        self.written_of(id)
            .find_map(|written| written.name.clone())
            .unwrap_or_else(|| {
                let last = id.as_str().rsplit('/').next();

                last.unwrap_or(id.as_str()).to_owned()
            })
    }

    fn entity(&self, held: &str) -> String {
        Id::new(held).map_or_else(|| held.to_owned(), |id| self.name_of(&id))
    }

    pub fn label(&self, over: &Over) -> String {
        match over {
            Over::Entity => "All of it".to_owned(),
            Over::Ring | Over::Parent => "Hangs from".to_owned(),
            Over::Name => "Name".to_owned(),
            Over::Order => "Stands by".to_owned(),
            Over::From => "Prefab".to_owned(),
            Over::Part(part) => look::spoken(part),
            Over::Field { part, field } => self.label_of(part, field),
        }
    }

    pub fn label_of(&self, part: &str, field: &str) -> String {
        let field = self
            .registry
            .part(part)
            .map_or_else(|| look::spoken(field), |known| label_of(known, field));

        format!("{}: {field}", look::spoken(part))
    }

    pub fn says(&self, part: &str, field: Option<&str>) -> Option<&'static str> {
        let part = self.registry.part(part)?;

        match field {
            None => Some(part.says),

            Some(name) => part
                .fields
                .iter()
                .find(|field| field.name == name)
                .map(|field| field.says),
        }
    }

    pub fn of_a_field(&self, part: &str, field: &str, value: &Value) -> Said {
        let kind = self.registry.part(part).and_then(|known| {
            known
                .fields
                .iter()
                .find(|known| known.name == field)
                .map(|known| known.kind)
        });
        let held = value.as_str();
        let number = number(value);
        let three = three(value);

        let text = match kind {
            Some(Kind::Number { unit, .. }) if let Some(number) = number => {
                format!("{}{}", written(number), after_a_number(unit))
            }

            Some(Kind::Place | Kind::Size) if let Some(three) = three => {
                format!("{}{}", in_a_row(three), after_a_number("m"))
            }

            Some(Kind::Turn) if let Some(three) = three => {
                format!("{}{}", in_a_row(three), after_a_number("°"))
            }

            Some(Kind::Colour) if let Some(three) = three => {
                return Said {
                    text: picker::channels(three),
                    swatch: Some(three),
                    is_unsaid: false,
                };
            }

            Some(Kind::Channels { .. }) if let Some(three) = three => picker::channels(three),

            Some(Kind::Entity | Kind::Entities) if let Some(held) = held => {
                each_of(held, |id| self.entity(id))
            }

            Some(Kind::Files) if let Some(held) = held => {
                each_of(held, |file| file_of(file).to_owned())
            }

            _ if let Some(held) = held
                && names_a_file(part, field).is_some() =>
            {
                each_of(held, |file| file_of(file).to_owned())
            }

            _ => plain(value),
        };

        Said::of(if text.is_empty() {
            NOTHING.to_owned()
        } else {
            text
        })
    }

    pub fn unsaid_field(&self, part: &str, field: &str, is_inside: bool) -> Said {
        if is_inside {
            return Said::unsaid(AS_IN_ITS_PREFAB);
        }

        let unsaid = self
            .registry
            .part(part)
            .and_then(|known| known.within(&Table::new(), field))
            .and_then(|value| value.written());

        match unsaid {
            Some(value) => Said {
                is_unsaid: true,
                ..self.of_a_field(part, field, &value)
            },

            None => Said::unsaid(NOTHING),
        }
    }

    pub fn of_a_part_not_said(stand: &Stand, is_inside: bool) -> Said {
        match stand {
            Stand::TakenAway => Said::unsaid(TAKEN_AWAY),
            Stand::Unsaid if is_inside => Said::unsaid(AS_IN_ITS_PREFAB),
            Stand::Unsaid | Stand::Said(_) => Said::unsaid(NOT_THERE),
        }
    }

    pub fn of_a_slot(&self, over: &Over, stand: &Stand, is_inside: bool) -> Said {
        let Stand::Said(value) = stand else {
            let without = match over {
                Over::Name => "No name",
                Over::Order => "Its ID",
                Over::From => "No prefab",
                _ => NOTHING,
            };

            return Said::unsaid(if is_inside && *stand == Stand::Unsaid {
                AS_IN_ITS_PREFAB
            } else {
                without
            });
        };

        let Some(held) = value.as_str() else {
            return Said::of(plain(value));
        };

        Said::of(match over {
            Over::Parent | Over::Order => self.entity(held),
            Over::From => file_of(held).to_owned(),
            _ => held.replace('\n', " "),
        })
    }
}
