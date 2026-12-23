use std::collections::BTreeMap;

use bevy_ecs::{resource::Resource, world::World};
use laurus_input::Player;

use super::{SKIP, parts::Cutscene};
use crate::{game::Asked, net::leading::Led};

pub const EVERYONE: &str = "everyone";
pub const THE_HOST: &str = "host";
pub const ANYONE: &str = "anyone";
pub const WHO_SKIPS: [&str; 3] = [EVERYONE, THE_HOST, ANYONE];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Voices {
    pub asked: u8,
    pub of: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct AtTheScreen {
    pub is_nobody: bool,
}

#[derive(Debug, Default)]
pub struct Askers {
    here: u32,
    afar: BTreeMap<Player, u32>,
}

impl Voices {
    pub const fn agree(self) -> bool {
        self.asked > 0 && self.asked >= self.of
    }
}

pub fn is_pressed_here(world: &World) -> bool {
    let asked = &world.resource::<Asked>().0;
    let led = &world.resource::<Led>().steps;

    asked
        .players()
        .into_iter()
        .filter(|player| led.iter().all(|(afar, _)| afar != player))
        .any(|player| asked.of(player).pressed(SKIP))
}

impl Askers {
    pub fn hear(&mut self, world: &World, last: u32) {
        let led = &world.resource::<Led>().steps;

        self.afar
            .retain(|player, _| led.iter().any(|(plays, _)| plays == player));

        for (player, steps) in led {
            let asks = steps
                .iter()
                .filter_map(|step| step.skips)
                .max()
                .unwrap_or_default()
                .min(last);
            let before = self.afar.entry(*player).or_default();

            *before = asks.max(*before);
        }

        if is_pressed_here(world) {
            self.here = last;
        }
    }

    pub const fn have_asked_here(&self, roll: u32) -> bool {
        self.here >= roll
    }

    pub fn voices(&self, said: &Cutscene, roll: u32, is_nobody_here: bool) -> Voices {
        let asks_here = !is_nobody_here && self.here >= roll;
        let afar = self.afar.values().filter(|asked| **asked >= roll).count();

        let (asked, of) = match said.skipped_by.as_str() {
            THE_HOST => (usize::from(asks_here), 1),
            ANYONE => (usize::from(asks_here || afar > 0), 1),
            _ => (
                afar + usize::from(asks_here),
                self.afar.len() + usize::from(!is_nobody_here),
            ),
        };
        let small = |count| u8::try_from(count).unwrap_or(u8::MAX);

        Voices {
            asked: small(asked),
            of: small(of),
        }
    }
}
