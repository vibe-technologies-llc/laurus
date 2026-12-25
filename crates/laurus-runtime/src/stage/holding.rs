use std::{mem, time::Duration};

use laurus_scene::Clock;

use super::Stage;
use crate::game::Goes;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Hold {
    #[default]
    LetGo,
    Held,
    LedOnOnce,
}

impl Hold {
    const fn keeps_it_still(self, waits: bool) -> bool {
        match self {
            Self::LetGo => false,
            Self::Held => true,
            Self::LedOnOnce => waits,
        }
    }

    const fn held_or_not(self, holds: bool) -> Self {
        match (self, holds) {
            (_, false) => Self::LetGo,
            (Self::LetGo, true) => Self::Held,
            (held, true) => held,
        }
    }

    const fn goes(&mut self, passed: Duration) -> Goes {
        match self {
            Self::LetGo => Goes::AsTimeSays(passed),
            Self::Held => Goes::AsTimeSays(Duration::ZERO),

            Self::LedOnOnce => {
                *self = Self::Held;

                Goes::ByOneStep
            }
        }
    }
}

impl Stage {
    pub fn holds_still(&mut self, holds: bool) {
        let next = self.hold.held_or_not(holds && !self.is_still());

        if next == self.hold {
            return;
        }

        self.hold = next;
        self.lets_the_game_go();
    }

    pub fn leads_on_by_a_step(&mut self) {
        if self.is_still() {
            return;
        }

        self.holds_still(true);
        self.hold = Hold::LedOnOnce;
    }

    pub fn is_held(&self) -> bool {
        self.hold != Hold::LetGo
    }

    pub(crate) fn keeps_still(&self) -> bool {
        self.hold == Hold::Held
    }

    pub(super) const fn waits_where_it_is_held(&self) -> bool {
        self.hold.keeps_it_still(self.waits_for_regions)
    }

    pub(super) const fn goes_as_it_is_held(&mut self, passed: Duration) -> Goes {
        self.hold.goes(passed)
    }

    pub(super) fn takes_up_a_scene_as_it_was_held(&mut self) {
        let hold = mem::take(&mut self.hold);

        self.advance(Duration::ZERO);
        self.hold = hold;
    }

    pub(super) fn stays_held(&mut self, passed: Duration) {
        if self.waits_for_regions {
            self.follows_its_regions(passed);
        }

        let was_paused = mem::replace(&mut self.game.world.resource_mut::<Clock>().is_paused, true);

        self.gather(passed);
        self.game.world.resource_mut::<Clock>().is_paused = was_paused;
    }
}

#[cfg(test)]
mod tests;
