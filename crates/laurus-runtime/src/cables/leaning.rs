use std::f64::consts::TAU;

use glam::{DQuat, DVec3};
use laurus_physics::{Blowing, Wears};

const GRAVITY: f64 = 9.81;
const KILOGRAMS_OF_A_CUBIC_METRE_OF_AIR: f64 = 1.2;
const LEAST_SHARE_ACROSS: f64 = 1e-6;
const SHARE_OF_ITS_SAG_IT_SWINGS_ABOUT: f64 = 0.8;
const LEAST_METRES_IT_SAGS: f64 = 0.02;
const SQUALLS: [Squall; 4] = [
    Squall {
        metres: 97.0,
        aside: 0.21,
        strong: 0.24,
    },
    Squall {
        metres: 41.0,
        aside: -0.37,
        strong: 0.16,
    },
    Squall {
        metres: 17.0,
        aside: 0.29,
        strong: 0.1,
    },
    Squall {
        metres: 6.7,
        aside: -0.18,
        strong: 0.06,
    },
];

struct Squall {
    metres: f64,
    aside: f64,
    strong: f64,
}

impl Squall {
    fn turns_a_second(&self, speed: f64) -> f64 {
        speed / self.metres
    }

    fn at(&self, from: DVec3, along: DVec3) -> f64 {
        let across = along.cross(DVec3::Y);
        let turns = (from.dot(along) + from.dot(across) * self.aside) / self.metres;

        ((turns - turns.floor()) * TAU).sin()
    }
}

fn share_that_is_followed(asks: f64, swings: f64) -> f64 {
    (swings * swings / (swings * swings + asks * asks)).sqrt()
}

pub fn pulls_toward(blowing: &Blowing, at: DVec3, wears: &Wears, sags: f64) -> DVec3 {
    let still = DVec3::NEG_Y * GRAVITY;
    let speed = blowing.velocity.length();

    if speed <= f64::EPSILON || wears.drag <= 0.0 {
        return still;
    }

    let along = blowing.velocity / speed;
    let from = at - blowing.blown;
    let swings = (GRAVITY / (sags.max(LEAST_METRES_IT_SAGS) * SHARE_OF_ITS_SAG_IT_SWINGS_ABOUT))
        .sqrt()
        / TAU;

    let gusts: f64 = SQUALLS
        .iter()
        .map(|squall| {
            let follows = share_that_is_followed(squall.turns_a_second(speed), swings);

            squall.at(from, along) * squall.strong * follows
        })
        .sum();
    let felt = speed * (1.0 + gusts);
    let pushes = 0.5
        * KILOGRAMS_OF_A_CUBIC_METRE_OF_AIR
        * f64::from(wears.drag / wears.weighs)
        * felt
        * felt;

    still + along * pushes
}

pub fn leans(apart: Option<DVec3>, pulled: DVec3) -> DQuat {
    let Some(about) = apart.and_then(DVec3::try_normalize) else {
        return DQuat::from_rotation_arc(DVec3::NEG_Y, pulled.normalize_or(DVec3::NEG_Y));
    };
    let [falls, pulled] = [DVec3::NEG_Y, pulled].map(|pull| pull.reject_from_normalized(about));

    if falls.length_squared() < LEAST_SHARE_ACROSS {
        return DQuat::IDENTITY;
    }

    DQuat::from_axis_angle(
        about,
        falls.cross(pulled).dot(about).atan2(falls.dot(pulled)),
    )
}

#[cfg(test)]
mod tests {
    use glam::DVec3;
    use laurus_physics::{Blowing, Wears};

    use super::{leans, pulls_toward};

    const WIRE: Wears = Wears {
        weighs: 0.3,
        stiff: 0.1,
        drag: 0.022,
        thick: 0.01,
        friction: 0.6,
        meets_itself: false,
        meets_cloths: false,
        meets_cables: false,
    };

    fn leant(apart: DVec3, wind: DVec3) -> DVec3 {
        let blowing = Blowing {
            velocity: wind,
            blown: DVec3::ZERO,
        };
        let pulled = pulls_toward(&blowing, DVec3::ZERO, &WIRE, 1.0);

        leans(Some(apart), pulled) * DVec3::NEG_Y
    }

    #[test]
    fn one_leans_with_a_wind_across_it_and_not_with_one_along_it_or_none() {
        let across = leant(DVec3::X * 40.0, DVec3::Z * 10.0);
        let along = leant(DVec3::X * 40.0, DVec3::X * 10.0);
        let still = leant(DVec3::X * 40.0, DVec3::ZERO);

        assert!(across.z > 0.2 && across.z < 0.7, "{across}");
        assert!(across.x.abs() < 1e-9);
        assert!(along.distance(DVec3::NEG_Y) < 1e-9);
        assert_eq!(still, DVec3::NEG_Y);
    }

    #[test]
    fn one_held_by_both_ends_above_one_another_is_turned_by_no_wind() {
        assert_eq!(leant(DVec3::Y * 5.0, DVec3::Z * 10.0), DVec3::NEG_Y);
    }

    #[test]
    fn gusts_turn_it_little_by_little_as_the_air_goes_by() {
        let turned = |seconds: f64| {
            let blowing = Blowing {
                velocity: DVec3::Z * 12.0,
                blown: DVec3::Z * 12.0 * seconds,
            };
            let pulled = pulls_toward(&blowing, DVec3::ZERO, &WIRE, 1.5);

            leans(Some(DVec3::X), pulled) * DVec3::NEG_Y
        };
        let all: Vec<f64> = (0..600)
            .map(|frame| turned(f64::from(frame) / 60.0).z)
            .collect();
        let [least, most] = all
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[least, most], z| {
                [least.min(*z), most.max(*z)]
            });
        let fastest = all
            .windows(2)
            .map(|two| (two[1] - two[0]).abs())
            .fold(0.0, f64::max);

        assert!(most - least > 0.05, "{least} to {most}");
        assert!(fastest < 0.02, "{fastest}");
    }
}
