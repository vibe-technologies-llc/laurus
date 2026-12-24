use laurus_render::View;

use super::Stage;
use crate::{cuts::Looking, game::Seat, jolts::as_it_is_shaken, panning::times_it_cut};

pub struct Looks {
    pub view: View,
    pub steady: View,
    pub looking: Looking,
}

impl Stage {
    pub(crate) fn looks_or(&self, otherwise: View) -> Looks {
        let eye = self.watched().unwrap_or(otherwise);
        let filmed = self.filmed(Some(eye));

        let steady = filmed.map_or_else(|| self.as_it_is_looked_at(eye), |filmed| filmed.view);
        let world = &self.game.world;
        let through = world.resource::<Seat>().watches;

        let looking = Looking {
            through,
            take: filmed.map(|filmed| filmed.take),
            from: steady.position,
            times_it_cut: through.map_or(0, |eyes| times_it_cut(world, eyes)),
        };

        Looks {
            view: self.as_the_person_has_it(as_it_is_shaken(world, steady)),
            steady,
            looking,
        }
    }
}
