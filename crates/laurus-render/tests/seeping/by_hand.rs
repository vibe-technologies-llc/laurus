use std::f64::consts::{PI, SQRT_2, TAU};

use glam::DVec3;

const LEAST_KEPT: f64 = 1e-3;
const LEAST_FORWARD: f64 = 1e-3;

#[derive(Clone, Copy)]
pub struct Stuff {
    pub gives_back: f64,
    pub metres: f64,
    pub forward: f64,
}

pub struct Emerged {
    aside: Vec<(f64, f64)>,
    walks: usize,
}

struct Chance(u64);

impl Chance {
    fn one(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);

        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);

        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn around(&mut self, along: DVec3, ahead: f64) -> DVec3 {
        let (sine, cosine) = (TAU * self.one()).sin_cos();
        let (first, second) = along.any_orthonormal_pair();
        let aside = (1.0 - ahead * ahead).max(0.0).sqrt();

        (along * ahead + (first * cosine + second * sine) * aside).normalize()
    }

    fn turned(&mut self, forward: f64) -> f64 {
        let picked = self.one();

        if forward.abs() < LEAST_FORWARD {
            return 1.0 - 2.0 * picked;
        }

        let part = (1.0 - forward * forward) / (1.0 + forward - 2.0 * forward * picked);

        (1.0 + forward * forward - part * part) / (2.0 * forward)
    }
}

impl Stuff {
    fn survives(self) -> f64 {
        let back = self.gives_back;
        let kept =
            4.09712 + 4.20863 * back - (9.59217 + 41.6808 * back + 17.7126 * back * back).sqrt();

        1.0 - kept * kept
    }

    pub fn emerged(self, walks: usize) -> Emerged {
        let mut chance = Chance(7);

        let survives = self.survives();
        let turns = survives / self.metres / (1.0 - self.forward);

        let lost = turns + (1.0 - survives) / self.metres;

        let aside = (0..walks)
            .filter_map(|_| {
                let entered = -chance.one().sqrt();
                let mut along = chance.around(DVec3::Z, entered);
                let mut place = DVec3::ZERO;
                let mut weight = 1.0;

                loop {
                    place += along * (-(1.0 - chance.one()).ln() / lost);

                    if place.z >= 0.0 {
                        let back = place.z / along.z;

                        return Some(((place - along * back).x, weight));
                    }

                    weight *= turns / lost;

                    if weight < LEAST_KEPT {
                        return None;
                    }

                    let ahead = chance.turned(self.forward);

                    along = chance.around(along, ahead);
                }
            })
            .collect();

        Emerged { aside, walks }
    }

    pub fn given_back_by_a_ball(self, walks: usize) -> f64 {
        let mut chance = Chance(11);

        let survives = self.survives();
        let turns = survives / self.metres / (1.0 - self.forward);

        let lost = turns + (1.0 - survives) / self.metres;

        let given_back: f64 = (0..walks)
            .map(|_| {
                let entered = -chance.one().sqrt();
                let mut along = chance.around(DVec3::Z, entered);
                let mut place = DVec3::Z;
                let mut weight = 1.0;

                while weight > LEAST_KEPT {
                    place += along * (-(1.0 - chance.one()).ln() / lost);

                    if place.length_squared() >= 1.0 {
                        return weight;
                    }

                    weight *= turns / lost;

                    let ahead = chance.turned(self.forward);

                    along = chance.around(along, ahead);
                }

                0.0
            })
            .sum();

        given_back / walks as f64
    }

    pub fn by_its_profile(self, past_the_edge: f64) -> f64 {
        const RINGS: usize = 4000;
        const FARTHEST: f64 = 40.0;

        let aside = self.gives_back - 0.8;
        let narrowed = (1.9 - self.gives_back + 3.5 * aside * aside) / self.metres;
        let step = FARTHEST / RINGS as f64;

        (0..RINGS)
            .map(|ring| {
                let far = (ring as f64 + 0.5) * step;
                let share = (0.25 * ((-far).exp() + (-far / 3.0).exp())) * step;
                let across = (past_the_edge * narrowed / far).clamp(-1.0, 1.0);

                share * (1.0 - across.acos() / PI)
            })
            .sum()
    }
}

impl Emerged {
    pub fn given_back(&self) -> f64 {
        self.aside.iter().map(|(_, weight)| weight).sum::<f64>() / self.walks as f64
    }

    pub fn past_the_edge(&self, metres: f64) -> f64 {
        let whole = self.aside.iter().map(|(_, weight)| weight).sum::<f64>();

        self.aside
            .iter()
            .filter(|(aside, _)| *aside < metres)
            .map(|(_, weight)| weight)
            .sum::<f64>()
            / whole
    }
}

pub fn from_an_edge(half: f64, width: usize, column: usize) -> f64 {
    ((column as f64 + 0.5) / width as f64 * 2.0 - 1.0) * half
}

pub fn field_across(half: f64, away: f64) -> f32 {
    (2.0 * (half / away).atan()) as f32
}

#[test]
fn what_is_worked_out_by_hand_gives_back_what_it_says_and_is_even_about_its_edge() {
    for (gives_back, forward) in [(0.9, 0.0), (0.5, 0.0), (0.7, 0.6)] {
        let stuff = Stuff {
            gives_back,
            metres: SQRT_2,
            forward,
        };

        let emerged = stuff.emerged(60_000);

        assert!((emerged.given_back() - gives_back).abs() < 0.02);
        assert!((emerged.past_the_edge(0.0) - 0.5).abs() < 0.02);
        assert!((stuff.by_its_profile(0.0) - 0.5).abs() < 0.01);
        assert!(stuff.by_its_profile(30.0) > 0.98);
    }
}
