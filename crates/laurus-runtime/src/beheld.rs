mod corner;
mod solids;
mod told;
mod verbs;

use bevy_ecs::{entity::Entity, resource::Resource};
use laurus_input::{Context, Reads, Source};
use laurus_platform::Key;

pub(crate) use self::{
    corner::Corner,
    told::{Met, met_by_solids, named_itself_or_above, told_of},
};
pub use self::{
    solids::{Ink, MOST_SOLID_LINES, SolidLines, solid_lines_of},
    told::How,
    verbs::VERBS,
};
use crate::game::Game;

pub const SHOWS_SOLIDS: &str = "show-what-is-solid";
pub const ASKS_WHAT_IS: &str = "ask-what-this-is";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wished {
    InTheView,
    Of(Entity),
}

#[derive(Debug, Default, Resource)]
pub struct Beheld {
    is_made: bool,
    shows_solids: bool,
    wished: Option<Wished>,
}

impl Beheld {
    pub const fn is_of_a_game_being_made(&mut self, is_made: bool) {
        self.is_made = is_made;
    }

    pub const fn takes_what_was_wished(&mut self) -> Option<Wished> {
        self.wished.take()
    }
}

pub fn asks_what_is() -> Reads {
    Reads::button([Key::F1])
}

pub fn shows_what_is_solid() -> Reads {
    Reads::button(
        [Key::ShiftLeft, Key::ShiftRight]
            .into_iter()
            .filter_map(|held| Source::from(held).held_with(Source::from(Key::F1))),
    )
}

pub fn heard_while_it_is_made(context: Context) -> Context {
    context
        .with(ASKS_WHAT_IS, asks_what_is())
        .with(SHOWS_SOLIDS, shows_what_is_solid())
}

impl Game {
    pub fn are_solids_shown(&self) -> bool {
        self.world.resource::<Beheld>().shows_solids
    }

    pub fn shows_solids(&mut self, shows: bool) {
        self.world.resource_mut::<Beheld>().shows_solids = shows;
    }
}

#[cfg(test)]
mod tests;
