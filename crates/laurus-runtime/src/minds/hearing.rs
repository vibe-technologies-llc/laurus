use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_physics::{Hearing, Physics};

use super::thinking::{eyes_of, is_of, standing};
use crate::{
    acoustics::{self, Medium, Reached},
    sound::{
        EFFECTS, PlayedBy, Sound, VOICES,
        along::{ALONGS, Stretched, lines_are_laid},
    },
};

const DECIBELS_TEN_TIMES_AS_FAR: f32 = 20.0;

pub struct Noise {
    of: Entity,
    by: Option<Entity>,
    at: DVec3,
    stretched: Option<Stretched>,
    carries: f64,
}

pub struct Noises(Vec<Noise>);

fn is_heeded(sound: &Sound) -> bool {
    let is_made_in_the_world = [EFFECTS, VOICES].contains(&sound.group.as_str());

    sound.plays && !sound.everywhere && !sound.file.is_empty() && is_made_in_the_world
}

fn let_through(world: &World, noise: &Noise, (at, ears): (DVec3, DVec3)) -> f64 {
    let hearing = Hearing::by_the_solids(world.resource::<Physics>(), Some(noise.of));
    let Reached { passes, bent } = acoustics::reached(Medium::Air, &hearing, at, ears);
    let round = bent.map_or(0.0, |bent| bent.kept.loudness());

    f64::from(passes.loudness().max(round))
}

impl Noises {
    pub fn of(world: &mut World) -> Self {
        let mut sounding = world.query::<(Entity, &Sound, Option<&PlayedBy>)>();

        let mut heeded: Vec<(Entity, Option<Entity>, f32, Option<Sound>)> = sounding
            .iter(world)
            .filter(|(_, sound, _)| is_heeded(sound))
            .map(|(of, sound, by)| {
                let along = Some(sound).filter(|sound| sound.along != ALONGS[0]);

                (of, by.map(|by| by.0), sound.decibels, along.cloned())
            })
            .collect();

        heeded.sort_unstable_by_key(|(of, ..)| *of);
        lines_are_laid(
            world,
            heeded
                .iter()
                .filter_map(|(of, .., along)| Some((*of, along.as_ref()?))),
        );

        let noises = heeded
            .into_iter()
            .map(|(of, by, decibels, along)| Noise {
                of,
                by,
                at: standing(world, of).at,
                stretched: along.and_then(|sound| Stretched::of(world, of, &sound)),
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
                let at = noise
                    .stretched
                    .and_then(|stretched| stretched.heard_by(world, ears))
                    .map_or(noise.at, |nearest| nearest.at);
                let distance = at.distance(ears);

                if distance > reaches {
                    return None;
                }

                let left_over = reaches * let_through(world, noise, (at, ears)) - distance;

                (left_over >= 0.0).then_some((left_over, at))
            })
            .max_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, at)| at)
    }
}
