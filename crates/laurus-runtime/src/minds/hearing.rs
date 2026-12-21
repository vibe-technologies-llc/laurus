use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_audio::Bands;
use laurus_physics::{Past, Physics};

use super::thinking::{eyes_of, is_of, standing};
use crate::{
    acoustics,
    sound::{EFFECTS, PlayedBy, Sound, VOICES},
};

const DECIBELS_TEN_TIMES_AS_FAR: f32 = 20.0;

pub struct Noise {
    of: Entity,
    by: Option<Entity>,
    at: DVec3,
    carries: f64,
}

pub struct Noises(Vec<Noise>);

fn is_heeded(sound: &Sound) -> bool {
    let is_made_in_the_world = [EFFECTS, VOICES].contains(&sound.group.as_str());

    sound.plays && !sound.everywhere && !sound.file.is_empty() && is_made_in_the_world
}

fn let_through(world: &World, noise: &Noise, ears: DVec3) -> f64 {
    let physics = world.resource::<Physics>();
    let past = Past::one(noise.of);

    let passes = acoustics::passes(physics, noise.at, ears, past);

    let round = if passes == Bands::OPEN {
        0.0
    } else {
        acoustics::bent(physics, noise.at, ears, past).map_or(0.0, |bent| bent.kept.loudness())
    };

    f64::from(passes.loudness().max(round))
}

impl Noises {
    pub fn of(world: &mut World) -> Self {
        let mut sounding = world.query::<(Entity, &Sound, Option<&PlayedBy>)>();

        let mut heeded: Vec<(Entity, Option<Entity>, f32)> = sounding
            .iter(world)
            .filter(|(_, sound, _)| is_heeded(sound))
            .map(|(of, sound, by)| (of, by.map(|by| by.0), sound.decibels))
            .collect();

        heeded.sort_unstable_by_key(|(of, ..)| *of);

        let noises = heeded
            .into_iter()
            .map(|(of, by, decibels)| Noise {
                of,
                by,
                at: standing(world, of).at,
                carries: f64::from(10.0_f32.powf(decibels / DECIBELS_TEN_TIMES_AS_FAR)),
            })
            .collect();

        Self(noises)
    }

    pub const fn none() -> Self {
        Self(Vec::new())
    }

    pub fn heard_by(&self, world: &World, entity: Entity, hearing: f32) -> Option<DVec3> {
        if self.0.is_empty() || hearing <= 0.0 {
            return None;
        }

        let ears = eyes_of(world, entity);
        let hearing = f64::from(hearing);

        self.0
            .iter()
            .filter(|noise| {
                !is_of(world, noise.of, entity)
                    && noise.by.is_none_or(|by| !is_of(world, by, entity))
            })
            .filter_map(|noise| {
                let reaches = hearing * noise.carries;
                let distance = noise.at.distance(ears);

                if distance > reaches {
                    return None;
                }

                let left_over = reaches * let_through(world, noise, ears) - distance;

                (left_over >= 0.0).then_some((left_over, noise.at))
            })
            .max_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, at)| at)
    }
}
