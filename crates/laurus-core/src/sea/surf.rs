use std::{array, f64::consts::TAU};

use glam::{DVec2, DVec3, Vec2};

use super::{
    Lifted, PULLS_DOWN, Sea, TRAINS,
    shore::{Shoals, Shored, goes_as_fast_as},
    smoothly, trains_that_lift,
};

pub const MOST_ROLLERS: usize = 6;

const SHORTEST: f64 = 2.6;
const LONGER_BY: f64 = 1.7;
const FEELS_THE_GROUND_FROM: f64 = 1.5;
const FEELS_IT_WHOLLY_FROM: f64 = 0.5;
const HIGHEST_FOR_ITS_DEPTH: f64 = 0.39;
const RUNS_UP_BY: f64 = 0.3;
const RUNS_UP_AT_MOST: f64 = 0.15;
const LEAST_HIGH: f64 = 1e-4;
const HEAPS_UP_AT_MOST: f64 = 1.6;
const SHARE_TO_LEEWARD: f64 = 0.25;
const LEEWARD_BELOW: f64 = -0.5;
const WINDWARD_FROM: f64 = 0.7;
const SHALLOWEST_THAT_FLOWS: f64 = 0.25;
const GUSTS_COME_ROUND_AFTER: f64 = 48.0;
const PEAKS: [f64; 2] = [0.15, 0.3];
const PEAKS_OVER: [f64; 2] = [0.2, 1.0];
const TOPPLES: f64 = 0.45;
const TOPPLES_OVER: [f64; 2] = [0.6, 1.4];
const BENDS: [(DVec2, f64, f64); 2] = [
    (DVec2::new(0.131, 0.107), 1.1, 2.1),
    (DVec2::new(-0.223, 0.291), 0.6, 4.3),
];
const GUSTS: (DVec2, f64) = (DVec2::new(0.083, -0.157), 0.25);

pub type Rolling = [[f32; 4]; MOST_ROLLERS];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Roller {
    high: f64,
    turned: f64,
    turns_a_second: f64,
    a_metre: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surf {
    rollers: [Roller; MOST_ROLLERS],
    windward: DVec2,
    gusts: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Ashore<'a> {
    pub shore: &'a dyn Shoals,
    pub middle: DVec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Over<'a> {
    pub strength: f64,
    pub ashore: Option<Ashore<'a>>,
}

fn metres_of(roller: usize) -> f64 {
    SHORTEST * LONGER_BY.powi(roller as i32)
}

pub fn open_at(a_metre: f64, deep: f64) -> f64 {
    smoothly(
        FEELS_IT_WHOLLY_FROM,
        FEELS_THE_GROUND_FROM,
        a_metre * deep.max(0.0),
    )
}

impl Over<'_> {
    pub const fn open(strength: f64) -> Self {
        Self {
            strength,
            ashore: None,
        }
    }
}

impl Roller {
    fn numbered(number: usize, high: f64, seconds: f64) -> Self {
        let a_metre = TAU / metres_of(number);
        let turns_a_second = (PULLS_DOWN * a_metre).sqrt();

        Self {
            high,
            turned: (turns_a_second * seconds).rem_euclid(TAU),
            turns_a_second,
            a_metre,
        }
    }
}

impl Sea {
    fn high_of_the_rollers(&self) -> [f64; MOST_ROLLERS] {
        let mut holds = [0.0; MOST_ROLLERS];

        for (train, leans) in TRAINS.iter().zip(&self.leans).take(trains_that_lift()) {
            let radius = f64::from(*leans) * train.metres / TAU * train.lifts;
            let among = ((train.metres / SHORTEST).ln() / LONGER_BY.ln())
                .clamp(0.0, (MOST_ROLLERS - 1) as f64);
            let first = among.floor() as usize;
            let share = among - among.floor();

            holds[first] += radius * radius * (1.0 - share);
            holds[(first + 1).min(MOST_ROLLERS - 1)] += radius * radius * share;
        }

        let whole: f64 = holds.iter().sum();
        let sharpened: f64 = holds.iter().map(|holds| holds * holds).sum();

        if sharpened <= 0.0 {
            return [0.0; MOST_ROLLERS];
        }

        holds.map(|holds| (holds * holds / sharpened * whole).sqrt())
    }

    pub fn surf_at(&self, seconds: f64) -> Surf {
        let high = self.high_of_the_rollers();

        Surf {
            rollers: array::from_fn(|number| Roller::numbered(number, high[number], seconds)),
            windward: self.toward.as_dvec2(),
            gusts: (seconds / GUSTS_COME_ROUND_AFTER).fract() * TAU,
        }
    }
}

impl Surf {
    pub fn highest(&self) -> f64 {
        self.rollers
            .iter()
            .map(|roller| roller.high * HEAPS_UP_AT_MOST)
            .sum()
    }

    pub fn rolling(&self) -> Rolling {
        self.rollers.map(|roller| {
            [
                roller.high as f32,
                roller.turned as f32,
                roller.turns_a_second as f32,
                roller.a_metre as f32,
            ]
        })
    }

    pub fn blows(&self) -> [f32; 3] {
        let Vec2 { x, y } = self.windward.as_vec2();

        [x, y, self.gusts as f32]
    }

    pub(super) fn lifted(
        &self,
        from_the_middle: DVec2,
        under: f64,
        shored: &Shored,
        strength: f64,
    ) -> Lifted {
        let deep = f64::from(shored.deep);
        let shallow = deep.max(0.0);
        let leans = DVec2::new(f64::from(shored.leans[0]), f64::from(shored.leans[1]));
        let goes = f64::from(goes_as_fast_as(shored.deep));
        let shoreward = (-leans).normalize_or_zero();

        let arrives = (leans.length() * goes).min(1.0);
        let sheltered = SHARE_TO_LEEWARD
            + (1.0 - SHARE_TO_LEEWARD)
                * smoothly(LEEWARD_BELOW, WINDWARD_FROM, shoreward.dot(self.windward));
        let (gusts, by) = GUSTS;

        let gust = 1.0 - by + by * (gusts.dot(from_the_middle) + self.gusts).sin();
        let shares = arrives * sheltered * gust * strength;

        let high = self.rollers.map(|roller| {
            let open = open_at(roller.a_metre, shallow);
            let heaps = (roller.a_metre * shallow)
                .max(1e-3)
                .powf(-0.25)
                .clamp(1.0, HEAPS_UP_AT_MOST);

            roller.high * shares * heaps * (1.0 - open * open).sqrt()
        });
        let together = high.iter().map(|high| high * high).sum::<f64>().sqrt();
        let holds = HIGHEST_FOR_ITS_DEPTH * shallow
            + (RUNS_UP_BY * together).min(RUNS_UP_AT_MOST)
            + LEAST_HIGH;

        let steep = together / holds;
        let kept = (1.0 + steep.powi(4)).powf(-0.25);
        let peaks = PEAKS[0] + PEAKS[1] * smoothly(PEAKS_OVER[0], PEAKS_OVER[1], steep);
        let topples = TOPPLES * smoothly(TOPPLES_OVER[0], TOPPLES_OVER[1], steep);
        let mut lifted = Lifted::default();

        for (number, (roller, high)) in self.rollers.iter().zip(high).enumerate() {
            let radius = high * kept;

            if radius <= 0.0 {
                continue;
            }

            let mut turned = roller.turned + roller.turns_a_second * f64::from(shored.arrives);
            let mut turns = leans * roller.turns_a_second;

            for (bends, by, apart) in BENDS {
                let at = bends.dot(from_the_middle) + apart * number as f64;

                turned += by * at.sin();
                turns += bends * (by * at.cos());
            }

            let (sine, cosine) = turned.sin_cos();

            let (warped_sine, warped_cosine) =
                (turned + peaks * sine + topples * (cosine - 1.0)).sin_cos();

            let falls = -warped_sine * (1.0 + peaks * cosine - topples * sine);
            let height = radius * (warped_cosine + 0.5 * peaks);
            let felt = (-under.max(0.0) * roller.a_metre).exp();
            let along = (height * goes / deep.max(SHALLOWEST_THAT_FLOWS)).clamp(-goes, goes);

            lifted.height += height;
            lifted.slope += turns * (radius * falls * felt);
            lifted.velocity += DVec3::new(
                shoreward.x * along * felt,
                radius * falls * roller.turns_a_second * felt,
                shoreward.y * along * felt,
            );
        }

        lifted
    }
}
