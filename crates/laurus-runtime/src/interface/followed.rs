use std::{collections::BTreeMap, fmt};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, resource::Resource, world::World};
use laurus_interface::{Follows, Interface};
use laurus_scene::{DEEPEST, Id};
use laurus_script::{Said, script_keeps_the};

const SHOWN_AS_NOTHING: f32 = 0.0;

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
pub struct Following(BTreeMap<Entity, Unfollowed>);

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

pub(crate) fn followed(world: &mut World) -> (BTreeMap<Entity, f32>, Vec<Unfollowed>) {
    let mut follows = world.query::<(Entity, &Follows, Option<&Id>)>();

    let all: Vec<(Entity, Follows, Option<Id>)> = follows
        .iter(world)
        .filter(|(_, follows, _)| !follows.variable.is_empty())
        .map(|(of, follows, id)| (of, follows.clone(), id.cloned()))
        .collect();

    let mut shares = BTreeMap::new();
    let mut lacking = BTreeMap::new();

    for (of, follows, id) in all {
        match value_followed(world, of, &follows.variable) {
            Ok(value) => {
                shares.insert(of, follows.share_of(value));
            }

            Err(lacks) => {
                shares.insert(of, SHOWN_AS_NOTHING);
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

    let told = &mut world.get_resource_or_init::<Following>().0;
    let newly = lacking
        .values()
        .filter(|unfollowed| told.get(&unfollowed.of) != Some(unfollowed))
        .cloned()
        .collect();

    *told = lacking;

    (shares, newly)
}

pub fn the_interface_follows(world: &mut World) {
    let (shares, newly) = followed(world);

    for unfollowed in &newly {
        tracing::warn!(%unfollowed, "what a part follows is shown as nothing");
    }

    world.resource_mut::<Interface>().follows(shares);
}

#[cfg(test)]
mod tests;
