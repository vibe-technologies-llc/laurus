use std::mem;

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;
use laurus_scene::Id;

use super::shown::Chooses;

const MOST_PICKS_WAITING: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picked {
    pub story: Id,
    pub chooses: Chooses,
    pub by: Option<Player>,
    pub question: Option<u32>,
}

#[derive(Debug, Default, Resource)]
pub struct Picks(Vec<Picked>);

impl Picks {
    pub fn takes(world: &mut World, picked: Picked) {
        let picks = &mut world.get_resource_or_init::<Self>().into_inner().0;

        if picks.len() < MOST_PICKS_WAITING {
            picks.push(picked);
        }
    }

    pub fn are_taken(world: &mut World) -> Vec<Picked> {
        world
            .get_resource_mut::<Self>()
            .map_or_else(Vec::new, |mut picks| mem::take(&mut picks.0))
    }
}
