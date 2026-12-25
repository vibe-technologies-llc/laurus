use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    query::Has,
    world::World,
};
use glam::DVec3;
use laurus_audio::{Heard, Losses};
use laurus_physics::{Sounds as Stuff, Stopped};
use laurus_scene::{Id, Standing};

use super::{Sound, engine::Engine, storm::Storm};
use crate::{beheld::named_itself_or_above, preferences::Volumes};

pub const MOST_SOUNDS_TOLD: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub enum Ended {
    RanOut,
    FadedOut,
    TooSoon { apart: f32 },
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Muted {
    Everything,
    ItsGroup,
    ThePlay,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WhyNot {
    NotPlaying,
    Ended(Ended),
    NamesNoFile,
    NothingOfTheStorm,
    BeingRead,
    VideoPaused,
    WorldPaused,
    TimeStopped,
    Muted(Muted),
    OnlyUnderWater,
    FadedOut,
    TooQuiet,
    AtOnce { most: u32 },
    LouderTookTheVoices,
    NoVoiceFree,
    NotBroughtIn,
    WaitsToComeIn,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Between {
    pub at: DVec3,
    pub thing: Option<Id>,
    pub stuff: Stuff,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub at: DVec3,
    pub metres: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeardSound {
    pub of: Option<Entity>,
    pub id: Option<Id>,
    pub file: String,
    pub stood: Option<Stood>,
    pub decibels: Option<f32>,
    pub losses: Option<Losses>,
    pub round: Option<DVec3>,
    pub between: Vec<Between>,
    pub why_not: Option<WhyNot>,
}

#[derive(Default)]
pub struct Telling {
    rows: Vec<HeardSound>,
    between: EntityHashMap<Vec<Between>>,
}

pub fn decibels_of(loudness: f32) -> Option<f32> {
    (loudness > 0.0).then(|| 20.0 * loudness.log10())
}

pub fn muted(volumes: Volumes, group: &str, preview: f32) -> Option<Muted> {
    if preview <= 0.0 {
        Some(Muted::ThePlay)
    } else if volumes.is_all_turned_down() {
        Some(Muted::Everything)
    } else {
        (volumes.share(group) <= 0.0).then_some(Muted::ItsGroup)
    }
}

impl HeardSound {
    pub fn silent(world: &World, of: Entity, file: &str, why_not: WhyNot) -> Self {
        Self {
            of: Some(of),
            id: world.get::<Id>(of).cloned(),
            file: file.to_owned(),
            stood: None,
            decibels: None,
            losses: None,
            round: None,
            between: Vec::new(),
            why_not: Some(why_not),
        }
    }

    pub fn standing(self, at: DVec3, ears: DVec3) -> Self {
        Self {
            stood: Some(Stood {
                at,
                metres: at.distance(ears),
            }),
            ..self
        }
    }

    pub fn heard(self, heard: &Heard) -> Self {
        Self {
            decibels: decibels_of(heard.loudness_now()),
            losses: Some(heard.losses()),
            ..self
        }
    }
}

fn loudest_then_nearest(one: &HeardSound, other: &HeardSound) -> std::cmp::Ordering {
    let ranked = |row: &HeardSound| {
        let loud = row
            .why_not
            .is_none()
            .then_some(row.decibels)
            .flatten()
            .unwrap_or(f32::NEG_INFINITY);
        let metres = row.stood.map_or(0.0, |stood| stood.metres);

        (loud, metres)
    };
    let [(loud, metres), (other_loud, other_metres)] = [ranked(one), ranked(other)];

    other_loud
        .total_cmp(&loud)
        .then(metres.total_cmp(&other_metres))
        .then_with(|| one.of.cmp(&other.of))
}

impl Telling {
    pub fn begins(&mut self) {
        self.rows.clear();
    }

    pub fn meets(&mut self, world: &World, of: Entity, met: &[Stopped]) {
        let between = met
            .iter()
            .map(|stopped| Between {
                at: stopped.met.at,
                thing: named_itself_or_above(world, stopped.met.entity),
                stuff: stopped.sounds,
            })
            .collect();

        self.between.insert(of, between);
    }

    pub fn takes(&mut self, row: HeardSound) {
        let between = row
            .of
            .filter(|_| row.stood.is_some())
            .and_then(|of| self.between.get(&of))
            .cloned()
            .unwrap_or_default();

        self.rows.push(HeardSound { between, ..row });
    }

    pub fn shuts_off(&mut self, of: Entity, why: WhyNot) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.of == Some(of))
            && row.why_not.is_none()
        {
            row.why_not = Some(why);
        }
    }

    pub fn takes_what_does_not_sound(&mut self, world: &mut World, ears: DVec3) {
        let told: EntityHashMap<()> = self
            .rows
            .iter()
            .filter_map(|row| Some((row.of?, ())))
            .collect();
        let sounding = world.query::<(
            Entity,
            &Sound,
            &Standing,
            Option<&Ended>,
            Has<Storm>,
            Has<Engine>,
        )>();
        let world: &World = world;

        for (of, sound, standing, ended, is_of_a_storm, is_an_engine) in
            sounding.query_manual(world)
        {
            if told.contains_key(&of) {
                continue;
            }

            let why_not = match (sound.plays, ended) {
                (true, _) if is_of_a_storm => WhyNot::NothingOfTheStorm,
                (true, _) if sound.file.is_empty() && !is_an_engine => WhyNot::NamesNoFile,
                (true, _) => WhyNot::NotPlaying,
                (false, Some(ended)) => WhyNot::Ended(*ended),
                (false, None) => WhyNot::NotPlaying,
            };
            let row = HeardSound::silent(world, of, &sound.file, why_not);
            let row = if sound.everywhere {
                row
            } else {
                row.standing(standing.at, ears)
            };

            self.takes(row);
        }
    }

    pub fn ends(&mut self) {
        let told: EntityHashMap<()> = self
            .rows
            .iter()
            .filter_map(|row| Some((row.of?, ())))
            .collect();

        self.between.retain(|of, _| told.contains_key(of));
        self.rows.sort_by(loudest_then_nearest);
    }

    pub fn rows(&self) -> &[HeardSound] {
        &self.rows
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::world::World;

    use super::{HeardSound, Telling, WhyNot};

    #[test]
    fn what_lay_between_is_forgotten_once_the_sound_is_gone() {
        let mut world = World::new();
        let mut telling = Telling::default();

        let stays = world.spawn_empty().id();
        let goes = world.spawn_empty().id();

        telling.meets(&world, stays, &[]);
        telling.meets(&world, goes, &[]);
        telling.takes(HeardSound::silent(&world, stays, "", WhyNot::NotPlaying));
        telling.ends();

        assert!(telling.between.contains_key(&stays));
        assert!(!telling.between.contains_key(&goes));
    }
}
