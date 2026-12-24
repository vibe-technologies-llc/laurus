use std::{
    cmp::Reverse,
    collections::{BTreeMap, VecDeque},
};

use glam::{DVec2, DVec3, Vec2};
use laurus_core::sea::wake::{
    LONGEST_FELT, Press, Pressing, Ringing, Wake, works_out_the_answers_of_water,
};

use crate::stirs::{Stir, Stirred};

const STEPS_BETWEEN_TWO_KEPT: u64 = 6;
const LEAST_FELT: f64 = 0.1;
const DEEPEST: f32 = 1.0;
const LEAST_HALF: f32 = 0.2;
const GOES_FROM: f64 = 1.0;
const MOST_FELT: usize = 8;
const OF_ANOTHER_WATER_FROM: f64 = 3.0;

#[derive(Clone, Copy, Debug)]
struct Passed {
    step: u64,
    at: DVec3,
    carried: DVec2,
    cubic_metres: f64,
    pressing: Pressing,
}

#[derive(Clone, Copy, Debug)]
struct Felt {
    at: DVec3,
    lasted: f64,
    ringing: Ringing,
}

#[derive(Clone, Copy, Debug)]
struct Near {
    felt: Felt,
    square_of_its_reach: f64,
}

#[derive(Clone, Debug)]
struct Trail {
    whose: u64,
    least: DVec3,
    most: DVec3,
    rings: Vec<Near>,
}

#[derive(Debug, Default)]
pub struct Wakes {
    trails: BTreeMap<u64, VecDeque<Passed>>,
    felt: Vec<u64>,
    now: Vec<Trail>,
    step: u64,
    seconds_a_step: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Ridden {
    at: DVec3,
    wake: Wake,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Passed {
    fn of(stir: &Stir, step: u64) -> Self {
        let press = Press {
            half: stir.half.max(Vec2::splat(LEAST_HALF)).as_dvec2(),
            right: stir.right.as_dvec2(),
            draught: f64::from(stir.draught.clamp(0.0, DEEPEST)),
            is_round: stir.is_round,
        };

        Self {
            step,
            at: stir.at,
            carried: stir.carried.as_dvec2(),
            cubic_metres: press.cubic_metres(),
            pressing: press.pressing(),
        }
    }
}

impl Wakes {
    pub(crate) fn hear(&mut self, stirred: &Stirred, seconds_a_step: f64) {
        if stirred.step < self.step {
            self.trails.clear();
            self.felt.clear();
        }

        self.step = stirred.step;
        self.seconds_a_step = seconds_a_step;

        if stirred.step.is_multiple_of(STEPS_BETWEEN_TWO_KEPT) {
            self.keep(stirred, seconds_a_step);
        }

        self.now = self
            .felt
            .iter()
            .map(|whose| Trail::of(*whose, self.left_by(*whose, 0)))
            .collect();
    }

    fn keep(&mut self, stirred: &Stirred, seconds_a_step: f64) {
        for stir in stirred
            .stirs
            .iter()
            .filter(|stir| stir.draught > 0.0 && !stir.is_a_piece)
        {
            self.trails
                .entry(stir.whose)
                .or_default()
                .push_back(Passed::of(stir, stirred.step));
        }

        let steps_kept = (LONGEST_FELT / seconds_a_step.max(1e-3)).ceil() as u64;

        self.trails.retain(|_, trail| {
            while trail
                .front()
                .is_some_and(|passed| passed.step + steps_kept < stirred.step)
            {
                trail.pop_front();
            }

            !trail.is_empty()
        });
        self.choose();
    }

    fn choose(&mut self) {
        let mut largest: Vec<(u64, u64)> = self
            .trails
            .iter()
            .filter_map(|(whose, trail)| {
                let most = trail
                    .iter()
                    .map(|passed| passed.cubic_metres)
                    .fold(0.0, f64::max);

                (most >= LEAST_FELT).then_some(((most * 1000.0) as u64, *whose))
            })
            .collect();

        largest.sort_by_key(|(most, whose)| (Reverse(*most), *whose));

        let felt: Vec<u64> = largest
            .into_iter()
            .map(|(_, whose)| whose)
            .filter(|whose| self.trails.get(whose).is_some_and(|trail| self.goes(trail)))
            .take(MOST_FELT)
            .collect();

        if !felt.is_empty() && self.felt.is_empty() {
            rayon::spawn(works_out_the_answers_of_water);
        }

        self.felt = felt;
    }

    fn goes(&self, trail: &VecDeque<Passed>) -> bool {
        let places = trail.iter().map(|passed| {
            let gone = passed.carried * self.seconds_since(passed.step);

            passed.at + DVec3::new(gone.x, 0.0, gone.y)
        });
        let [least, most] = places.fold(
            [DVec3::INFINITY, DVec3::NEG_INFINITY],
            |[least, most], at| [least.min(at), most.max(at)],
        );

        (most - least).length() > GOES_FROM
    }

    fn seconds_since(&self, step: u64) -> f64 {
        self.step.saturating_sub(step) as f64 * self.seconds_a_step
    }

    pub(crate) fn are_felt(&self) -> bool {
        !self.felt.is_empty()
    }

    fn left_by(&self, whose: u64, steps_ago: u64) -> impl Iterator<Item = Felt> {
        let now = self.step.saturating_sub(steps_ago);
        let between = STEPS_BETWEEN_TWO_KEPT as f64 * self.seconds_a_step;

        self.trails
            .get(&whose)
            .into_iter()
            .flatten()
            .filter(move |passed| passed.step < now)
            .map(move |passed| {
                let ago = (now - passed.step) as f64 * self.seconds_a_step;
                let went = passed.carried * ago;

                Felt {
                    at: passed.at + DVec3::new(went.x, 0.0, went.y),
                    lasted: between.min(between / 2.0 + ago / 2.0),
                    ringing: passed.pressing.after(ago),
                }
            })
    }

    fn near(&self, at: DVec3, its_own: &[u64]) -> impl Iterator<Item = &Felt> {
        self.now
            .iter()
            .filter(move |trail| !its_own.contains(&trail.whose) && trail.may_be_felt_at(at))
            .flat_map(|trail| &trail.rings)
            .filter(move |ring| {
                flat(at).distance_squared(flat(ring.felt.at)) <= ring.square_of_its_reach
            })
            .map(|ring| &ring.felt)
            .filter(move |felt| felt.is_of_the_water_at(at))
    }

    pub(crate) fn about(&self, at: DVec3, its_own: &[u64], steps_ago: u64) -> Ridden {
        let raised = |wake: Wake, felt: &Felt| wake.and(felt.raises(at));

        let wake = if steps_ago == 0 {
            self.near(at, its_own).fold(Wake::NONE, raised)
        } else {
            self.felt
                .iter()
                .filter(|whose| !its_own.contains(whose))
                .flat_map(|whose| self.left_by(*whose, steps_ago))
                .filter(|felt| felt.is_of_the_water_at(at))
                .fold(Wake::NONE, |wake, felt| raised(wake, &felt))
        };

        Ridden { at, wake }
    }
}

impl Trail {
    fn of(whose: u64, rings: impl Iterator<Item = Felt>) -> Self {
        let [mut least, mut most] = [DVec3::INFINITY, DVec3::NEG_INFINITY];

        let rings = rings
            .map(|felt| (felt.ringing.reaches(), felt))
            .filter(|(reach, _)| *reach > 0.0)
            .map(|(reach, felt)| {
                let around = DVec3::new(reach, OF_ANOTHER_WATER_FROM, reach);

                least = least.min(felt.at - around);
                most = most.max(felt.at + around);

                Near {
                    felt,
                    square_of_its_reach: reach * reach,
                }
            })
            .collect();

        Self {
            whose,
            least,
            most,
            rings,
        }
    }

    fn may_be_felt_at(&self, at: DVec3) -> bool {
        at.cmpge(self.least).all() && at.cmple(self.most).all()
    }
}

impl Felt {
    fn is_of_the_water_at(&self, at: DVec3) -> bool {
        (self.at.y - at.y).abs() < OF_ANOTHER_WATER_FROM
    }

    fn raises(&self, at: DVec3) -> Wake {
        self.ringing
            .felt(flat(at) - flat(self.at))
            .over(self.lasted)
    }
}

impl Ridden {
    pub(crate) const NOTHING: Self = Self {
        at: DVec3::ZERO,
        wake: Wake::NONE,
    };

    pub(crate) fn rocks(&self) -> bool {
        const HARDLY: f64 = 0.01;

        self.wake.height.abs() > HARDLY || self.wake.slope.length() > HARDLY
    }

    pub(crate) fn at(&self, at: DVec3, is_lifted: bool) -> Wake {
        let away = flat(at) - flat(self.at);
        let lifted = if is_lifted { self.wake.height } else { 0.0 };

        Wake {
            height: lifted + self.wake.slope.dot(away),
            ..self.wake
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f64 = 1.0 / 60.0;
    const GO_BY: u64 = 12;
    const METRES_BETWEEN_TWO: f64 = 150.0;

    fn boats_that_went_by(steps: u64) -> Wakes {
        let mut wakes = Wakes::default();

        for step in 0..steps {
            let stirs = (0..GO_BY)
                .map(|whose| Stir {
                    whose,
                    at: DVec3::new(
                        whose as f64 * METRES_BETWEEN_TWO,
                        0.0,
                        step as f64 * STEP * (3.0 + whose as f64 * 0.3),
                    ),
                    right: Vec2::X,
                    half: Vec2::new(0.6 + whose as f32 * 0.1, 2.0),
                    carried: Vec2::ZERO,
                    draught: 0.4,
                    churn: 0.0,
                    is_round: whose % 2 == 0,
                    is_a_piece: false,
                })
                .collect();

            wakes.hear(&Stirred { step, stirs }, STEP);
        }

        wakes
    }

    #[test]
    fn what_floats_asks_the_rings_that_reach_it_alone_and_feels_the_same_to_the_bit() {
        const PLACES: u32 = 600;

        let wakes = boats_that_went_by(1500);
        let kept: usize = wakes.now.iter().map(|trail| trail.rings.len()).sum();

        let asked: usize = (0..PLACES)
            .map(|place| {
                let place = f64::from(place);
                let at = DVec3::new(
                    place * 3.1 - 20.0,
                    (place * 0.7).sin() * 4.0,
                    (place * 1.3).sin() * 90.0,
                );
                let its_own = [place as u64 % GO_BY];

                let of_all = wakes
                    .felt
                    .iter()
                    .filter(|whose| !its_own.contains(whose))
                    .flat_map(|whose| wakes.left_by(*whose, 0))
                    .filter(|felt| felt.is_of_the_water_at(at))
                    .fold(Wake::NONE, |wake, felt| wake.and(felt.raises(at)));

                assert_eq!(wakes.about(at, &its_own, 0).wake, of_all, "{at}");

                wakes.near(at, &its_own).count()
            })
            .sum();
        let felt_somewhere = (0..PLACES)
            .map(|place| DVec3::new(f64::from(place) * 3.0, 0.0, 60.0))
            .any(|at| wakes.about(at, &[], 0).rocks());

        assert!(kept > 1000, "{kept}");
        assert!(felt_somewhere);
        assert!(
            asked * 10 < kept * PLACES as usize,
            "{asked} of {kept} each"
        );
    }
}
