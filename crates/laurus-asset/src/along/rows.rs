use std::ops::Range;

use glam::{DMat3, DQuat, DVec3};

use crate::along::{
    runs::{Joined, runs_of, whole_units},
    track::{Station, Track},
};

pub const MOST_IN_A_ROW: usize = 1 << 16;
const FEWEST_BETWEEN_WHERE_THEY_START_AGAIN: u32 = 4;
const LEAST_SIZE: f64 = 0.01;
const FARTHEST_LOOKED_AHEAD: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stands {
    Along,
    First,
    Last,
    AtAPoint,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    pub every: f64,
    pub aside: f64,
    pub above: f64,
    pub turned: f64,
    pub upright: bool,
    pub turned_unevenly: f64,
    pub sized_unevenly: f64,
    pub number: u32,
    pub at_each_point: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub at: DVec3,
    pub turned: DQuat,
    pub size: f64,
    pub stands: Stands,
}

fn mixed(mut bits: u64) -> u64 {
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

    bits ^ (bits >> 31)
}

fn by_chance(seed: [u64; 4]) -> f64 {
    let bits = seed.into_iter().fold(0x9e37_79b9_7f4a_7c15, |bits, part| {
        mixed(bits ^ part).wrapping_add(part)
    });

    (mixed(bits) >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0
}

impl Spacing {
    fn stood(
        &self,
        station: &Station,
        ground: &impl Fn(DVec3) -> Option<DVec3>,
        (stands, seed): (Stands, [u64; 2]),
    ) -> Stood {
        let heads = station
            .leads
            .with_y(0.0)
            .try_normalize()
            .unwrap_or(station.side.cross(DVec3::Y).normalize_or(DVec3::X));
        let aside = station.side * self.aside;
        let asked = station.at + aside;

        let found = ground(asked);
        let at = found.unwrap_or(asked) + DVec3::Y * self.above;

        let leads = if self.upright {
            heads
        } else if found.is_some() {
            let ahead = FARTHEST_LOOKED_AHEAD.min(self.every / 2.0);
            let [behind, before] =
                [-ahead, ahead].map(|by| ground(asked + heads * by).map(|at| at - asked));

            behind
                .zip(before)
                .and_then(|(behind, before)| (before - behind).try_normalize())
                .unwrap_or(heads)
        } else {
            station.leads
        };
        let up = if self.upright || found.is_some() {
            DVec3::Y
        } else {
            station.up
        };

        let side = leads.cross(up).normalize_or(station.side);
        let up = side.cross(leads).normalize_or(DVec3::Y);

        let is_rolled_already = !self.upright && found.is_none();
        let rolls = if is_rolled_already {
            DQuat::IDENTITY
        } else {
            DQuat::from_axis_angle(leads, station.rolled)
        };

        let [turns, sizes] =
            [0, 1].map(|of| by_chance([u64::from(self.number), seed[0], seed[1], of]));
        let about_itself = DQuat::from_rotation_y(-(self.turned + turns * self.turned_unevenly));

        let along = DQuat::from_mat3(&DMat3::from_cols(leads, up, side));

        Stood {
            at,
            turned: (rolls * along * about_itself).normalize(),
            size: (1.0 + sizes * self.sized_unevenly).max(LEAST_SIZE),
            stands,
        }
    }
}

pub fn ends_along(
    track: &Track,
    spacing: &Spacing,
    ground: impl Fn(DVec3) -> Option<DVec3>,
) -> Vec<Stood> {
    if track.closes {
        return Vec::new();
    }

    [(0.0, Stands::First, 0), (track.metres(), Stands::Last, 1)]
        .into_iter()
        .map(|(gone, stands, seed)| spacing.stood(&track.at(gone), &ground, (stands, [seed, 0])))
        .collect()
}

pub fn row_along(
    track: &Track,
    spacing: &Spacing,
    ground: impl Fn(DVec3) -> Option<DVec3>,
) -> Vec<Stood> {
    let lengths = track.metres_of_each_stretch();
    let stretches: Vec<Range<usize>> = track.stretches().collect();

    let every = spacing
        .every
        .max(track.metres() / (MOST_IN_A_ROW - lengths.len() * 2) as f64);
    let joined = if spacing.at_each_point {
        Joined::Never
    } else {
        Joined::UntilThereAre(FEWEST_BETWEEN_WHERE_THEY_START_AGAIN)
    };

    let mut row = Vec::new();

    let mut stands = |station: &Station, stands: Stands, seed: [u64; 2]| {
        row.push(spacing.stood(station, &ground, (stands, seed)));
    };
    let at_a_point = |otherwise: Stands| {
        if spacing.at_each_point {
            Stands::AtAPoint
        } else {
            otherwise
        }
    };

    for run in runs_of(&lengths, every, joined) {
        let from = track.stations[stretches[run.start].start].gone;
        let metres: f64 = lengths[run.clone()].iter().sum();
        let count = whole_units(metres, every);

        for nth in 0..count as u64 {
            let station = track.at(from + metres * nth as f64 / count);

            let what = match (run.start, nth) {
                (0, 0) if !track.closes => Stands::First,
                (_, 0) => at_a_point(Stands::Along),
                _ => Stands::Along,
            };

            stands(&station, what, [run.start as u64, nth]);
        }
    }

    if !track.closes {
        stands(
            &track.at(track.metres()),
            Stands::Last,
            [lengths.len() as u64, 0],
        );
    }

    row
}
