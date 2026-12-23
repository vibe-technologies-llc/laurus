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
    whose: u64,
    at: DVec3,
    lasted: f64,
    ringing: Ringing,
}

#[derive(Debug, Default)]
pub struct Wakes {
    trails: BTreeMap<u64, VecDeque<Passed>>,
    felt: Vec<u64>,
    now: Vec<Felt>,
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

        self.now = self.felt(0).collect();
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
        let mut felt: Vec<(u64, u64)> = self
            .trails
            .iter()
            .filter(|(_, trail)| self.goes(trail))
            .filter_map(|(whose, trail)| {
                let most = trail
                    .iter()
                    .map(|passed| passed.cubic_metres)
                    .fold(0.0, f64::max);

                (most >= LEAST_FELT).then_some(((most * 1000.0) as u64, *whose))
            })
            .collect();

        felt.sort_by_key(|(most, whose)| (Reverse(*most), *whose));
        felt.truncate(MOST_FELT);

        if !felt.is_empty() && self.felt.is_empty() {
            rayon::spawn(works_out_the_answers_of_water);
        }

        self.felt = felt.into_iter().map(|(_, whose)| whose).collect();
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

    fn felt(&self, steps_ago: u64) -> impl Iterator<Item = Felt> {
        let now = self.step.saturating_sub(steps_ago);
        let between = STEPS_BETWEEN_TWO_KEPT as f64 * self.seconds_a_step;

        self.felt
            .iter()
            .filter_map(|whose| Some((*whose, self.trails.get(whose)?)))
            .flat_map(|(whose, trail)| trail.iter().map(move |passed| (whose, passed)))
            .filter(move |(_, passed)| passed.step < now)
            .map(move |(whose, passed)| {
                let ago = (now - passed.step) as f64 * self.seconds_a_step;
                let went = passed.carried * ago;

                Felt {
                    whose,
                    at: passed.at + DVec3::new(went.x, 0.0, went.y),
                    lasted: between.min(between / 2.0 + ago / 2.0),
                    ringing: passed.pressing.after(ago),
                }
            })
    }

    pub(crate) fn about(&self, at: DVec3, its_own: &[u64], steps_ago: u64) -> Ridden {
        let theirs = |felt: &Felt| {
            (felt.at.y - at.y).abs() < OF_ANOTHER_WATER_FROM && !its_own.contains(&felt.whose)
        };
        let raised = |wake: Wake, felt: Felt| wake.and(felt.raises(at));

        let wake = if steps_ago == 0 {
            self.now
                .iter()
                .copied()
                .filter(theirs)
                .fold(Wake::NONE, raised)
        } else {
            self.felt(steps_ago).filter(theirs).fold(Wake::NONE, raised)
        };

        Ridden { at, wake }
    }
}

impl Felt {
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
