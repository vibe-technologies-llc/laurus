use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_interface::Interface;
use laurus_scene::{Id, Known, Tide};

use super::Panned;
use crate::sighting::eyes_of;

pub const MOST_CUTS_TOLD_AT_ONCE: usize = 16;

const SECONDS_BETWEEN_TWO_THAT_ARE_ONE: f64 = 0.75;
const SECONDS_A_CUT_IS_WORTH_TELLING: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    begun: f64,
    of: Entity,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct CutsAsked {
    to_tell: Vec<Asked>,
    only_made_here: Vec<Asked>,
    only_told: Vec<Asked>,
}

fn is_kept_among(cuts: &mut Vec<Asked>, cut: Asked) {
    cuts.retain(|kept| (cut.begun - kept.begun).abs() <= SECONDS_BETWEEN_TWO_THAT_ARE_ONE);

    if cuts.len() == MOST_CUTS_TOLD_AT_ONCE {
        cuts.remove(0);
    }

    cuts.push(cut);
}

fn is_one_with_one_of(cuts: &mut Vec<Asked>, cut: Asked) -> bool {
    let which = cuts.iter().position(|other| {
        other.of == cut.of && (cut.begun - other.begun).abs() <= SECONDS_BETWEEN_TWO_THAT_ARE_ONE
    });

    which.map(|which| cuts.remove(which)).is_some()
}

impl CutsAsked {
    fn is_asked_here(&mut self, cut: Asked) -> bool {
        self.to_tell.retain(|kept| kept.of != cut.of);
        is_kept_among(&mut self.to_tell, cut);

        let is_new = !is_one_with_one_of(&mut self.only_told, cut);

        if is_new {
            is_kept_among(&mut self.only_made_here, cut);
        }

        is_new
    }

    fn is_told_by_the_host(&mut self, cut: Asked) -> bool {
        let is_new = !is_one_with_one_of(&mut self.only_made_here, cut);

        if is_new {
            is_kept_among(&mut self.only_told, cut);
        }

        is_new
    }

    pub fn take_what_is_to_be_told(&mut self, tide: &Tide) -> Vec<(f64, Entity)> {
        let now = now_of(tide);

        self.to_tell
            .drain(..)
            .filter(|cut| now - cut.begun <= SECONDS_A_CUT_IS_WORTH_TELLING)
            .map(|cut| (now - cut.begun, cut.of))
            .collect()
    }
}

fn now_of(tide: &Tide) -> f64 {
    tide.stepped - tide.ahead
}

fn cuts(world: &mut World, eyes: Entity) {
    if let Some(mut panned) = world.get_mut::<Panned>(eyes) {
        panned.is_to_cut = true;
    }
}

fn a_panel_looks_through(world: &World, eyes: Entity) -> bool {
    let Some(interface) = world.get_resource::<Interface>() else {
        return false;
    };

    interface.eyes().iter().any(|laid| {
        let found = Id::new(&laid.eye.of).and_then(|of| {
            world
                .resource::<Known>()
                .found_from(world.get::<Id>(laid.shown_by), &of)
        });

        found == Some(eyes)
    })
}

fn is_looked_through(world: &World, eyes: Entity) -> bool {
    eyes_of(world) == Some(eyes) || a_panel_looks_through(world, eyes)
}

pub(super) fn cuts_as_asked_here(world: &mut World, eyes: Entity) {
    let begun = now_of(world.resource::<Tide>());

    let mut asked = world.get_resource_or_init::<CutsAsked>();

    if asked.is_asked_here(Asked { begun, of: eyes }) {
        cuts(world, eyes);
    }
}

pub fn cuts_as_told_by_the_host(world: &mut World, eyes: Entity) {
    if !is_looked_through(world, eyes) {
        return;
    }

    let begun = now_of(world.resource::<Tide>());

    let mut asked = world.get_resource_or_init::<CutsAsked>();

    if asked.is_told_by_the_host(Asked { begun, of: eyes }) {
        cuts(world, eyes);
    }
}
