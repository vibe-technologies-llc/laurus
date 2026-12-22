use std::{collections::BTreeSet, fmt, mem};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    world::{EntityRef, World},
};
use laurus_scene::{DEEPEST, Id, Known, Look, MadeFrom, Spelling, Spelt};

use crate::parts::{Style, Wears};

pub const MOST_STYLES_RESTED_ON: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wearer {
    Nameless,
    Itself(Id),
    OneOfEveryCopy { of: String, within: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LacksAStyle {
    NothingThere,
    NoStyle,
    RestsOnItself,
    RestsOnTooMany,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unworn {
    pub wearer: Wearer,
    pub style: String,
    pub lacks: LacksAStyle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundStyle<T> {
    pub of: T,
    pub id: Option<Id>,
    pub rests_on: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Styles<T> {
    pub nearest_first: Vec<T>,
    pub lacks: Option<(String, LacksAStyle)>,
}

impl fmt::Display for LacksAStyle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingThere => formatter.write_str("which is not there"),
            Self::NoStyle => formatter.write_str("which is no style"),
            Self::RestsOnItself => formatter.write_str("which rests on itself"),

            Self::RestsOnTooMany => {
                write!(
                    formatter,
                    "which rests on more than {MOST_STYLES_RESTED_ON} others"
                )
            }
        }
    }
}

impl fmt::Display for Unworn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            wearer,
            style,
            lacks,
        } = self;

        write!(formatter, "{wearer} wears `{style}`, {lacks}")
    }
}

impl fmt::Display for Wearer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nameless => formatter.write_str("what has no id"),
            Self::Itself(id) => formatter.write_str(id.as_str()),

            Self::OneOfEveryCopy { of, within } if within.is_empty() => {
                write!(formatter, "every copy of `{of}`")
            }

            Self::OneOfEveryCopy { of, within } => {
                write!(formatter, "{within} in every copy of `{of}`")
            }
        }
    }
}

impl Wearer {
    pub fn of(world: &World, entity: Entity) -> Self {
        let Some(id) = world.get::<Id>(entity) else {
            return Self::Nameless;
        };

        let mut above = Some(entity);

        for _ in 0..=DEEPEST {
            let Some(top) = above else {
                break;
            };

            if let Some(MadeFrom(file)) = world.get::<MadeFrom>(top)
                && let Some(within) = world
                    .get::<Id>(top)
                    .and_then(|top| id.as_str().strip_prefix(top.as_str()))
                    .filter(|within| within.is_empty() || within.starts_with('/'))
            {
                return Self::OneOfEveryCopy {
                    of: file.clone(),
                    within: within.trim_start_matches('/').to_owned(),
                };
            }

            above = world.get::<ChildOf>(top).map(ChildOf::parent);
        }

        Self::Itself(id.clone())
    }
}

#[derive(Debug, Default)]
pub struct SaidUnworn {
    said: BTreeSet<Unworn>,
    newly: Vec<Unworn>,
}

impl SaidUnworn {
    pub fn knows(&mut self, world: &mut World, unworn: &BTreeSet<Unworn>) {
        if self.said == *unworn {
            return;
        }

        self.newly.extend(unworn.difference(&self.said).cloned());

        let mut wearing = world.query_filtered::<Entity, With<Wears>>();

        let standing: BTreeSet<Wearer> = wearing
            .iter(world)
            .map(|entity| Wearer::of(world, entity))
            .collect();

        self.said
            .retain(|one| unworn.contains(one) || !standing.contains(&one.wearer));
        self.said.extend(unworn.iter().cloned());
    }

    pub fn take_what_is_new(&mut self) -> Vec<Unworn> {
        mem::take(&mut self.newly)
    }
}

impl<T: PartialEq> Styles<T> {
    pub fn worn(
        style: &str,
        asking: Option<&Id>,
        found: impl Fn(Option<&Id>, &Id) -> Option<FoundStyle<T>>,
    ) -> Self {
        let mut worn = Self {
            nearest_first: Vec::new(),
            lacks: None,
        };
        let mut named = style.to_owned();
        let mut asking = asking.cloned();

        while !named.is_empty() {
            let next = Id::new(&named).and_then(|id| found(asking.as_ref(), &id));

            let lacks = match &next {
                None => Some(LacksAStyle::NothingThere),
                Some(next) if next.rests_on.is_none() => Some(LacksAStyle::NoStyle),

                Some(next) if worn.nearest_first.contains(&next.of) => {
                    Some(LacksAStyle::RestsOnItself)
                }

                Some(_) if worn.nearest_first.len() > MOST_STYLES_RESTED_ON => {
                    Some(LacksAStyle::RestsOnTooMany)
                }

                Some(_) => None,
            };

            if let Some(lacks) = lacks {
                worn.lacks = Some((named, lacks));

                break;
            }

            let Some(next) = next else {
                break;
            };

            worn.nearest_first.push(next.of);
            asking = next.id;
            named = next.rests_on.unwrap_or_default();
        }

        worn
    }
}

#[derive(Default)]
pub struct Worn<'w> {
    spelt: Option<&'w Spelt>,
    styles: Vec<EntityRef<'w>>,
}

fn style_in(world: &World, asking: Option<&Id>, id: &Id) -> Option<FoundStyle<Entity>> {
    let of = world.get_resource::<Known>()?.found_from(asking, id)?;

    Some(FoundStyle {
        of,
        id: world.get::<Id>(of).cloned(),
        rests_on: world.get::<Style>(of).map(|style| style.rests_on.clone()),
    })
}

impl<'w> Worn<'w> {
    pub fn by(world: &'w World, of: Entity) -> (Self, Option<Unworn>) {
        let Some(wears) = world.get::<Wears>(of) else {
            return (Self::default(), None);
        };

        let id = world.get::<Id>(of);
        let styles = Styles::worn(&wears.style, id, |asking, id| style_in(world, asking, id));

        let unworn = styles.lacks.map(|(style, lacks)| Unworn {
            wearer: Wearer::of(world, of),
            style,
            lacks,
        });

        let worn = Self {
            spelt: world.get::<Spelt>(of),
            styles: styles
                .nearest_first
                .into_iter()
                .filter_map(|style| world.get_entity(style).ok())
                .collect(),
        };

        (worn, unworn)
    }

    pub fn over<T: Look>(&self, own: &T) -> T {
        if self.styles.is_empty() {
            return own.clone();
        }

        let spelling = |spelt: Option<&'w Spelt>| -> Spelling<'w> {
            spelt.map(Spelt::of::<T>).unwrap_or_default()
        };
        let styles: Vec<(&T, Spelling<'_>)> = self
            .styles
            .iter()
            .filter_map(|style| Some((style.get::<T>()?, spelling(style.get::<Spelt>()))))
            .collect();

        own.worn_over(spelling(self.spelt), &styles)
    }

    pub fn over_any<T: Look>(&self, own: Option<&T>) -> Option<T> {
        own.map(|own| self.over(own))
    }
}

#[cfg(test)]
mod tests;
