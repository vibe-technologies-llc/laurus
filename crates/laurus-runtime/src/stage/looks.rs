use bevy_ecs::world::World as Everything;
use glam::DVec3;
use laurus_render::View;

use super::Stage;
use crate::{
    cuts::{Looking, Take},
    jolts::as_it_is_shaken,
    panning::times_it_cut,
    sighting,
};

pub fn looking_at(world: &Everything, take: Option<Take>, from: DVec3) -> Looking {
    let through = sighting::eyes_of(world);

    Looking {
        through,
        take,
        from,
        times_it_cut: through.map_or(0, |eyes| times_it_cut(world, eyes)),
        goes_over: sighting::going_over(world).is_some(),
        times_broken_off: sighting::times_broken_off(world),
    }
}

pub struct Looks {
    pub view: View,
    pub steady: View,
    pub looking: Looking,
}

impl Stage {
    pub(crate) fn looks_from_aside(&self, view: View) -> Looks {
        let steady = self.as_it_is_looked_at(view);

        Looks {
            view: self.as_the_person_has_it(steady),
            steady,
            looking: looking_at(&self.game.world, None, steady.position),
        }
    }

    pub(crate) fn looks_or(&self, otherwise: View) -> Looks {
        let eye = self.watched().unwrap_or(otherwise);
        let filmed = self.filmed(Some(eye));

        let steady = filmed.map_or_else(|| self.as_it_is_looked_at(eye), |filmed| filmed.view);
        let world = &self.game.world;

        let looking = looking_at(world, filmed.map(|filmed| filmed.take), steady.position);

        Looks {
            view: self.as_the_person_has_it(as_it_is_shaken(world, steady)),
            steady,
            looking,
        }
    }
}
