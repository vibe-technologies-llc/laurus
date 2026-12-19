use std::{array, f64::consts::TAU};

use glam::{DVec2, DVec3, Vec2};

use crate::{crowd::Wind, shaders};

const MOST_WAVES: usize = shaders::Frame::ZEROED.waves.len();
const SHORTEST: f64 = 0.03;
const LONGEST: f64 = 64.0;
const TURNS_BETWEEN_TWO: f64 = 0.618_033_988_749_894_9;
const STRAYS_BY: f64 = 0.7;
const PULLS_DOWN: f64 = 9.81;
const TENSION_OVER_DENSITY: f64 = 7.4e-5;
const LONGEST_AT_A_METRE_A_SECOND: f32 = 0.3;
const STEEPNESS_OF_A_BREATH: f32 = 0.003;
const STEEPNESS_A_METRE_A_SECOND: f32 = 0.005_12;
const STRONGEST: f32 = 25.0;
const HELD_TO_THE_WIND: i32 = 3;

pub(crate) type Waves = [[f32; 4]; MOST_WAVES];

struct Wave {
    a_metre: DVec2,
    toward: Vec2,
    metres: f64,
}

impl Wave {
    fn numbered(number: usize) -> Self {
        let turned = number as f64 * TURNS_BETWEEN_TWO;
        let strays = (turned * 7.0).fract() * STRAYS_BY;
        let part = (number as f64 + strays) / MOST_WAVES as f64;
        let metres = LONGEST * (SHORTEST / LONGEST).powf(part);
        let toward = DVec2::from_angle(turned.fract() * TAU);

        Self {
            a_metre: toward * (TAU / metres),
            toward: toward.as_vec2(),
            metres,
        }
    }

    fn turns_a_second(&self) -> f64 {
        let a_metre = self.a_metre.length();

        (PULLS_DOWN * a_metre + TENSION_OVER_DENSITY * a_metre.powi(3)).sqrt()
    }

    fn share_in(&self, wind: &Wind) -> f32 {
        let along = self
            .toward
            .dot(wind.toward.normalize_or_zero())
            .clamp(-1.0, 1.0);
        let held = (0.5 + 0.5 * along).powi(HELD_TO_THE_WIND);
        let longest = LONGEST_AT_A_METRE_A_SECOND * wind.metres_a_second.powi(2);
        let grown = (longest / self.metres as f32).powi(2);

        held * (grown / (1.0 + grown))
    }
}

fn steepness_in(wind: &Wind) -> f32 {
    let speed = wind.metres_a_second.clamp(0.0, STRONGEST);

    STEEPNESS_OF_A_BREATH * speed.min(1.0) + STEEPNESS_A_METRE_A_SECOND * speed
}

pub(crate) fn waves(wind: Option<&Wind>, eye: DVec3) -> Waves {
    let Some(wind) = wind.filter(|wind| wind.metres_a_second > 0.0) else {
        return [[0.0; 4]; MOST_WAVES];
    };

    let waves: [Wave; MOST_WAVES] = array::from_fn(Wave::numbered);
    let shares = waves.each_ref().map(|wave| wave.share_in(wind));
    let whole: f32 = shares.iter().sum();
    let steepness = steepness_in(wind);

    array::from_fn(|number| {
        let wave = &waves[number];
        let reached =
            wave.a_metre.dot(DVec2::new(eye.x, eye.z)) - wave.turns_a_second() * wind.seconds;
        let leans = (2.0 * steepness * shares[number] / whole.max(f32::MIN_POSITIVE)).sqrt();

        [
            wave.a_metre.x as f32,
            wave.a_metre.y as f32,
            reached.rem_euclid(TAU) as f32,
            leans,
        ]
    })
}

#[cfg(test)]
mod tests;
