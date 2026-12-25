use std::{collections::BTreeMap, fmt, mem};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, resource::Resource, world::World};
use laurus_interface::{Ease, Followed, Follows, Interface, Over};
use laurus_scene::{Clock, DEEPEST, EvenAtRest, Id};
use laurus_script::{Said, script_keeps_the};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lacks {
    NoScriptKeepsIt,
    NoNumber,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfollowed {
    pub of: Entity,
    pub id: Option<Id>,
    pub variable: String,
    pub lacks: Lacks,
}

#[derive(Debug, Default, Resource)]
pub struct Following {
    lacking: BTreeMap<Entity, Unfollowed>,
    counting: BTreeMap<Entity, Ease<f64>>,
}

impl fmt::Display for Unfollowed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let who = self
            .id
            .as_ref()
            .map_or_else(|| format!("{:?}", self.of), |id| id.as_str().to_owned());
        let why = match self.lacks {
            Lacks::NoScriptKeepsIt => "which no script of it or above it keeps",
            Lacks::NoNumber => "which is no number",
        };

        write!(formatter, "{who} follows `{}`, {why}", self.variable)
    }
}

fn value_followed(world: &World, of: Entity, variable: &str) -> Result<f64, Lacks> {
    let mut at = Some(of);

    for _ in 0..=DEEPEST {
        let Some(here) = at else {
            break;
        };

        if let Some(said) = script_keeps_the(world, here, variable) {
            return match said {
                Said::Count(count) => Ok(count as f64),
                Said::Number(number) if number.is_finite() => Ok(number),
                _ => Err(Lacks::NoNumber),
            };
        }

        at = world.get::<ChildOf>(here).map(ChildOf::parent);
    }

    Err(Lacks::NoScriptKeepsIt)
}

fn counted(was: Option<Ease<f64>>, follows: &Follows, value: f64, now: f64) -> Option<Ease<f64>> {
    let over = Over {
        now,
        seconds: f64::from(follows.counts_over),
        curve: follows.curve(),
    };

    match was {
        _ if over.seconds <= 0.0 => None,
        Some(counting) if counting.to == value => Some(counting),
        Some(counting) => Some(counting.toward(value, over)),
        None => Some(Ease::standing(value, now)),
    }
}

pub(crate) fn followed(world: &mut World) -> (BTreeMap<Entity, Followed>, Vec<Unfollowed>) {
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let mut follows = world.query_filtered::<(Entity, &Follows, Option<&Id>), EvenAtRest>();

    let all: Vec<(Entity, Follows, Option<Id>)> = follows
        .iter(world)
        .filter(|(_, follows, _)| !follows.variable.is_empty())
        .map(|(of, follows, id)| (of, follows.clone(), id.cloned()))
        .collect();

    let mut shown = BTreeMap::new();
    let mut lacking = BTreeMap::new();
    let mut was_counting = mem::take(&mut world.get_resource_or_init::<Following>().counting);
    let mut counting = BTreeMap::new();

    for (of, follows, id) in all {
        match value_followed(world, of, &follows.variable) {
            Ok(value) => {
                let count = counted(was_counting.remove(&of), &follows, value, now);

                shown.insert(
                    of,
                    follows.shows(count.map_or(value, |count| count.at(now))),
                );
                counting.extend(count.map(|count| (of, count)));
            }

            Err(lacks) => {
                shown.insert(of, follows.shows_nothing());
                lacking.insert(
                    of,
                    Unfollowed {
                        of,
                        id,
                        variable: follows.variable,
                        lacks,
                    },
                );
            }
        }
    }

    let mut following = world.resource_mut::<Following>();

    let newly = lacking
        .values()
        .filter(|unfollowed| following.lacking.get(&unfollowed.of) != Some(unfollowed))
        .cloned()
        .collect();

    following.lacking = lacking;
    following.counting = counting;

    (shown, newly)
}

pub fn the_interface_follows(world: &mut World) {
    let (shown, newly) = followed(world);

    for unfollowed in &newly {
        tracing::warn!(%unfollowed, "what a part follows is shown as nothing");
    }

    world.resource_mut::<Interface>().follows(shown);
}

#[cfg(test)]
mod tests;
