mod echoes;
mod openings;

use glam::DVec3;
use laurus_audio::Bands;
use laurus_physics::{Hearing, Stopped};

pub use self::{
    echoes::{Face, faces_around, mirrored},
    openings::{Reached, reached},
};

pub const SHORT_OF_THE_EARS: f64 = 0.6;
const BANDS_HEARD_AT: [f64; 3] = [250.0, 1000.0, 4000.0];
const SOUND_GOES: f64 = 343.0;
const PAST_A_FACE: f64 = 1e-3;
const ROOM_RAYS: usize = 64;
const BOUNCES: usize = 3;
const ROOM_REACHES: f64 = 200.0;
const SABINE: f64 = 0.161;
const SIDE_OF_A_ROOM_BY_ITS_FREE_PATH: f64 = 1.5;
const CRITICAL_DISTANCE: f64 = 0.057;
const LONGEST_RING: f32 = 8.0;
const SHARE_THAT_GETS_OUT_UNDER_AN_OPEN_SKY: f64 = 0.95;
const ALL_BUT_ABSORBED: f64 = 1e-4;
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub rings_for: Bands,
    pub sent: f32,
    pub open: f32,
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

fn sphere(turn: u64) -> impl Iterator<Item = DVec3> {
    let turned = GOLDEN_ANGLE * turn as f64;

    (0..ROOM_RAYS).map(move |ray| {
        let up = 1.0 - 2.0 * (ray as f64 + 0.5) / ROOM_RAYS as f64;
        let round = (1.0 - up * up).max(0.0).sqrt();
        let angle = GOLDEN_ANGLE * ray as f64 + turned;

        DVec3::new(round * angle.cos(), up, round * angle.sin())
    })
}

fn gathered(hearing: &Hearing<'_>, ears: DVec3, turn: u64) -> Gathered {
    let mut gathered = Gathered::default();

    for mut toward in sphere(turn) {
        let mut from = ears + toward * SHORT_OF_THE_EARS;

        for _ in 0..BOUNCES {
            let Some(Stopped { met, sounds, .. }) = hearing.first_met(from, toward, ROOM_REACHES)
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

pub fn room(hearing: &Hearing<'_>, ears: DVec3, turn: u64) -> Room {
    let gathered = gathered(hearing, ears, turn);

    if gathered.met == 0 {
        return Room {
            rings_for: Bands::SHUT,
            sent: 0.0,
            open: 1.0,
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
        rings_for: rings,
        sent,
        open: ((escaped / ROOM_RAYS as f64 / SHARE_THAT_GETS_OUT_UNDER_AN_OPEN_SKY) as f32)
            .min(1.0),
    }
}

#[cfg(test)]
mod tests;
