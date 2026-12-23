use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};
use laurus_core::Hold;

use super::{Built, Jointed, Morphed, Swings};

const RADIUS: f32 = 0.5;
const CENTRE: Vec3 = Vec3::new(0.0, 0.85, 0.0);
const NECK_ENDS: f32 = 0.45;
const ROUND_THE_NECK: f32 = 0.16;
const ROWS: u32 = 96;
const SIDES: u32 = 128;
const STEP_ASIDE: f32 = 1e-3;

const KEYS_A_SECOND: f32 = 10.0;
const SECONDS_OF_A_MOOD: f32 = 4.0;
const SECONDS_OF_A_NOD: f32 = 1.5;
const NODS: f32 = 0.45;

const MOODS: usize = 5;
pub const MORPHS: [&str; 10] = [
    "smile", "frown", "gape", "blink", "puff", "aa", "ih", "ou", "ee", "oh",
];

const VOWELS: [Lips; MORPHS.len() - MOODS] = [
    Lips {
        open: 0.95,
        wide: 0.0,
        round: 0.0,
    },
    Lips {
        open: 0.25,
        wide: 1.0,
        round: 0.0,
    },
    Lips {
        open: 0.2,
        wide: 0.0,
        round: 1.0,
    },
    Lips {
        open: 0.55,
        wide: 0.7,
        round: 0.0,
    },
    Lips {
        open: 0.7,
        wide: 0.0,
        round: 0.7,
    },
];

const HALF_A_MOUTH: f32 = 0.42;
const WIDER_BY: f32 = 0.2;
const NARROWER_BY: f32 = 0.55;
const LIPS_COME_FORWARD_BY: f32 = 0.09;

#[derive(Clone, Copy, Default)]
struct Mien([f32; MORPHS.len()]);

#[derive(Clone, Copy, Default)]
struct Lips {
    open: f32,
    wide: f32,
    round: f32,
}

impl Mien {
    fn moods(moods: [f32; MOODS]) -> Self {
        let mut all = [0.0; MORPHS.len()];

        all[..MOODS].copy_from_slice(&moods);

        Self(all)
    }

    fn lips(self) -> Lips {
        let [_, _, gapes, _, _, said @ ..] = self.0;
        let gaping = Lips {
            open: gapes,
            ..Lips::default()
        };

        said.iter()
            .zip(VOWELS)
            .fold(gaping, |lips, (says, vowel)| Lips {
                open: lips.open + says * vowel.open,
                wide: lips.wide + says * vowel.wide,
                round: lips.round + says * vowel.round,
            })
    }
}

fn hump(at: Vec2, middle: Vec2, wide: Vec2) -> f32 {
    (-((at - middle) / wide).length_squared()).exp()
}

fn both_sides(at: Vec2, middle: Vec2, wide: Vec2) -> f32 {
    hump(Vec2::new(at.x.abs(), at.y), middle, wide)
}

fn at_face(towards: Vec3, mien: Mien) -> Vec3 {
    let [smiles, frowns, _, blinks, puffs, ..] = mien.0;
    let Lips { open, wide, round } = mien.lips();
    let at = Vec2::new(towards.x, towards.y);
    let in_front = (towards.z * 4.0).clamp(0.0, 1.0);

    let corners_up = (smiles - frowns) * at.x * at.x * 1.6;
    let half = HALF_A_MOUTH * (1.0 + WIDER_BY * wide - NARROWER_BY * round);
    let across_the_mouth = (1.0 - (at.x / half).powi(2)).clamp(0.0, 1.0);
    let from_the_lips = at.y + 0.36 - corners_up;
    let lips = hump(
        Vec2::new(0.0, from_the_lips),
        Vec2::ZERO,
        Vec2::new(1.0, 0.05 + 0.1 * open),
    );

    let forward = hump(
        Vec2::new(at.x, from_the_lips),
        Vec2::ZERO,
        Vec2::new(half * 1.1, 0.2),
    ) * round
        * LIPS_COME_FORWARD_BY;

    let mouth = -across_the_mouth * lips * (0.05 + 0.13 * open + 0.1 * round);

    let nose = hump(at, Vec2::new(0.0, -0.05), Vec2::new(0.09, 0.16)) * 0.12;
    let sockets = -both_sides(at, Vec2::new(0.34, 0.2), Vec2::new(0.16, 0.13)) * 0.07;
    let eyes = both_sides(
        at,
        Vec2::new(0.34, 0.2),
        Vec2::new(0.1, 0.1 - 0.07 * blinks),
    ) * 0.09
        * (1.0 - 0.5 * blinks);
    let brows = both_sides(
        at,
        Vec2::new(0.32, 0.42 - 0.08 * frowns),
        Vec2::new(0.2, 0.05),
    ) * 0.035;
    let cheeks = both_sides(at, Vec2::new(0.5, -0.25), Vec2::splat(0.24))
        * (0.02 + 0.16 * puffs + 0.05 * smiles);

    let out = RADIUS + in_front * (mouth + forward + nose + sockets + eyes + brows + cheeks);
    let chin = Vec3::NEG_Y * open * 0.07 * in_front * (-(at.y + 0.3) * 3.0).clamp(0.0, 1.0);

    CENTRE + towards * out + chin
}

fn of_the_head(towards: Vec3, mien: Mien) -> [Vec3; 2] {
    let aside = towards.any_orthonormal_vector();
    let up = towards.cross(aside);

    let beside = |step: Vec3| at_face((towards + step * STEP_ASIDE).normalize(), mien);
    let along = beside(aside) - beside(-aside);
    let above = beside(up) - beside(-up);

    [
        at_face(towards, mien),
        along.cross(above).normalize_or(towards),
    ]
}

fn towards(row: u32, side: u32) -> Vec3 {
    let (aside, up) = (row as f32 / ROWS as f32 * PI).sin_cos();
    let (x, z) = (side as f32 / SIDES as f32 * TAU + PI).sin_cos();

    Vec3::new(x * aside, up, z * aside)
}

pub fn built() -> Built {
    let mut built = Built::default();
    let head = || (0..=ROWS).flat_map(|row| (0..=SIDES).map(move |side| (row, side)));

    for (row, side) in head() {
        let [place, normal] = of_the_head(towards(row, side), Mien::default());
        let within = Vec2::new(
            side as f32 / SIDES as f32 * 3.0,
            row as f32 / ROWS as f32 * 1.5,
        );

        built.corner(place, normal, within);
        built.holds.push(Hold {
            joints: [1, 0, 0, 0],
            ..Hold::FIRST
        });
    }

    let across = SIDES + 1;

    for row in 0..ROWS {
        for side in 0..SIDES {
            let corner = row * across + side;

            if row > 0 {
                built
                    .indices
                    .extend([corner, corner + across + 1, corner + 1]);
            }

            if row + 1 < ROWS {
                built
                    .indices
                    .extend([corner, corner + across, corner + across + 1]);
            }
        }
    }

    built.morphs = (0..MORPHS.len())
        .map(|number| {
            let mut mien = Mien::default();

            mien.0[number] = 1.0;

            let mut morphed = Morphed::default();

            for (row, side) in head() {
                let towards = towards(row, side);
                let [place, normal] = of_the_head(towards, mien);
                let [rest, rest_normal] = of_the_head(towards, Mien::default());

                morphed.places.push(place - rest);
                morphed.normals.push(normal - rest_normal);
            }

            morphed
        })
        .collect();

    neck(&mut built);
    built
}

fn neck(built: &mut Built) {
    let first = built.places.len() as u32;

    for up in 0..=1 {
        let height = up as f32 * NECK_ENDS;

        for side in 0..=SIDES {
            let around = side as f32 / SIDES as f32;
            let (x, z) = (around * TAU).sin_cos();

            let out = Vec3::new(x, 0.0, z);

            built.corner(
                out * ROUND_THE_NECK + Vec3::Y * height,
                out,
                Vec2::new(around, NECK_ENDS - height),
            );
            built
                .holds
                .push(Hold::strongest([(0, 1.0 - up as f32), (1, up as f32)]));
        }
    }

    let across = SIDES + 1;

    for side in 0..SIDES {
        let corner = first + side;

        built.quad([corner, corner + 1, corner + across + 1, corner + across]);
    }

    for morphed in &mut built.morphs {
        morphed.places.resize(built.places.len(), Vec3::ZERO);
        morphed.normals.resize(built.places.len(), Vec3::ZERO);
    }
}

fn moment(seconds: f32, weights: impl Fn(f32) -> Mien, nods: impl Fn(f32) -> f32) -> Swings {
    let keys = (seconds * KEYS_A_SECOND) as u32;
    let shares: Vec<f32> = (0..=keys).map(|key| key as f32 / keys as f32).collect();

    Swings {
        name: "",
        seconds: shares.iter().map(|share| share * seconds).collect(),
        turns: vec![
            vec![Quat::IDENTITY; shares.len()],
            shares
                .iter()
                .map(|share| Quat::from_rotation_x(nods(*share)))
                .collect(),
        ],
        places: None,
        weights: shares.iter().flat_map(|share| weights(*share).0).collect(),
    }
}

pub fn jointed() -> Jointed {
    let once = |share: f32, from: f32, to: f32| {
        let within = ((share - from) / (to - from)).clamp(0.0, 1.0);

        (within * PI).sin().powi(2)
    };

    Jointed {
        names: ["neck", "head"].map(str::to_owned).to_vec(),
        under: vec![None, Some(0)],
        stand: vec![Vec3::ZERO, Vec3::Y * NECK_ENDS],
        clips: vec![
            Swings {
                name: "moods",
                ..moment(
                    SECONDS_OF_A_MOOD,
                    |share| {
                        Mien::moods([
                            once(share, 0.0, 0.4),
                            once(share, 0.35, 0.65),
                            once(share, 0.6, 0.85),
                            once(share, 0.45, 0.55) + once(share, 0.9, 1.0),
                            once(share, 0.7, 1.0),
                        ])
                    },
                    |_| 0.0,
                )
            },
            Swings {
                name: "nod",
                weights: Vec::new(),
                ..moment(
                    SECONDS_OF_A_NOD,
                    |_| Mien::default(),
                    |share| (share * PI).sin().powi(2) * NODS,
                )
            },
        ],
    }
}
