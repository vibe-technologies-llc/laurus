use std::{f32::consts::TAU, iter, sync::Arc};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_audio::{Clip, Piece};
use laurus_physics::{Boat, Driving, Vehicle};
use laurus_scene::Kind;

const TIMES: Kind = Kind::number(0.01, 100.0, "×");
const SAMPLES_A_SECOND_OF_THE_HUM: u32 = 48_000;
const HERTZ_BETWEEN_THE_PARTIALS_OF_THE_HUM: u32 = 30;
const PARTIALS_OF_THE_HUM: u32 = 24;
const SHARE_OF_THE_UNEVEN_FIRING: f32 = 0.35;
const LOUDEST_OF_THE_HUM: f32 = 0.5;

laurus_scene::part! {
    "engine" => Engine says "Makes the sound beside it the engine of the car or boat it hangs from, heard at the pitch of its turns; a sound with no file is a hum the engine makes itself." {
        at_idle: f32 = 0.6, TIMES, "How many times as high as the sound it is heard while the engine idles, or a boat's screws stand.";
        at_most: f32 = 2.4, TIMES, "How many times as high as the sound it is heard at its most: a car's redline, a boat's full throttle.";
        let_off: f32 = 8.0, Kind::number(0.0, 100.0, "dB"), "How many decibels quieter it is with the throttle let go.";
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Revs {
    pub pitch: f32,
    pub quieter_by: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Working {
    pub of: Entity,
    pub wanted: Revs,
}

impl Revs {
    pub(crate) fn toward(self, wanted: Self, share: f32) -> Self {
        Self {
            pitch: self.pitch + (wanted.pitch - self.pitch) * share,
            quieter_by: self.quieter_by + (wanted.quieter_by - self.quieter_by) * share,
        }
    }
}

impl Engine {
    pub(crate) fn revs(&self, turns: f32, throttle: f32) -> Revs {
        Revs {
            pitch: self.at_idle + (self.at_most - self.at_idle) * turns.clamp(0.0, 1.0),
            quieter_by: self.let_off * (1.0 - throttle.clamp(0.0, 1.0)),
        }
    }
}

fn turns_and_throttle(world: &World, entity: Entity) -> Option<(f32, f32)> {
    let driving = world.get::<Driving>(entity).copied();

    if let Some(vehicle) = world.get::<Vehicle>(entity) {
        return Some(driving.map_or((0.0, 0.0), |driving| {
            let turns = (driving.rpm - vehicle.idle) / (vehicle.redline - vehicle.idle).max(1.0);
            let throttle = if driving.gear < 0 {
                -driving.throttle
            } else {
                driving.throttle
            };

            (turns, throttle)
        }));
    }

    let boat = world.get::<Boat>(entity)?;

    Some(driving.map_or((0.0, 0.0), |driving| {
        (driving.rpm / boat.rpm.max(1.0), driving.throttle.abs())
    }))
}

pub(crate) fn working(world: &World, sounding: Entity) -> Option<Working> {
    let engine = world.get::<Engine>(sounding)?;

    iter::successors(Some(sounding), |below| {
        world.get::<ChildOf>(*below).map(ChildOf::parent)
    })
    .find_map(|of| {
        let (turns, throttle) = turns_and_throttle(world, of)?;

        Some(Working {
            of,
            wanted: engine.revs(turns, throttle),
        })
    })
}

pub(crate) fn hum() -> Option<Piece> {
    let second = SAMPLES_A_SECOND_OF_THE_HUM;
    let mut samples: Vec<f32> = (0..second)
        .map(|sample| {
            let seconds = sample as f32 / second as f32;

            (1..=PARTIALS_OF_THE_HUM)
                .map(|partial| {
                    let share = if partial.is_multiple_of(2) {
                        1.0
                    } else {
                        SHARE_OF_THE_UNEVEN_FIRING
                    };
                    let hertz = (partial * HERTZ_BETWEEN_THE_PARTIALS_OF_THE_HUM) as f32;

                    share / partial as f32 * (TAU * (hertz * seconds).fract()).sin()
                })
                .sum()
        })
        .collect();

    let peak = samples
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));

    for sample in &mut samples {
        *sample *= LOUDEST_OF_THE_HUM / peak.max(f32::MIN_POSITIVE);
    }

    Clip::of(second, 1, samples)
        .ok()
        .map(|clip| Piece::Clip(Arc::new(clip)))
}
