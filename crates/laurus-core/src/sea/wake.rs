use std::{
    array,
    f64::consts::{FRAC_PI_2, TAU},
    sync::LazyLock,
};

use glam::{DVec2, DVec4, Vec4};

use super::smoothly;

const PULLS_DOWN: f64 = 9.81;
const LOST_A_SECOND: f64 = 0.06;
const LOST_BY_SHORTNESS: f64 = 0.004;

const WAVELETS: usize = 160;
const SHORTEST_WAVELET: f64 = 4.8;
const SPREADS_BETWEEN_TWO_PLACES: f64 = 0.3;
const MOMENTS_BETWEEN_TWO: f64 = 0.35;
const PLACES: usize = 200;
const MOMENTS: usize = 180;
const FADES_FROM: f64 = 0.8;
const EARLIEST_BY_ITS_DISTANCE: f64 = 0.4;
const NEAR_BY: f64 = 3.0;
const LATEST_BY_ITS_DISTANCE: f64 = 3.9;
const LINGERS: f64 = 14.0;
const A_HAIR_FARTHER: f64 = 1.0 + 1e-9;

const FILLED_OF_A_HULL: f64 = 0.64;
const SPREAD_OF_A_HULL: f64 = 0.488;
const SPREAD_OF_A_ROUND_ONE: f64 = 0.408;
const PARTS_AT_MOST: usize = 3;
const SPREADS_BETWEEN_TWO_PARTS: f64 = 2.5;

pub const LONGEST_FELT: f64 = 20.0;
const GOES_FROM: f64 = 15.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wake {
    pub height: f64,
    pub slope: DVec2,
    pub rises: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    pub half: DVec2,
    pub right: DVec2,
    pub draught: f64,
    pub is_round: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Dent {
    aside: DVec2,
    spread: f64,
    cubic_metres: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pressing {
    dents: [Dent; PARTS_AT_MOST],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rung {
    aside: DVec2,
    spread: f64,
    turns: f64,
    late: f64,
    sinks: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ringing {
    dents: [Option<Rung>; PARTS_AT_MOST],
}

struct Answers {
    of_a_place: Vec<[Vec4; MOMENTS + 1]>,
}

static ANSWERS: LazyLock<Answers> = LazyLock::new(Answers::worked_out);

pub fn works_out_the_answers_of_water() {
    LazyLock::force(&ANSWERS);
}

impl Wake {
    pub const NONE: Self = Self {
        height: 0.0,
        slope: DVec2::ZERO,
        rises: 0.0,
    };

    pub fn and(self, other: Self) -> Self {
        Self {
            height: self.height + other.height,
            slope: self.slope + other.slope,
            rises: self.rises + other.rises,
        }
    }

    pub fn over(self, seconds: f64) -> Self {
        Self {
            height: self.height * seconds,
            slope: self.slope * seconds,
            rises: self.rises * seconds,
        }
    }
}

impl Press {
    pub fn cubic_metres(&self) -> f64 {
        let around = self.half.x * self.half.y * self.draught;

        around
            * if self.is_round {
                FRAC_PI_2
            } else {
                4.0 * FILLED_OF_A_HULL
            }
    }

    pub fn pressing(&self) -> Pressing {
        let cubic_metres = self.cubic_metres();

        if self.is_round {
            return Pressing::of_one(Dent {
                aside: DVec2::ZERO,
                spread: SPREAD_OF_A_ROUND_ONE * (self.half.x * self.half.y).sqrt(),
                cubic_metres,
            });
        }

        let (along, long, wide) = if self.half.x > self.half.y {
            (self.right, self.half.x, self.half.y)
        } else {
            (self.right.perp(), self.half.y, self.half.x)
        };

        let parts = ((long / wide).round() as usize).clamp(1, PARTS_AT_MOST);

        if parts == 1 {
            return Pressing::of_one(Dent {
                aside: DVec2::ZERO,
                spread: SPREAD_OF_A_HULL * (long * wide).sqrt(),
                cubic_metres,
            });
        }

        let apart = ((parts * parts - 1) as f64 / 12.0).sqrt();
        let reaches = SPREAD_OF_A_HULL * long;

        let spread =
            (SPREAD_OF_A_HULL * wide).max(reaches / (SPREADS_BETWEEN_TWO_PARTS * apart).hypot(1.0));
        let between = (reaches * reaches - spread * spread).max(0.0).sqrt() / apart;

        Pressing {
            dents: array::from_fn(|part| {
                if part >= parts {
                    return Dent::default();
                }

                Dent {
                    aside: along * between * (part as f64 - (parts - 1) as f64 / 2.0),
                    spread,
                    cubic_metres: cubic_metres / parts as f64,
                }
            }),
        }
    }
}

impl Pressing {
    fn of_one(dent: Dent) -> Self {
        let mut dents = [Dent::default(); PARTS_AT_MOST];

        dents[0] = dent;

        Self { dents }
    }

    pub fn after(&self, seconds: f64) -> Ringing {
        let is_felt = seconds > 0.0 && seconds < LONGEST_FELT;
        let left =
            (-LOST_A_SECOND * seconds).exp() * (1.0 - smoothly(GOES_FROM, LONGEST_FELT, seconds));

        Ringing {
            dents: self.dents.map(|dent| {
                if !is_felt || dent.cubic_metres <= 0.0 {
                    return None;
                }

                let spread = (dent.spread * dent.spread + 2.0 * LOST_BY_SHORTNESS * seconds).sqrt();
                let turns = (PULLS_DOWN / spread).sqrt();

                Some(Rung {
                    aside: dent.aside,
                    spread,
                    turns,
                    late: seconds * turns,
                    sinks: -dent.cubic_metres * left / (spread * spread) * turns,
                })
            }),
        }
    }
}

impl Ringing {
    pub fn felt(&self, away: DVec2) -> Wake {
        self.dents
            .iter()
            .flatten()
            .filter_map(|rung| rung.felt(away - rung.aside))
            .fold(Wake::NONE, Wake::and)
    }

    pub fn reaches(&self) -> f64 {
        self.dents
            .iter()
            .flatten()
            .map(Rung::reaches)
            .fold(0.0, f64::max)
    }
}

impl Rung {
    fn reaches(&self) -> f64 {
        let last_moment_kept = MOMENTS as f64 * MOMENTS_BETWEEN_TWO;

        if self.late > last_moment_kept * A_HAIR_FARTHER {
            return 0.0;
        }

        let come_so_far = (self.late + NEAR_BY) / EARLIEST_BY_ITS_DISTANCE;
        let kept_so_far = PLACES as f64 * SPREADS_BETWEEN_TWO_PLACES;

        (self.aside.length() + self.spread * come_so_far.min(kept_so_far)) * A_HAIR_FARTHER
    }

    fn felt(&self, away: DVec2) -> Option<Wake> {
        let far = away.length();
        let answer = ANSWERS.at(far / self.spread, self.late)?;

        Some(Wake {
            height: answer.x * self.sinks,
            slope: away.normalize_or_zero() * (answer.y * self.sinks / self.spread),
            rises: answer.z * self.sinks * self.turns,
        })
    }
}

impl Answers {
    fn worked_out() -> Self {
        let each = SHORTEST_WAVELET / WAVELETS as f64;
        let wavelets: [f64; WAVELETS] = array::from_fn(|number| (number as f64 + 0.5) * each);

        let turned: Vec<[[f32; WAVELETS]; 2]> = (0..=MOMENTS)
            .map(|moment| {
                let turned = wavelets.map(|wavelet| {
                    (wavelet.sqrt() * moment as f64 * MOMENTS_BETWEEN_TWO).sin_cos()
                });

                [
                    turned.map(|(sine, _)| sine as f32),
                    turned.map(|(_, cosine)| cosine as f32),
                ]
            })
            .collect();

        let of_a_place = (0..=PLACES)
            .map(|place| {
                let far = place as f64 * SPREADS_BETWEEN_TWO_PLACES;
                let weighed = wavelets.map(|wavelet| {
                    let weight = (-wavelet * wavelet / 2.0).exp() * wavelet * each / TAU;
                    let [stands, leans] = [libm::j0, libm::j1].map(|bessel| bessel(wavelet * far));
                    let turns = wavelet.sqrt();

                    [
                        weight * stands * turns,
                        -weight * leans * turns * wavelet,
                        weight * stands * wavelet,
                    ]
                    .map(|part| part as f32)
                });

                array::from_fn(|moment| {
                    let [sines, cosines] = &turned[moment];

                    let sum = weighed.iter().zip(sines).zip(cosines).fold(
                        [0.0_f32; 3],
                        |[height, slope, rises], (([stands, leans, moves], sine), cosine)| {
                            [
                                height + stands * sine,
                                slope + leans * sine,
                                rises + moves * cosine,
                            ]
                        },
                    );

                    Vec4::new(sum[0], sum[1], sum[2], 0.0)
                })
            })
            .collect();

        Self { of_a_place }
    }

    fn at(&self, far: f64, late: f64) -> Option<DVec4> {
        if late < EARLIEST_BY_ITS_DISTANCE * far - NEAR_BY
            || late > LATEST_BY_ITS_DISTANCE * far + LINGERS
        {
            return None;
        }

        let place = far / SPREADS_BETWEEN_TWO_PLACES;
        let moment = late / MOMENTS_BETWEEN_TWO;

        let [of_places, of_moments] = [place / PLACES as f64, moment / MOMENTS as f64];

        if of_places >= 1.0 || of_moments >= 1.0 {
            return None;
        }

        let [column, row] = [place as usize, moment as usize];
        let [aside, down] = [place.fract() as f32, moment.fract() as f32];

        let [near, farther] = [column, column + 1].map(|column| {
            let of_a_place = &self.of_a_place[column];

            of_a_place[row].lerp(of_a_place[row + 1], down)
        });
        let left = [of_places, of_moments]
            .map(|share| 1.0 - smoothly(FADES_FROM, 1.0, share))
            .iter()
            .product::<f64>();

        Some(near.lerp(farther, aside).as_dvec4() * left)
    }
}

#[cfg(test)]
mod tests;
