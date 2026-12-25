use std::{collections::BTreeMap, iter};

use bevy_ecs::{entity::Entity, hierarchy::Children, world::World};
use laurus_scene::{COMES_ASKED, Clock, Id, Known, Part, Region as Reaches};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Script, Takes, Telling, Told, Verb};

use super::{Regions, Stands, is_under};
use crate::{companions::Companions, game::Seat, net::holds_what_was_told, saves};

const GOES: &str = "goes";
const BROUGHT: &str = "brought";
const LET_GO: &str = "let-go";
const REGION: (&str, Takes) = ("region", Takes::Entity);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Brought,
    LetGo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HowItStands {
    Away,
    Coming,
    Here,
    Going,
    Failed,
}

impl Wish {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Brought => BROUGHT,
            Self::LetGo => LET_GO,
        }
    }

    pub fn of_word(word: &str) -> Option<Self> {
        match word {
            BROUGHT => Some(Self::Brought),
            LET_GO => Some(Self::LetGo),
            _ => None,
        }
    }
}

impl HowItStands {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Away => "away",
            Self::Coming => "coming",
            Self::Here => "here",
            Self::Going => "going",
            Self::Failed => "failed",
        }
    }
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "bring_in_region",
        takes: &[REGION],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Brings in the region of an entity however far anyone is, ahead of those that come by nearness, and keeps it until let go or left to nearness again.",
        example: "let village = find(\"village\");\n\nif village != () { village.bring_in_region(); }",
        does: |world, call| asks(world, call, Some(Wish::Brought)),
    },
    Verb {
        name: "let_region_go",
        takes: &[REGION],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Lets the region of an entity go however near anyone is, and keeps it away until brought in or left to nearness; one that holds who is watched stays until it no longer does.",
        example: "let village = find(\"village\");\n\nif village != () { village.let_region_go(); }",
        does: |world, call| asks(world, call, Some(Wish::LetGo)),
    },
    Verb {
        name: "leave_region_to_nearness",
        takes: &[REGION],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "Takes back what a script asked of the region of an entity, so it comes and goes as it is written to; one that waits for a script goes.",
        example: "let village = find(\"village\");\n\nif village != () { village.leave_region_to_nearness(); }",
        does: |world, call| asks(world, call, None),
    },
    Verb {
        name: "region_state",
        takes: &[REGION],
        gives: Gives::Text,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How the region of an entity stands: away, coming (asked for, read or stood up, or waiting for room), here, going, or failed where its file cannot be read.",
        example: "let village = find(\"village\");\n\nif village != () && village.region_state() == \"here\" { }",
        does: state,
    },
];

fn region_named(world: &World, call: &Call<'_>) -> Result<(Entity, Id), Refusal> {
    let entity = call.entity(0)?;
    let there = world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    there
        .get::<Id>()
        .filter(|id| there.contains::<Reaches>() && world.resource::<Regions>().follows(id))
        .map(|id| (entity, id.clone()))
        .ok_or(Refusal::Without {
            part: Reaches::NAME,
        })
}

fn asks(world: &mut World, call: &Call<'_>, wish: Option<Wish>) -> Result<Said, Refusal> {
    let (_, id) = region_named(world, call)?;

    if !holds_what_was_told(world) {
        world.resource_mut::<Regions>().is_asked(id, wish);
    }

    Ok(Said::Nothing)
}

fn state(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let (root, id) = region_named(world, call)?;

    let stands = if holds_what_was_told(world) {
        match world.get::<Children>(root) {
            Some(children) if !children.is_empty() => HowItStands::Here,
            _ => HowItStands::Away,
        }
    } else {
        world.resource::<Regions>().how_it_stands(&id, world)
    };

    Ok(Said::Text(stands.word().to_owned()))
}

impl Regions {
    pub fn asked_before(mut self, wishes: BTreeMap<Id, Wish>) -> Self {
        self.wishes = wishes;
        self
    }

    pub fn watching_again(mut self, eyes: Option<Id>) -> Self {
        self.comes_back_watching = eyes;
        self
    }

    pub const fn wishes(&self) -> &BTreeMap<Id, Wish> {
        &self.wishes
    }

    pub fn follows(&self, id: &Id) -> bool {
        self.all.contains_key(id)
            || id.around().any(|outer| {
                matches!(
                    self.all.get(&outer).map(|region| &region.stands),
                    Some(Stands::Entering(entering)) if entering.regions.contains_key(id)
                )
            })
    }

    pub fn is_asked(&mut self, id: Id, wish: Option<Wish>) {
        let before = match wish {
            Some(wish) => self.wishes.insert(id.clone(), wish),
            None => self.wishes.remove(&id),
        };

        if wish == Some(Wish::Brought) && before != wish {
            if let Some(region) = self.all.get_mut(&id) {
                region.cannot_come = false;
            }

            self.told_of_no_room.remove(&id);
        }

        if self.all.contains_key(&id) {
            self.awake.insert(id);
        }
    }

    pub(super) fn is_shut_by_script(&self, id: &Id, comes: &str) -> bool {
        match self.wishes.get(id) {
            Some(wish) => *wish == Wish::LetGo,
            None => comes == COMES_ASKED,
        }
    }

    pub(super) fn is_brought_by_script(&self, id: &Id) -> bool {
        self.wishes.get(id) == Some(&Wish::Brought)
    }

    pub(super) fn holds_who_plays(&self, id: &Id, world: &World) -> bool {
        let watches = world.resource::<Seat>().watches;
        let companions = world.resource::<Companions>().people();

        let mut who_plays = watches
            .into_iter()
            .chain(companions.map(|(_, person)| person));
        let root = world.resource::<Known>().entity(id);

        root.is_some_and(|root| who_plays.any(|one| is_under(world, one, root)))
            || self.comes_back_watching.as_ref().is_some_and(|eyes| {
                eyes.is_in(id)
                    || self
                        .left
                        .get(id)
                        .is_some_and(|left| saves::speaks_of(left, eyes))
            })
    }

    pub(super) fn is_called_off(&self, id: &Id, world: &World) -> bool {
        let comes = world
            .resource::<Known>()
            .entity(id)
            .and_then(|root| world.get::<Reaches>(root))
            .map(|region| region.comes.as_str());

        comes.is_some_and(|comes| self.is_shut_by_script(id, comes))
            && !self.holds_who_plays(id, world)
    }

    pub fn how_it_stands(&self, id: &Id, world: &World) -> HowItStands {
        let is_brought = self.is_brought_by_script(id);
        let waits = if is_brought {
            HowItStands::Coming
        } else {
            HowItStands::Away
        };

        let Some(region) = self.all.get(id) else {
            return waits;
        };
        let is_read = self
            .coming
            .as_ref()
            .is_some_and(|coming| coming.region == *id);

        match region.stands {
            Stands::Here if region.goes_since.is_some() => HowItStands::Going,
            Stands::Here => HowItStands::Here,
            Stands::Entering(_) => HowItStands::Coming,
            Stands::Leaving(_) => HowItStands::Going,
            Stands::Away if self.is_called_off(id, world) => HowItStands::Away,
            Stands::Away if region.cannot_come => HowItStands::Failed,
            Stands::Away if is_read => HowItStands::Coming,
            Stands::Away => waits,
        }
    }

    pub(super) fn has_heard_that_it_goes(&mut self, id: &Id, world: &mut World) -> bool {
        let frames = world.resource::<Clock>().frames;

        let Some(region) = self.all.get_mut(id) else {
            return false;
        };

        if let Some(since) = region.goes_since {
            return frames > since;
        }

        region.goes_since = Some(frames);

        let root = world.resource::<Known>().entity(id);
        let to_hear: Vec<Entity> = iter::chain(root, self.contents(id, world))
            .filter(|entity| world.get::<Script>(*entity).is_some())
            .collect();

        world
            .resource_mut::<Told>()
            .0
            .extend(to_hear.into_iter().map(|to| Telling {
                to,
                what: GOES.to_owned(),
                with_it: Said::Nothing,
            }));

        false
    }
}

#[cfg(test)]
mod tests;
