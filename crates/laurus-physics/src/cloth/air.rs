use std::f32::consts::{PI, TAU};

use glam::{DVec3, Vec3};

const ROUGH_ALONG: f32 = 0.22;
const ROUGH_ACROSS: f32 = 0.24;
const ROUGH_UP: f32 = 0.14;
const EDDIES: [Eddy; 3] = [
    Eddy {
        metres: 7.3,
        leans: 0.31,
        rises: 0.23,
        strong: 0.5,
    },
    Eddy {
        metres: 2.9,
        leans: -0.43,
        rises: 0.37,
        strong: 0.32,
    },
    Eddy {
        metres: 1.1,
        leans: 0.27,
        rises: -0.52,
        strong: 0.18,
    },
];

struct Eddy {
    metres: f32,
    leans: f32,
    rises: f32,
    strong: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blowing {
    pub velocity: DVec3,
    pub blown: DVec3,
}

pub(super) struct Gusts {
    along: Vec3,
    across: Vec3,
    speed: f32,
    begin_at: [f32; EDDIES.len()],
}

fn wave(turns: f32) -> f32 {
    let within = (turns - turns.round()) * TAU;

    let first = within * (4.0 / PI - 4.0 / (PI * PI) * within.abs());

    first * (0.775 + 0.225 * first.abs())
}

impl Blowing {
    pub fn is_still(&self) -> bool {
        self.velocity == DVec3::ZERO
    }

    #[must_use]
    pub fn goes_on(self, seconds: f64) -> Self {
        Self {
            blown: self.blown + self.velocity * seconds,
            ..self
        }
    }
}

impl Gusts {
    pub fn about(origin: DVec3, blowing: &Blowing) -> Self {
        let speed = blowing.velocity.length();
        let along = blowing.velocity.normalize_or(DVec3::X);
        let across = along.cross(DVec3::Y).normalize_or(DVec3::Z);

        let from = origin - blowing.blown;

        let begin_at = EDDIES.map(|eddy| {
            let turns = (from.dot(along)
                + from.dot(across) * f64::from(eddy.leans)
                + from.y * f64::from(eddy.rises))
                / f64::from(eddy.metres);

            (turns - turns.floor()) as f32
        });

        Self {
            along: along.as_vec3(),
            across: across.as_vec3(),
            speed: speed as f32,
            begin_at,
        }
    }

    pub fn at(&self, at: Vec3) -> Vec3 {
        if self.speed == 0.0 {
            return Vec3::ZERO;
        }

        let [ahead, aside, up] = [at.dot(self.along), at.dot(self.across), at.y];

        let mut rough = Vec3::ZERO;

        for (eddy, begins) in EDDIES.iter().zip(self.begin_at) {
            let turns = begins + (ahead + aside * eddy.leans + up * eddy.rises) / eddy.metres;

            rough += Vec3::new(wave(turns), wave(turns + 0.37), wave(turns + 0.71)) * eddy.strong;
        }

        (self.along * (1.0 + rough.x * ROUGH_ALONG)
            + self.across * (rough.y * ROUGH_ACROSS)
            + Vec3::Y * (rough.z * ROUGH_UP))
            * self.speed
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use glam::{DVec3, Vec3};

    use super::{Blowing, Gusts, wave};

    #[test]
    fn a_wave_worked_out_quickly_is_nearly_a_sine() {
        for step in -500..500 {
            let turns = step as f32 * 0.013;

            assert!((wave(turns) - (turns * TAU).sin()).abs() < 2e-3, "{turns}");
        }
    }

    #[test]
    fn gusts_come_and_go_about_the_wind_and_are_none_where_none_blows() {
        let blowing = Blowing {
            velocity: DVec3::new(8.0, 0.0, 0.0),
            blown: DVec3::ZERO,
        };
        let mut mean = Vec3::ZERO;
        let mut now = blowing;

        for _ in 0..6000 {
            now = now.goes_on(1.0 / 60.0);

            let blows = Gusts::about(DVec3::new(1e4, 2.0, -1e4), &now).at(Vec3::ONE);

            assert!(blows.distance(Vec3::X * 8.0) < 4.0);

            mean += blows / 6000.0;
        }

        assert!(mean.distance(Vec3::X * 8.0) < 0.3, "{mean}");
        assert_eq!(
            Gusts::about(DVec3::ZERO, &Blowing::default()).at(Vec3::ONE),
            Vec3::ZERO
        );
    }
}
