use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    hash::{DefaultHasher, Hash, Hasher},
};

use bevy_ecs::{
    change_detection::{DetectChanges as _, Tick},
    entity::Entity,
    query::With,
    world::{Ref, World},
};
use glam::DVec3;
use laurus_scene::{EvenAtRest, Id, Known, Place};
use laurus_script::{Dice, Said, scripts_keep};

use crate::brought::on_their_way_out;

const METRES_STRAYED: f64 = 0.02;
const DEGREES_STRAYED: f32 = 3.0;
const SHARE_OF_A_NUMBER_STRAYED: f64 = 0.01;
const LEAST_OF_A_NUMBER_STRAYED: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
enum Keeps {
    Number(f64),
    Place(DVec3),
    Other(u64),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Print {
    things: usize,
    dice: u64,
    places: Vec<(Id, Place)>,
    keeps: Vec<(Id, BTreeMap<String, Keeps>)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stray {
    StandsElsewhere { id: Id, metres: f64 },
    IsTurned { id: Id, degrees: f32 },
    IsGone { id: Id },
    IsNumbered { things: usize, were: usize },
    KeepsAnother { id: Id, name: String },
    FellOtherwise,
}

impl fmt::Display for Stray {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StandsElsewhere { id, metres } => {
                write!(formatter, "{id} stands {metres:.2} m from where it was")
            }

            Self::IsTurned { id, degrees } => {
                write!(formatter, "{id} is turned {degrees:.0}° from how it was")
            }

            Self::IsGone { id } => write!(formatter, "{id} was there and is not"),

            Self::IsNumbered { things, were } => {
                write!(
                    formatter,
                    "there are {things} things where there were {were}"
                )
            }

            Self::KeepsAnother { id, name } => {
                write!(formatter, "the script of {id} keeps another {name}")
            }

            Self::FellOtherwise => formatter.write_str("chance fell otherwise"),
        }
    }
}

fn is_within(apart: f64, most: f64) -> bool {
    apart <= most
}

fn is_hashed(said: &Said, world: &World, into: &mut DefaultHasher) {
    std::mem::discriminant(said).hash(into);

    match said {
        Said::Flag(flag) => flag.hash(into),
        Said::Count(count) => count.hash(into),
        Said::Text(text) => text.hash(into),
        Said::Entity(entity) => world.get::<Id>(*entity).hash(into),
        Said::List(all) => all.iter().for_each(|one| is_hashed(one, world, into)),

        Said::Table(all) => {
            for (name, one) in all {
                name.hash(into);
                is_hashed(one, world, into);
            }
        }

        Said::Nothing | Said::Number(_) | Said::Vector(_) => {}
    }
}

impl Keeps {
    fn of(said: &Said, world: &World) -> Self {
        match said {
            Said::Number(number) => Self::Number(*number),
            Said::Vector(at) => Self::Place(*at),

            other => {
                let mut hasher = DefaultHasher::new();

                is_hashed(other, world, &mut hasher);

                Self::Other(hasher.finish())
            }
        }
    }

    fn strays_from(&self, was: &Self) -> bool {
        match (self, was) {
            (Self::Number(is), Self::Number(was)) => {
                let most = (was.abs() * SHARE_OF_A_NUMBER_STRAYED).max(LEAST_OF_A_NUMBER_STRAYED);

                is.to_bits() != was.to_bits() && !is_within((is - was).abs(), most)
            }

            (Self::Place(is), Self::Place(was)) => {
                let most = (was.length() * SHARE_OF_A_NUMBER_STRAYED).max(METRES_STRAYED);

                is != was && !is_within(is.distance(*was), most)
            }

            (is, was) => is != was,
        }
    }
}

fn degrees_between(is: &Place, was: &Place) -> f32 {
    let (is, was) = (is.turned(), was.turned());

    let trace = (is.transpose() * was).to_cols_array_2d();

    ((trace[0][0] + trace[1][1] + trace[2][2] - 1.0) / 2.0)
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

fn how_many(world: &mut World, going: &HashSet<Entity>) -> usize {
    let mut known = world.query_filtered::<Entity, (With<Id>, EvenAtRest)>();

    known
        .iter(world)
        .filter(|entity| !going.contains(entity))
        .count()
}

fn kept_by_scripts(
    world: &mut World,
    going: &HashSet<Entity>,
) -> Vec<(Id, BTreeMap<String, Keeps>)> {
    let kept = scripts_keep(world);

    kept.into_iter()
        .filter(|(of, kept)| !kept.is_empty() && !going.contains(of))
        .filter_map(|(of, kept)| {
            let keeps = kept
                .iter()
                .map(|(name, said)| (name.clone(), Keeps::of(said, world)))
                .collect();

            Some((world.get::<Id>(of)?.clone(), keeps))
        })
        .collect()
}

impl Print {
    pub fn of(world: &mut World, moved_since: Option<Tick>) -> Self {
        let going = on_their_way_out(world);
        let now = world.change_tick();
        let mut placed = world.query_filtered::<(Entity, &Id, Ref<'_, Place>), EvenAtRest>();

        let places = placed
            .iter(world)
            .filter(|(entity, _, place)| {
                let has_moved =
                    moved_since.is_none_or(|since| place.last_changed().is_newer_than(since, now));

                has_moved && !going.contains(entity)
            })
            .map(|(_, id, place)| (id.clone(), Place::clone(&place)))
            .collect();

        Self {
            things: how_many(world, &going),
            dice: world.resource::<Dice>().0,
            places,
            keeps: kept_by_scripts(world, &going),
        }
    }

    pub fn bytes(&self) -> usize {
        let of_a_script = |keeps: &BTreeMap<String, Keeps>| -> usize {
            keeps
                .keys()
                .map(|name| name.len() + size_of::<(String, Keeps)>())
                .sum()
        };

        size_of_val(self)
            + size_of_val(&*self.places)
            + self
                .keeps
                .iter()
                .map(|(_, keeps)| size_of::<(Id, BTreeMap<String, Keeps>)>() + of_a_script(keeps))
                .sum::<usize>()
    }

    pub fn strayed_from_in(&self, world: &mut World) -> Option<Stray> {
        self.farthest_from_its_place(world)
            .or_else(|| self.keeps_another(world))
            .or_else(|| self.is_numbered_otherwise(world))
            .or_else(|| (world.resource::<Dice>().0 != self.dice).then_some(Stray::FellOtherwise))
    }

    fn farthest_from_its_place(&self, world: &World) -> Option<Stray> {
        let known = world.resource::<Known>();
        let mut farthest: Option<(f64, Stray)> = None;

        for (id, was) in &self.places {
            let is = known
                .entity(id)
                .and_then(|entity| world.get::<Place>(entity));
            let Some(is) = is else {
                return Some(Stray::IsGone { id: id.clone() });
            };

            let metres = DVec3::from(is.at).distance(DVec3::from(was.at));
            let degrees = degrees_between(is, was);

            let by = (metres / METRES_STRAYED).max(f64::from(degrees / DEGREES_STRAYED));

            if by <= 1.0 || farthest.as_ref().is_some_and(|(most, _)| *most >= by) {
                continue;
            }

            let id = id.clone();
            let stray = if metres > METRES_STRAYED {
                Stray::StandsElsewhere { id, metres }
            } else {
                Stray::IsTurned { id, degrees }
            };

            farthest = Some((by, stray));
        }

        farthest.map(|(_, stray)| stray)
    }

    fn keeps_another(&self, world: &mut World) -> Option<Stray> {
        let keep: BTreeMap<Id, BTreeMap<String, Keeps>> = kept_by_scripts(world, &HashSet::new())
            .into_iter()
            .collect();

        self.keeps.iter().find_map(|(id, were)| {
            let is = keep.get(id);

            let name = were.iter().find_map(|(name, was)| {
                is.and_then(|is| is.get(name))
                    .is_none_or(|is| is.strays_from(was))
                    .then(|| name.clone())
            })?;

            Some(Stray::KeepsAnother {
                id: id.clone(),
                name,
            })
        })
    }

    fn is_numbered_otherwise(&self, world: &mut World) -> Option<Stray> {
        let going = on_their_way_out(world);
        let things = how_many(world, &going);

        (things != self.things).then_some(Stray::IsNumbered {
            things,
            were: self.things,
        })
    }
}
