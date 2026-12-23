use std::{array, f64::consts::TAU, sync::LazyLock};

use glam::{DVec2, DVec3, Vec2};

pub mod coast;
pub mod shore;
pub mod surf;
pub mod wake;

use surf::{Over, Surf, open_at};

pub const MOST_TRAINS: usize = 128;

const SHORTEST: f64 = 0.03;
const LONGEST: f64 = 64.0;
const LIFTS_FROM: f64 = 1.0;
const LIFTS_WHOLLY_FROM: f64 = 2.0;
const TURNS_BETWEEN_TWO: f64 = 0.618_033_988_749_894_9;
const STRAYS_BY: f64 = 0.7;
const BEGINS_ELSEWHERE_BY: f64 = 0.754_877_666_246_692_8;
const PULLS_DOWN: f64 = 9.81;
const TENSION_OVER_DENSITY: f64 = 7.4e-5;
const LONGEST_AT_A_METRE_A_SECOND: f32 = 0.3;
const STEEPNESS_OF_A_BREATH: f32 = 0.003;
const STEEPNESS_A_METRE_A_SECOND: f32 = 0.005_12;
const STRONGEST: f32 = 25.0;
const HELD_TO_THE_WIND: i32 = 3;
const CARRIES_THE_SHORTER_BY: f64 = 2.0;

pub type Phased = [[f32; 4]; MOST_TRAINS];

struct Train {
    a_metre: DVec2,
    toward: DVec2,
    metres: f64,
    turns_a_second: f64,
    begins: f64,
    lifts: f64,
}

static TRAINS: LazyLock<[Train; MOST_TRAINS]> = LazyLock::new(|| array::from_fn(Train::numbered));
static LIFTING: LazyLock<usize> =
    LazyLock::new(|| TRAINS.iter().take_while(|train| train.lifts > 0.0).count());

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sea {
    leans: [f32; MOST_TRAINS],
    toward: Vec2,
}

#[derive(Clone, Debug)]
pub struct SeaNow {
    of: Sea,
    turned: [f64; MOST_TRAINS],
    surf: Surf,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lifted {
    pub height: f64,
    pub slope: DVec2,
    pub velocity: DVec3,
}

pub fn smoothly(from: f64, to: f64, at: f64) -> f64 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

pub fn trains_that_lift() -> usize {
    *LIFTING
}

impl Train {
    fn numbered(number: usize) -> Self {
        let turned = number as f64 * TURNS_BETWEEN_TWO;
        let strays = (turned * 7.0).fract() * STRAYS_BY;
        let part = (number as f64 + strays) / MOST_TRAINS as f64;
        let metres = LONGEST * (SHORTEST / LONGEST).powf(part);
        let toward = DVec2::from_angle(turned.fract() * TAU);
        let a_metre = TAU / metres;

        Self {
            a_metre: toward * a_metre,
            toward,
            metres,
            turns_a_second: (PULLS_DOWN * a_metre + TENSION_OVER_DENSITY * a_metre.powi(3)).sqrt(),
            begins: ((number * number) as f64 * BEGINS_ELSEWHERE_BY).fract() * TAU,
            lifts: smoothly(LIFTS_FROM, LIFTS_WHOLLY_FROM, metres),
        }
    }

    fn turned_by(&self, seconds: f64) -> f64 {
        self.turns_a_second * seconds - self.begins
    }

    fn share_in(&self, toward: Vec2, metres_a_second: f32) -> f32 {
        let along = self.toward.as_vec2().dot(toward).clamp(-1.0, 1.0);
        let held = (0.5 + 0.5 * along).powi(HELD_TO_THE_WIND);
        let longest = LONGEST_AT_A_METRE_A_SECOND * metres_a_second.powi(2);
        let grown = (longest / self.metres as f32).powi(4);

        held * (grown / (1.0 + grown))
    }
}

fn steepness_at(metres_a_second: f32) -> f32 {
    let speed = metres_a_second.clamp(0.0, STRONGEST);

    STEEPNESS_OF_A_BREATH * speed.min(1.0) + STEEPNESS_A_METRE_A_SECOND * speed
}

impl Sea {
    pub const CALM: Self = Self {
        leans: [0.0; MOST_TRAINS],
        toward: Vec2::ZERO,
    };

    pub fn raised_by(toward: Vec2, metres_a_second: f32) -> Self {
        if metres_a_second.is_nan() || metres_a_second <= 0.0 {
            return Self::CALM;
        }

        let toward = toward.normalize_or_zero();
        let shares = TRAINS
            .each_ref()
            .map(|train| train.share_in(toward, metres_a_second));
        let whole = shares.iter().sum::<f32>().max(f32::MIN_POSITIVE);
        let steepness = steepness_at(metres_a_second);

        Self {
            leans: shares.map(|share| (2.0 * steepness * share / whole).sqrt()),
            toward,
        }
    }

    pub fn is_calm(&self) -> bool {
        *self == Self::CALM
    }

    pub fn highest(&self) -> f64 {
        TRAINS
            .iter()
            .zip(&self.leans)
            .take(trains_that_lift())
            .map(|(train, leans)| train.lifts * f64::from(*leans) * train.metres / TAU)
            .sum()
    }

    pub fn phased(&self, seconds: f64, seen_from: DVec2) -> Phased {
        array::from_fn(|number| {
            let train = &TRAINS[number];
            let reached = train.a_metre.dot(seen_from) - train.turned_by(seconds);

            [
                train.a_metre.x as f32,
                train.a_metre.y as f32,
                reached.rem_euclid(TAU) as f32,
                self.leans[number],
            ]
        })
    }

    pub fn at(self, seconds: f64) -> SeaNow {
        SeaNow {
            surf: self.surf_at(seconds),
            of: self,
            turned: array::from_fn(|number| TRAINS[number].turned_by(seconds).rem_euclid(TAU)),
        }
    }
}

impl SeaNow {
    pub fn is_calm(&self) -> bool {
        self.of.is_calm()
    }

    pub fn highest(&self) -> f64 {
        self.of.highest()
    }

    pub fn highest_at_a_shore(&self) -> f64 {
        self.highest() + self.surf.highest()
    }

    pub fn lifted(&self, place: DVec2, under: f64, over: &Over<'_>) -> Lifted {
        let ashore = over.ashore.map(|ashore| {
            let from_the_middle = place - ashore.middle;

            (from_the_middle, ashore.shore.shored_at(from_the_middle))
        });

        let mut lifted = ashore
            .map(|(from_the_middle, shored)| {
                self.surf
                    .lifted(from_the_middle, under, &shored, over.strength)
            })
            .unwrap_or_default();
        let deep = ashore.map(|(_, shored)| f64::from(shored.deep));
        let mut carried = DVec2::ZERO;

        for (number, train) in TRAINS.iter().enumerate().take(trains_that_lift()) {
            let open = deep.map_or(1.0, |deep| open_at(TAU / train.metres, deep));
            let leans = f64::from(self.of.leans[number]) * over.strength * open;

            if leans <= 0.0 {
                continue;
            }

            let radius = leans * train.metres / TAU;
            let (sine, cosine) =
                (train.a_metre.dot(place + carried) - self.turned[number]).sin_cos();

            carried += train.toward * (radius * CARRIES_THE_SHORTER_BY * sine);

            let lifts = radius * train.lifts;
            let felt = lifts * (-under.max(0.0) * TAU / train.metres).exp();
            let goes = felt * train.turns_a_second;
            let along = train.toward * (goes * sine);

            lifted.height += lifts * sine;
            lifted.slope += train.a_metre * (felt * cosine);
            lifted.velocity += DVec3::new(along.x, -goes * cosine, along.y);
        }

        lifted
    }
}

#[cfg(test)]
mod tests;
