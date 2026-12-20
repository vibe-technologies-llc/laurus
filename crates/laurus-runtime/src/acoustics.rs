use std::f64::consts::TAU;

use glam::DVec3;
use laurus_audio::{Bands, Bent, MOST_REFLECTIONS, Space, Wall};
use laurus_physics::{Past, Physics};

pub const SHORT_OF_THE_EARS: f64 = 0.6;
const MOST_CROSSED: usize = 4;
const PAST_A_FACE: f64 = 1e-3;
const ROUND_AN_EDGE_WITHIN: [f64; 4] = [1.0, 3.0, 6.0, 10.0];
const WAYS_ROUND: usize = 8;
const BANDS_HEARD_AT: [f64; 3] = [250.0, 1000.0, 4000.0];
const SOUND_GOES: f64 = 343.0;
const MOST_LOST_ROUND_AN_EDGE: f64 = 24.0;
const ROOM_RAYS: usize = 64;
const BOUNCES: usize = 3;
const ROOM_REACHES: f64 = 200.0;
const SABINE: f64 = 0.161;
const SIDE_OF_A_ROOM_BY_ITS_FREE_PATH: f64 = 1.5;
const CRITICAL_DISTANCE: f64 = 0.057;
const LONGEST_RING: f32 = 8.0;
const ALL_BUT_ABSORBED: f64 = 1e-4;
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;
const SIDES: [DVec3; MOST_REFLECTIONS] = [
    DVec3::X,
    DVec3::NEG_X,
    DVec3::Y,
    DVec3::NEG_Y,
    DVec3::Z,
    DVec3::NEG_Z,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub space: Space,
    pub sent: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Gathered {
    walked: f64,
    met: usize,
    escaped: usize,
    absorbed: [f64; 3],
}

fn bands(of: [f32; 3]) -> Bands {
    let [low, mid, high] = of;

    Bands { low, mid, high }
}

fn reflected(toward: DVec3, facing: DVec3) -> DVec3 {
    let facing = facing.normalize_or_zero();

    toward - 2.0 * toward.dot(facing) * facing
}

pub fn passes(physics: &Physics, from: DVec3, to: DVec3, past: Past<'_>) -> Bands {
    let reaches = from.distance(to) - SHORT_OF_THE_EARS;

    if reaches <= 0.0 {
        return Bands::OPEN;
    }

    physics
        .sounds_crossed(from, (to - from).as_vec3(), reaches, past, MOST_CROSSED)
        .into_iter()
        .fold(Bands::OPEN, |kept, (_, sounds)| {
            kept.times(bands(sounds.lets_through()))
        })
}

fn is_clear(physics: &Physics, from: DVec3, to: DVec3, short_by: f64, past: Past<'_>) -> bool {
    let reaches = from.distance(to) - short_by;

    reaches <= 0.0
        || physics
            .ray(from, (to - from).as_vec3(), reaches, past)
            .is_none()
}

fn kept_round(farther_by: f64) -> Bands {
    let kept = BANDS_HEARD_AT.map(|heard_at| {
        let fresnel = 2.0 * farther_by * heard_at / SOUND_GOES;
        let lost = (10.0 * (3.0 + 20.0 * fresnel).log10()).min(MOST_LOST_ROUND_AN_EDGE);

        10.0_f64.powf(-lost / 20.0) as f32
    });

    bands(kept)
}

pub fn bent(physics: &Physics, from: DVec3, ears: DVec3, past: Past<'_>) -> Option<Bent> {
    let way = ears - from;
    let straight = way.length();
    let toward = way.try_normalize()?;

    let (met, _) = physics.sounds_met(from, toward.as_vec3(), straight, past)?;
    let across = toward.any_orthonormal_vector();
    let up = toward.cross(across);

    ROUND_AN_EDGE_WITHIN.iter().find_map(|within| {
        (0..WAYS_ROUND)
            .map(|way_round| {
                let angle = TAU * way_round as f64 / WAYS_ROUND as f64;

                met.at + (across * angle.cos() + up * angle.sin()) * within
            })
            .filter(|round| {
                is_clear(physics, from, *round, 0.0, past)
                    && is_clear(physics, *round, ears, SHORT_OF_THE_EARS, Past::default())
            })
            .map(|round| {
                let farther_by = from.distance(round) + round.distance(ears) - straight;

                Bent {
                    round,
                    farther_by,
                    kept: kept_round(farther_by),
                }
            })
            .min_by(|one, other| one.farther_by.total_cmp(&other.farther_by))
    })
}

fn sphere(turn: u64) -> impl Iterator<Item = DVec3> {
    let turned = GOLDEN_ANGLE * turn as f64;

    (0..ROOM_RAYS).map(move |ray| {
        let up = 1.0 - 2.0 * (ray as f64 + 0.5) / ROOM_RAYS as f64;
        let round = (1.0 - up * up).max(0.0).sqrt();
        let angle = GOLDEN_ANGLE * ray as f64 + turned;

        DVec3::new(round * angle.cos(), up, round * angle.sin())
    })
}

fn gathered(physics: &Physics, ears: DVec3, turn: u64) -> Gathered {
    let mut gathered = Gathered::default();

    for mut toward in sphere(turn) {
        let mut from = ears + toward * SHORT_OF_THE_EARS;

        for _ in 0..BOUNCES {
            let Some((met, sounds)) =
                physics.sounds_met(from, toward.as_vec3(), ROOM_REACHES, Past::default())
            else {
                gathered.escaped += 1;
                break;
            };
            let facing = met.facing.as_dvec3();

            gathered.walked += met.distance;
            gathered.met += 1;

            for (absorbed, by) in gathered.absorbed.iter_mut().zip(sounds.absorbs()) {
                *absorbed += f64::from(by);
            }

            toward = reflected(toward, facing);
            from = met.at + toward * PAST_A_FACE;
        }
    }

    gathered
}

fn rings_for(free_path: f64, absorbed: f64) -> f32 {
    if absorbed >= 1.0 - ALL_BUT_ABSORBED {
        return 0.0;
    }

    let side_over_area = free_path / 4.0;

    ((SABINE * side_over_area / -(1.0 - absorbed).ln()) as f32).clamp(0.0, LONGEST_RING)
}

fn walls(physics: &Physics, ears: DVec3) -> [Option<Wall>; MOST_REFLECTIONS] {
    SIDES.map(|side| {
        physics
            .sounds_met(
                ears + side * SHORT_OF_THE_EARS,
                side.as_vec3(),
                ROOM_REACHES,
                Past::default(),
            )
            .map(|(met, sounds)| Wall {
                at: met.at,
                kept: sounds.reflects()[1],
            })
    })
}

pub fn room(physics: &Physics, ears: DVec3, turn: u64) -> Room {
    let gathered = gathered(physics, ears, turn);
    let walls = walls(physics, ears);

    if gathered.met == 0 {
        return Room {
            space: Space {
                rings_for: Bands::SHUT,
                walls,
            },
            sent: 0.0,
        };
    }

    let free_path = gathered.walked / gathered.met as f64;
    let surfaces = (gathered.met + gathered.escaped) as f64;
    let escaped = gathered.escaped as f64;

    let absorbed = gathered
        .absorbed
        .map(|absorbed| (absorbed + escaped) / surfaces);
    let rings = bands(absorbed.map(|absorbed| rings_for(free_path, absorbed)));
    let volume = (SIDE_OF_A_ROOM_BY_ITS_FREE_PATH * free_path).powi(3);
    let enclosed = 1.0 - escaped / surfaces;

    let sent = if rings.mid > 0.0 {
        let critical = CRITICAL_DISTANCE * (volume / f64::from(rings.mid)).sqrt();

        (enclosed / critical.max(SHORT_OF_THE_EARS)) as f32
    } else {
        0.0
    };

    Room {
        space: Space {
            rings_for: rings,
            walls,
        },
        sent,
    }
}

#[cfg(test)]
mod tests;
