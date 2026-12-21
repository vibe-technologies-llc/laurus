use std::fmt;

use bevy_ecs::{
    entity::Entity,
    world::{EntityRef, World},
};
use laurus_scene::{Id, Known, Look, Spelling, Spelt};

use crate::parts::{Style, Wears};

pub const MOST_STYLES_RESTED_ON: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LacksAStyle {
    NothingThere,
    NoStyle,
    RestsOnItself,
    RestsOnTooMany,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unworn {
    pub of: Entity,
    pub id: Option<Id>,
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
        let who = self
            .id
            .as_ref()
            .map_or_else(|| format!("{:?}", self.of), |id| id.as_str().to_owned());

        write!(formatter, "{who} wears `{}`, {}", self.style, self.lacks)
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
            of,
            id: id.cloned(),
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
