use std::{path::PathBuf, time::Duration};

use bevy_ecs::world::World;

use super::{
    playing::{Gathered, Heard, Playing, gathered},
    plays_in_turn,
};
use crate::{roots::Roots, sound::Sounds, watch::Watcher};

pub struct Unheard {
    sounds: Sounds,
    music: Playing,
    waits: bool,
}

impl Unheard {
    pub fn within(library: PathBuf, roots: Roots) -> Self {
        Self {
            sounds: Sounds::within(roots, &Watcher::default()).kept_in(library),
            music: Playing::default(),
            waits: false,
        }
    }

    #[must_use]
    pub fn waiting_for_its_files(self) -> Self {
        Self {
            waits: true,
            ..self
        }
    }

    #[cfg(test)]
    pub const fn sounds_mut(&mut self) -> &mut Sounds {
        &mut self.sounds
    }

    fn lacks_the_files_of_what_plays(&mut self, world: &mut World) -> bool {
        plays_in_turn(world).iter().any(|(of, music)| {
            matches!(
                gathered(world, &mut self.sounds, (*of, music)),
                Gathered::Nothing
            )
        })
    }

    pub fn counts(&mut self, world: &mut World, passed: Duration) {
        if self.waits {
            self.sounds.wait_for_what_is_being_read();
        }

        self.sounds.takes_what_was_read(None);
        self.sounds.counts(world, passed);

        if self.lacks_the_files_of_what_plays(world) {
            return;
        }

        self.music.hears(
            world,
            &mut self.sounds,
            None,
            Heard {
                volume: 0.0,
                passed,
                is_held: false,
            },
        );
    }
}
