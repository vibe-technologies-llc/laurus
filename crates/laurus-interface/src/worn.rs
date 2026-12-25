use std::{collections::BTreeSet, fmt, mem};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::ChildOf,
    query::With,
    world::{EntityRef, World},
};
use laurus_scene::{DEEPEST, EvenAtRest, Id, Known, Look, MadeFrom, Part, Spelling, Spelt};

use crate::parts::{
    Alternative, Bar, Panel, Picture, Scrolls, Slider, Style, TakesIn, Tick, Wears, Words,
};

pub const MOST_STYLES_RESTED_ON: usize = 16;
pub const PARTS_WITH_A_COLOUR: [&str; 9] = [
    Panel::NAME,
    Words::NAME,
    Picture::NAME,
    Bar::NAME,
    Tick::NAME,
    Slider::NAME,
    Scrolls::NAME,
    Alternative::NAME,
    TakesIn::NAME,
];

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
    pub otherwise: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sees {
    #[default]
    AsItIsMade,
    Otherwise,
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

#[derive(Debug, Default, PartialEq)]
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

        let mut wearing = world.query_filtered::<Entity, (With<Wears>, EvenAtRest)>();

        let standing: BTreeSet<Wearer> = wearing
            .iter(world)
            .map(|entity| Wearer::of(world, entity))
            .collect();

        self.said
            .retain(|one| unworn.contains(one) || !standing.contains(&one.wearer));
        self.said.extend(unworn.iter().cloned());
    }

    #[cfg(test)]
    pub fn has_any(&self) -> bool {
        !self.said.is_empty()
    }

    pub fn take_what_is_new(&mut self) -> Vec<Unworn> {
        mem::take(&mut self.newly)
    }
}

impl<T: PartialEq> Styles<T> {
    fn otherwise(&mut self, of: &FoundStyle<T>, found: impl Fn(&Id) -> Option<FoundStyle<T>>) {
        let Some(named) = of.otherwise.as_ref().filter(|named| !named.is_empty()) else {
            return;
        };

        match Id::new(named).and_then(|id| found(&id)) {
            None => self.lacks = Some((named.clone(), LacksAStyle::NothingThere)),

            Some(style) if style.rests_on.is_none() => {
                self.lacks = Some((named.clone(), LacksAStyle::NoStyle));
            }

            Some(style) if self.nearest_first.contains(&style.of) => {}
            Some(style) => self.nearest_first.push(style.of),
        }
    }

    pub fn worn(
        style: &str,
        asking: Option<&Id>,
        sees: Sees,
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

            if sees == Sees::Otherwise {
                worn.otherwise(&next, |id| found(next.id.as_ref(), id));
            }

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

    let style = world.get::<Style>(of);

    Some(FoundStyle {
        of,
        id: world.get::<Id>(of).cloned(),
        rests_on: style.map(|style| style.rests_on.clone()),
        otherwise: style.map(|style| style.otherwise.clone()),
    })
}

impl<'w> Worn<'w> {
    pub fn by(world: &'w World, of: Entity, sees: Sees) -> (Self, Option<Unworn>) {
        let id = world.get::<Id>(of);

        let wears = world.get::<Wears>(of);

        let style = match (wears, world.get::<Style>(of)) {
            (Some(wears), _) => wears.style.as_str(),
            (None, Some(_)) => id.map(Id::as_str).unwrap_or_default(),
            (None, None) => return (Self::default(), None),
        };

        let styles = Styles::worn(style, id, sees, |asking, id| style_in(world, asking, id));

        let unworn = styles.lacks.map(|(style, lacks)| Unworn {
            wearer: Wearer::of(world, of),
            style,
            lacks,
        });

        let worn = Self {
            spelt: world.get::<Spelt>(of).filter(|_| wears.is_some()),
            styles: styles
                .nearest_first
                .into_iter()
                .filter_map(|style| world.get_entity(style).ok())
                .collect(),
        };

        (worn, unworn)
    }

    pub fn styles(&self) -> impl Iterator<Item = Entity> {
        self.styles.iter().map(EntityRef::id)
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

pub fn colour_as_seen(world: &World, of: Entity, part: &str, sees: Sees) -> Option<[f32; 3]> {
    let (worn, _) = Worn::by(world, of, sees);

    fn of_its<T: Component + Default + Look>(
        (world, of, worn): (&World, Entity, &Worn<'_>),
        colour: fn(&T) -> [f32; 3],
    ) -> Option<[f32; 3]> {
        let own = world.get::<T>(of)?;

        Some(colour(&if world.get::<Style>(of).is_some() {
            worn.over(&T::default())
        } else {
            worn.over(own)
        }))
    }

    let its = (world, of, &worn);

    match part {
        Panel::NAME => of_its::<Panel>(its, |panel| panel.colour),
        Words::NAME => of_its::<Words>(its, |words| words.colour),
        Picture::NAME => of_its::<Picture>(its, |picture| picture.colour),
        Bar::NAME => of_its::<Bar>(its, |bar| bar.colour),
        Tick::NAME => of_its::<Tick>(its, |tick| tick.colour),
        Slider::NAME => of_its::<Slider>(its, |slider| slider.colour),
        Scrolls::NAME => of_its::<Scrolls>(its, |scrolls| scrolls.colour),
        Alternative::NAME => of_its::<Alternative>(its, |option| option.colour),
        TakesIn::NAME => of_its::<TakesIn>(its, |takes| takes.colour),
        _ => None,
    }
}

pub fn colour_meant(world: &World, style: Entity, sees: Sees) -> Option<[f32; 3]> {
    world.get::<Style>(style)?;

    let (worn, _) = Worn::by(world, style, sees);

    fn said_by<T: Component + Default + Look>(
        (world, worn): (&World, &Worn<'_>),
        colour: fn(&T) -> [f32; 3],
    ) -> Option<[f32; 3]> {
        let unsaid = colour(&T::default());

        worn.styles().find_map(|style| {
            let said = colour(world.get::<T>(style)?);
            let is_spelt = world
                .get::<Spelt>(style)
                .is_some_and(|spelt| spelt.of::<T>().has("colour"));

            (said != unsaid || is_spelt).then_some(said)
        })
    }

    let its = (world, &worn);

    said_by::<Words>(its, |words| words.colour)
        .or_else(|| said_by::<Picture>(its, |picture| picture.colour))
        .or_else(|| said_by::<Bar>(its, |bar| bar.colour))
        .or_else(|| said_by::<Tick>(its, |tick| tick.colour))
        .or_else(|| said_by::<Slider>(its, |slider| slider.colour))
        .or_else(|| said_by::<Scrolls>(its, |scrolls| scrolls.colour))
        .or_else(|| said_by::<Alternative>(its, |option| option.colour))
        .or_else(|| said_by::<TakesIn>(its, |takes| takes.colour))
        .or_else(|| said_by::<Panel>(its, |panel| panel.colour))
}

#[cfg(test)]
mod tests;
