use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};
use laurus_core::Hold;

use super::{Built, Jointed, Swings};

const TALL: f32 = 2.0;
const ROUND_THE_FOOT: f32 = 0.12;
const ROUND_THE_TIP: f32 = 0.04;
const ROWS: u32 = 32;
const SIDES: u32 = 20;
const JOINTS: usize = 4;
const BETWEEN_JOINTS: f32 = TALL / JOINTS as f32;

const KEYS_A_SECOND: f32 = 8.0;
const SECONDS_OF_A_SWAY: f32 = 4.0;
const SECONDS_OF_A_BOW: f32 = 2.0;
const SWAYS_ASIDE: f32 = 0.11;
const SWAYS_ALONG: f32 = 0.05;
const BOWS: f32 = 0.5;

fn held_at(height: f32) -> Hold {
    let along = (height / BETWEEN_JOINTS - 0.5).clamp(0.0, (JOINTS - 1) as f32);
    let under = along.floor();

    let share = along - under;

    Hold::strongest([(under as u16, 1.0 - share), (under as u16 + 1, share)])
}

pub fn built() -> Built {
    let mut built = Built::default();
    let round = |height: f32| ROUND_THE_FOOT + (ROUND_THE_TIP - ROUND_THE_FOOT) * height / TALL;
    let leans = (ROUND_THE_FOOT - ROUND_THE_TIP) / TALL;

    for row in 0..=ROWS {
        let height = TALL * row as f32 / ROWS as f32;

        for side in 0..=SIDES {
            let around = side as f32 / SIDES as f32;
            let (x, z) = (around * TAU).sin_cos();

            built.corner(
                Vec3::new(x * round(height), height, z * round(height)),
                Vec3::new(x, leans, z).normalize(),
                Vec2::new(around, TALL - height),
            );
            built.holds.push(held_at(height));
        }
    }

    let across = SIDES + 1;

    for row in 0..ROWS {
        for side in 0..SIDES {
            let corner = row * across + side;

            built.quad([corner, corner + 1, corner + across + 1, corner + across]);
        }
    }

    let middle = built.corner(Vec3::Y * TALL, Vec3::Y, Vec2::splat(0.5));

    built.holds.push(held_at(TALL));

    for side in 0..=SIDES {
        let (x, z) = (side as f32 / SIDES as f32 * TAU).sin_cos();

        built.corner(
            Vec3::new(x * ROUND_THE_TIP, TALL, z * ROUND_THE_TIP),
            Vec3::Y,
            Vec2::new(x, z) * 0.5 + 0.5,
        );
        built.holds.push(held_at(TALL));
    }

    for side in 0..SIDES {
        built
            .indices
            .extend([middle, middle + 1 + side, middle + 2 + side]);
    }

    built
}

fn swinging(name: &'static str, seconds: f32, turn: impl Fn(f32, usize) -> Quat) -> Swings {
    let keys = (seconds * KEYS_A_SECOND) as u32;
    let shares: Vec<f32> = (0..=keys).map(|key| key as f32 / keys as f32).collect();

    Swings {
        name,
        seconds: shares.iter().map(|share| share * seconds).collect(),
        turns: (0..JOINTS)
            .map(|joint| shares.iter().map(|share| turn(*share, joint)).collect())
            .collect(),
        places: None,
        weights: Vec::new(),
    }
}

pub fn jointed() -> Jointed {
    Jointed {
        names: (1..=JOINTS).map(|joint| format!("joint {joint}")).collect(),
        under: (0..JOINTS).map(|joint| joint.checked_sub(1)).collect(),
        stand: (0..JOINTS)
            .map(|joint| Vec3::Y * joint as f32 * BETWEEN_JOINTS)
            .collect(),
        clips: vec![
            swinging("sway", SECONDS_OF_A_SWAY, |share, joint| {
                let behind = joint as f32 * 0.4;
                let grows = (joint + 1) as f32 / JOINTS as f32;

                let aside = ((share * TAU - behind).sin() + behind.sin()) * SWAYS_ASIDE * grows;
                let along = (share * 2.0 * TAU).sin() * SWAYS_ALONG * grows;

                Quat::from_rotation_z(-aside) * Quat::from_rotation_x(along)
            }),
            swinging("bow", SECONDS_OF_A_BOW, |share, _| {
                Quat::from_rotation_x((share * PI).sin().powi(2) * BOWS)
            }),
        ],
    }
}
