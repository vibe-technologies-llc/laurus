use std::fmt;

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_scene::Wrong;

use crate::said::Said;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Flag,
    Number,
    Text,
    Vector,
    Entity,
    EntityOrNothing,
    Anything,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{what} has to be {takes}")]
    OfAnotherKind { what: &'static str, takes: Takes },
    #[error("there is no part or property {name}")]
    NoSuchPart { name: String },
    #[error("a {part} cannot be put there: {source}")]
    Part { part: &'static str, source: Wrong },
    #[error(
        "a part is given as a table of its fields, as another's part, or as () to take it away"
    )]
    NotAPart,
    #[error("it has no {part}")]
    Without { part: &'static str },
    #[error("it is gone")]
    Gone,
    #[error("{name} is not to be set")]
    Settled { name: &'static str },
    #[error("nothing is played yet: this is for inside a function")]
    NothingIsPlayed,
    #[error("{text} is not an id: small letters, digits and dashes are")]
    NotAnId { text: String },
    #[error("there already is an entity {id}")]
    AlreadyThere { id: String },
    #[error("a parent cannot be below what it holds")]
    ParentOfItself,
    #[error("the scene itself cannot be removed, named or parented")]
    TheSceneItself,
    #[error("more than {most} {what}")]
    TooMany { what: &'static str, most: usize },
    #[error("{file} cannot be brought in; the log says why")]
    NotBrought { file: String },
    #[error("{name} is no group of sounds, or the volume is no number")]
    NoSuchGroup { name: String },
    #[error("an entity is of its own scene alone and is not kept from one to another")]
    OfItsSceneAlone,
    #[error("a player is a whole number from 1 to {most}")]
    NoSuchPlayer { most: u8 },
    #[error("{name} is no key or button")]
    NoSuchKey { name: String },
    #[error("this game is played by nobody else: it neither hosts nor has joined")]
    NotConnected,
    #[error("{name} is no curve to ease by: linear, in, out and in-out are")]
    NoSuchCurve { name: String },
}

#[derive(Clone, Copy)]
pub struct Verb {
    pub name: &'static str,
    pub takes: &'static [(&'static str, Takes)],
    pub does: fn(&mut World, &Call<'_>) -> Result<Said, Refusal>,
}

pub struct Call<'a> {
    pub me: Entity,
    pub(crate) takes: &'static [(&'static str, Takes)],
    pub(crate) said: &'a [Said],
}

impl fmt::Display for Takes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Flag => "true or false",
            Self::Number => "a number",
            Self::Text => "text",
            Self::Vector => "a vector",
            Self::Entity => "an entity",
            Self::EntityOrNothing => "an entity or ()",
            Self::Anything => "anything",
        })
    }
}

impl fmt::Display for Verb {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}(", self.name)?;

        for (index, (name, takes)) in self.takes.iter().enumerate() {
            if index > 0 {
                formatter.write_str(", ")?;
            }

            write!(formatter, "{name}: {takes}")?;
        }

        formatter.write_str(")")
    }
}

impl Takes {
    fn is_given(self, said: &Said) -> bool {
        match self {
            Self::Anything => true,
            Self::Flag => matches!(said, Said::Flag(_)),
            Self::Text => matches!(said, Said::Text(_)),
            Self::Vector => matches!(said, Said::Vector(vector) if vector.is_finite()),
            Self::Entity => matches!(said, Said::Entity(_)),
            Self::EntityOrNothing => matches!(said, Said::Entity(_) | Said::Nothing),

            Self::Number => match said {
                Said::Count(_) => true,
                Said::Number(number) => number.is_finite(),
                _ => false,
            },
        }
    }
}

impl Verb {
    pub(crate) fn done(
        &self,
        world: &mut World,
        me: Entity,
        said: &[Said],
    ) -> Result<Said, Refusal> {
        for ((what, takes), said) in self.takes.iter().zip(said) {
            if !takes.is_given(said) {
                return Err(Refusal::OfAnotherKind {
                    what,
                    takes: *takes,
                });
            }
        }

        (self.does)(
            world,
            &Call {
                me,
                takes: self.takes,
                said,
            },
        )
    }
}

impl Call<'_> {
    pub fn refusal(&self, index: usize, takes: Takes) -> Refusal {
        Refusal::OfAnotherKind {
            what: self.takes.get(index).map_or("", |(what, _)| what),
            takes,
        }
    }

    pub const fn count(&self) -> usize {
        self.said.len()
    }

    pub fn said(&self, index: usize) -> &Said {
        self.said.get(index).unwrap_or(&Said::Nothing)
    }

    pub fn flag(&self, index: usize) -> Result<bool, Refusal> {
        match self.said(index) {
            Said::Flag(flag) => Ok(*flag),
            _ => Err(self.refusal(index, Takes::Flag)),
        }
    }

    pub fn number(&self, index: usize) -> Result<f64, Refusal> {
        match self.said(index) {
            Said::Number(number) => Ok(*number),
            Said::Count(count) => Ok(*count as f64),
            _ => Err(self.refusal(index, Takes::Number)),
        }
    }

    pub fn text(&self, index: usize) -> Result<&str, Refusal> {
        match self.said(index) {
            Said::Text(text) => Ok(text),
            _ => Err(self.refusal(index, Takes::Text)),
        }
    }

    pub fn vector(&self, index: usize) -> Result<DVec3, Refusal> {
        match self.said(index) {
            Said::Vector(vector) => Ok(*vector),
            _ => Err(self.refusal(index, Takes::Vector)),
        }
    }

    pub fn entity(&self, index: usize) -> Result<Entity, Refusal> {
        match self.said(index) {
            Said::Entity(entity) => Ok(*entity),
            _ => Err(self.refusal(index, Takes::Entity)),
        }
    }
}
