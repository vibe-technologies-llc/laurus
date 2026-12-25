use std::collections::BTreeMap;

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_scene::Value;
use toml::Table;

use crate::verb::Refusal;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Said {
    #[default]
    Nothing,
    Flag(bool),
    Count(i64),
    Number(f64),
    Text(String),
    Vector(DVec3),
    Entity(Entity),
    List(Vec<Self>),
    Table(BTreeMap<String, Self>),
}

impl From<Value> for Said {
    fn from(value: Value) -> Self {
        match value {
            Value::Nothing => Self::Nothing,
            Value::Flag(flag) => Self::Flag(flag),
            Value::Number(number) => Self::Number(number),
            Value::Three(three) => Self::Vector(DVec3::from(three)),
            Value::Text(text) => Self::Text(text),
            Value::Texts(texts) => Self::List(texts.into_iter().map(Self::Text).collect()),
        }
    }
}

impl Said {
    pub fn value(&self) -> Option<Value> {
        match self {
            Self::Nothing => Some(Value::Nothing),
            Self::Flag(flag) => Some(Value::Flag(*flag)),
            Self::Count(count) => Some(Value::Number(*count as f64)),
            Self::Number(number) => Some(Value::Number(*number)),
            Self::Text(text) => Some(Value::Text(text.clone())),
            Self::Vector(vector) => Some(Value::Three(vector.to_array())),

            Self::List(list) => list
                .iter()
                .map(|said| match said {
                    Self::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .collect::<Option<_>>()
                .map(Value::Texts),

            Self::Entity(_) | Self::Table(_) => None,
        }
    }

    pub fn as_a_part(&self) -> Result<Table, Refusal> {
        let Self::Table(fields) = self else {
            return Err(Refusal::NotAPart);
        };

        fields
            .iter()
            .filter(|(_, held)| **held != Self::Nothing)
            .map(|(name, held)| {
                let written = held.value().as_ref().and_then(Value::written);

                Ok((name.clone(), written.ok_or(Refusal::NotAPart)?))
            })
            .collect()
    }

    pub fn weight_without_entities(&self) -> Option<usize> {
        let held = match self {
            Self::Entity(_) => return None,
            Self::Text(text) => text.len(),

            Self::List(list) => list
                .iter()
                .map(Self::weight_without_entities)
                .sum::<Option<usize>>()?,

            Self::Table(table) => table
                .iter()
                .map(|(key, said)| Some(key.len() + said.weight_without_entities()?))
                .sum::<Option<usize>>()?,

            _ => 0,
        };

        Some(size_of::<Self>() + held)
    }

    #[must_use]
    pub fn in_the_kind_of(self, other: &Self) -> Self {
        match (other, self) {
            (Self::Number(_), Self::Count(count)) => Self::Number(count as f64),

            (Self::Count(_), Self::Number(number)) if number.fract() == 0.0 => {
                Self::Count(number as i64)
            }

            (_, said) => said,
        }
    }

    pub fn is_of_the_kind_of(&self, other: &Self) -> bool {
        let number = |said: &Self| matches!(said, Self::Count(_) | Self::Number(_));

        number(self) && number(other)
            || std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}
