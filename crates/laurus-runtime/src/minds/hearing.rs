use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_audio::Falls;
use laurus_physics::{Hearing, Physics};

use super::thinking::{eyes_of, is_of, standing};
use crate::{
    acoustics::{self, Medium, Reached},
    depths::Depths,
    sound::{
        EFFECTS, PlayedBy, Sound, VOICES,
        along::{ALONGS, Stretched, lines_are_laid},
        falls_of,
        groups::SoundGroups,
        sides::{Sided, Stands},
    },
};

const DECIBELS_TEN_TIMES_AS_FAR: f32 = 20.0;

type Heeded = (
    Entity,
    Option<Entity>,
    (f32, f32, Option<Falls>),
    Option<Sound>,
);

pub struct Noise {
    of: Entity,
    by: Option<Entity>,
    at: DVec3,
    stretched: Option<Stretched>,
    carries: f64,
    falls: Option<Falls>,
    across: f32,
    sided: Option<Sided>,
}

#[derive(Default)]
pub struct Noises {
    noises: Vec<Noise>,
    depths: Depths,
}

fn is_heeded(sound: &Sound, groups: &SoundGroups) -> bool {
    let is_made_in_the_world = [EFFECTS, VOICES].contains(&groups.of_the_five(&sound.group));

    sound.plays && !sound.everywhere && !sound.file.is_empty() && is_made_in_the_world
}

#[derive(Clone, Copy)]
struct Listening {
    at: DVec3,
    are_under: bool,
}

fn side_of(world: &World, depths: &Depths, of: Entity, at: DVec3, across: f32) -> Option<Sided> {
    Sided::of(world, depths, (of, Stands::WhereItIs), (at, across))
}

fn let_through(world: &World, depths: &Depths, noise: &Noise, at: DVec3, ears: Listening) -> f64 {
    let sided = if noise.stretched.is_some() {
        side_of(world, depths, noise.of, at, noise.across)
    } else {
        noise.sided
    };
    let medium = sided.map_or(Medium::Air, |sided| sided.medium_to(ears.are_under));
    let lost = sided.map_or(0.0, |sided| sided.decibels_lost_to(ears.are_under));
    let across_the_face = f64::from(10.0_f32.powf(-lost / DECIBELS_TEN_TIMES_AS_FAR));

    let hearing = Hearing::by_the_solids(world.resource::<Physics>(), Some(noise.of));
    let Reached { passes, bent } = acoustics::reached(medium, &hearing, at, ears.at);
    let round = bent.map_or(0.0, |bent| bent.kept.loudness());

    f64::from(passes.loudness().max(round)) * across_the_face
}

impl Noises {
    pub fn of(world: &mut World) -> Self {
        let groups = world
            .get_resource::<SoundGroups>()
            .cloned()
            .unwrap_or_default();
        let mut sounding = world.query::<(Entity, &Sound, Option<&PlayedBy>)>();

        let mut heeded: Vec<Heeded> = sounding
            .iter(world)
            .filter(|(_, sound, _)| is_heeded(sound, &groups))
            .map(|(of, sound, by)| {
                let along = Some(sound).filter(|sound| sound.along != ALONGS[0]);

                (
                    of,
                    by.map(|by| by.0),
                    (sound.decibels, sound.across, falls_of(sound)),
                    along.cloned(),
                )
            })
            .collect();

        heeded.sort_unstable_by_key(|(of, ..)| *of);
        lines_are_laid(
            world,
            heeded
                .iter()
                .filter_map(|(of, .., along)| Some((*of, along.as_ref()?))),
        );

        if heeded.is_empty() {
            return Self::default();
        }

        let depths = Depths::of_the_step(world);
        let noises = heeded
            .into_iter()
            .map(|(of, by, (decibels, across, falls), along)| {
                let at = standing(world, of).at;
                let stretched = along.and_then(|sound| Stretched::of(world, of, &sound));

                let sided = stretched
                    .is_none()
                    .then(|| side_of(world, &depths, of, at, across))
                    .flatten();

                Noise {
                    of,
                    by,
                    at,
                    stretched,
                    carries: f64::from(10.0_f32.powf(decibels / DECIBELS_TEN_TIMES_AS_FAR)),
                    falls,
                    across,
                    sided,
                }
            })
            .collect();

        Self { noises, depths }
    }

    pub fn heard_by(&self, world: &World, entity: Entity, hearing: f32) -> Option<DVec3> {
        if self.noises.is_empty() || hearing <= 0.0 {
            return None;
        }

        let at = eyes_of(world, entity);
        let ears = Listening {
            at,
            are_under: self.depths.face_over(world, at).is_some(),
        };
        let hearing = f64::from(hearing);

        self.noises
            .iter()
            .filter(|noise| {
                !is_of(world, noise.of, entity)
                    && noise.by.is_none_or(|by| !is_of(world, by, entity))
            })
            .filter_map(|noise| {
                let reaches = hearing * noise.carries;
                let at = noise
                    .stretched
                    .and_then(|stretched| stretched.heard_by(world, ears.at))
                    .map_or(noise.at, |nearest| nearest.at);
                let distance = at.distance(ears.at);

                let kept = noise
                    .falls
                    .map_or(1.0, |falls| f64::from(falls.kept_at(distance as f32)));
                let is_even = matches!(noise.falls, Some(Falls::Evenly { .. }));

                if kept <= 0.0 || !is_even && distance > reaches {
                    return None;
                }

                let through = let_through(world, &self.depths, noise, at, ears) * kept;
                let left_over = if is_even {
                    (reaches * through - 1.0) * distance.max(1.0)
                } else {
                    reaches * through - distance
                };

                (left_over >= 0.0).then_some((left_over, at))
            })
            .max_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, at)| at)
    }
}
