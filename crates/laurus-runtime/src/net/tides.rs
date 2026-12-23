use std::collections::VecDeque;

use bevy_ecs::{query::With, world::World};
use laurus_scene::{Packs, Tide, Tilemap, Unpacked, Water, Weather, Whole, wind_that_blows};

use crate::net::moves::Garbled;

const MOST_REMEMBERED: usize = 16;
const LATEST: f64 = 1e9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub at: u32,
    pub seconds: f64,
}

#[derive(Default)]
pub struct Tides {
    told: VecDeque<Stood>,
}

pub fn tide_of(world: &mut World) -> Option<f64> {
    let is_blown = wind_that_blows(world).is_some_and(|wind| wind.speed > 0.0);
    let is_wet = is_blown && world.query::<&Water>().iter(world).next().is_some();
    let has_tiles_that_move = world
        .query::<&Tilemap>()
        .iter(world)
        .any(|tilemap| !tilemap.cycles.is_empty());

    let has_storms = world
        .query_filtered::<&Weather, With<Whole>>()
        .iter(world)
        .any(|weather| weather.flashes > 0.0);

    (is_wet || has_tiles_that_move || has_storms).then(|| world.resource::<Tide>().stepped)
}

impl Stood {
    pub fn written(self) -> Vec<u8> {
        let mut bytes = Vec::new();

        bytes.pack_count(self.at.into());
        bytes.extend_from_slice(&self.seconds.to_le_bytes());

        bytes
    }

    pub fn read(bytes: &[u8]) -> Result<Self, Garbled> {
        let mut bytes = Unpacked(bytes);

        let at = bytes.small_count()?;
        let seconds = bytes.double()?;

        bytes.ended()?;

        if !(-LATEST..=LATEST).contains(&seconds) {
            return Err(Garbled::TooFar);
        }

        Ok(Self { at, seconds })
    }

    fn after(self, milliseconds: f64) -> f64 {
        self.seconds + (milliseconds - f64::from(self.at)) / 1000.0
    }
}

impl Tides {
    pub fn hears(&mut self, stood: Stood) {
        if self.told.back().is_some_and(|last| last.at >= stood.at) {
            return;
        }

        if self.told.len() == MOST_REMEMBERED {
            self.told.pop_front();
        }

        self.told.push_back(stood);
    }

    pub fn shown(&self, milliseconds: f64) -> Option<f64> {
        let [first, last] = [self.told.front()?, self.told.back()?];

        if milliseconds <= f64::from(first.at) {
            return Some(first.after(milliseconds));
        }

        if milliseconds >= f64::from(last.at) {
            return Some(last.after(milliseconds));
        }

        self.told
            .iter()
            .zip(self.told.iter().skip(1))
            .find(|(_, to)| milliseconds <= f64::from(to.at))
            .map(|(from, to)| {
                let share = (milliseconds - f64::from(from.at)) / f64::from(to.at - from.at);

                from.seconds + (to.seconds - from.seconds) * share
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Stood, Tides};

    #[test]
    fn the_sea_of_a_host_who_halts_it_halts_for_who_joined_as_it_did_there() {
        let mut tides = Tides::default();

        assert_eq!(tides.shown(100.0), None);

        for (at, seconds) in [(1000, 7.0), (1050, 7.05), (1100, 7.05), (1050, 9.0)] {
            tides.hears(Stood { at, seconds });
        }

        for (milliseconds, seconds) in [
            (900.0, 6.9),
            (1025.0, 7.025),
            (1080.0, 7.05),
            (1200.0, 7.15),
        ] {
            let shown = tides.shown(milliseconds).expect("a sea");

            assert!((shown - seconds).abs() < 1e-9, "{shown} at {milliseconds}");
        }
    }

    #[test]
    fn only_the_last_of_what_was_told_is_remembered() {
        let mut tides = Tides::default();

        for at in 0..100 {
            tides.hears(Stood {
                at: at * 50,
                seconds: 0.0,
            });
        }

        assert_eq!(tides.told.len(), super::MOST_REMEMBERED);
    }
}
