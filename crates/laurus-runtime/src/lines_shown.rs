use bevy_ecs::entity::Entity;

use crate::{cutscenes, game::Game, stories};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineAt {
    OfAStory {
        story: Entity,
        node: String,
        line: u32,
        question: u32,
    },
    OfACutscene {
        line: Entity,
        roll: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineShown {
    pub at: LineAt,
    pub who: String,
    pub says: String,
}

impl Game {
    pub fn lines_shown(&mut self) -> Vec<LineShown> {
        let mut shown = cutscenes::lines_shown(&self.world);

        shown.extend(stories::lines_shown(&mut self.world));
        shown
    }
}
