use std::{array::from_fn, ops::Range};

use glam::{Affine3A, Vec2, Vec3};
use rayon::prelude::*;

use super::{Carried, Gone, Playing, Rig};

pub const MOMENTS_AHEAD: usize = 3;
pub const SECONDS_AHEAD: [f32; MOMENTS_AHEAD] = [0.3, 0.6, 0.9];
pub const MOMENTS_A_SECOND: f32 = 30.0;

const SECONDS_TO_TELL_A_SPEED_BY: f32 = 1.0 / 60.0;
const SECONDS_LEFT_OF_A_CLIP: f32 = 0.2;
const SECONDS_LEFT_OF_A_CLIP_ENTERED: f32 = 0.45;
const MOST_ROUNDS_AHEAD: usize = 64;
const COMES_ROUND_WITHIN: f32 = 0.03;

const ACROSS: usize = 8;
const BLOCKS_IN_A_BOX: usize = 4;
const NUMBERS_OF_A_MOMENT_AHEAD: usize = 4;
const NUMBERS_OF_A_PLACE: usize = 3;
const HIPS_ARE_AT: usize = MOMENTS_AHEAD * NUMBERS_OF_A_MOMENT_AHEAD;
const FEET_ARE_AT: usize = HIPS_ARE_AT + NUMBERS_OF_A_PLACE;
const NUMBERS_OF_A_FOOT: usize = 2 * NUMBERS_OF_A_PLACE;

const LEAST_METRES_APART: f32 = 0.05;
const LEAST_TURN_APART: f32 = 0.05;
const LEAST_SPEED_APART: f32 = 0.1;

type Lanes = [f32; ACROSS];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub clip: usize,
    pub from: f32,
    pub lasts: f32,
    pub costs: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sought {
    pub clips: Vec<usize>,
    pub feet: Vec<usize>,
    pub root: usize,
    pub drawn: Vec<Drawn>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weights {
    pub way: f32,
    pub faces: f32,
    pub hips: f32,
    pub feet: f32,
    pub steps: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Likeness {
    pub way: f32,
    pub faces: f32,
    pub hips: f32,
    pub feet: f32,
    pub steps: f32,
    pub drawn: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ahead {
    pub at: Vec2,
    pub turned: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub moment: usize,
    pub costs: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Taken {
    clip: usize,
    moments: Range<usize>,
    seconds: f32,
    goes_round: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moments {
    taken: Vec<Taken>,
    numbers: usize,
    fineness: Vec<f32>,
    lanes: Vec<Lanes>,
    costs: Vec<Lanes>,
    boxes: Vec<[f32; 2]>,
    least_costs: Vec<f32>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    Way,
    Faces,
    Hips,
    Feet,
    Steps,
}

fn of(number: usize) -> Of {
    if number < HIPS_ARE_AT {
        if number % NUMBERS_OF_A_MOMENT_AHEAD < 2 {
            Of::Way
        } else {
            Of::Faces
        }
    } else if number < FEET_ARE_AT {
        Of::Hips
    } else if (number - FEET_ARE_AT) % NUMBERS_OF_A_FOOT < NUMBERS_OF_A_PLACE {
        Of::Feet
    } else {
        Of::Steps
    }
}

fn alike(number: usize) -> (usize, usize) {
    match of(number) {
        Of::Way => (0, number / NUMBERS_OF_A_MOMENT_AHEAD),
        Of::Faces => (1, number / NUMBERS_OF_A_MOMENT_AHEAD),
        Of::Hips => (2, 0),
        Of::Feet => (3, 0),
        Of::Steps => (4, 0),
    }
}

impl Of {
    const fn least_apart(self) -> f32 {
        match self {
            Self::Way | Self::Feet => LEAST_METRES_APART,
            Self::Faces => LEAST_TURN_APART,
            Self::Hips | Self::Steps => LEAST_SPEED_APART,
        }
    }
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            way: 1.0,
            faces: 1.0,
            hips: 1.0,
            feet: 1.0,
            steps: 1.0,
        }
    }
}

impl Weights {
    fn of_each(&self, numbers: usize) -> Vec<f32> {
        (0..numbers)
            .map(|number| {
                let kind = of(number);
                let alike = (0..numbers).filter(|other| of(*other) == kind).count();

                let weight = match kind {
                    Of::Way => self.way,
                    Of::Faces => self.faces,
                    Of::Hips => self.hips,
                    Of::Feet => self.feet,
                    Of::Steps => self.steps,
                };

                weight.max(0.0) / alike.max(1) as f32
            })
            .collect()
    }
}

impl Likeness {
    pub fn whole(&self) -> f32 {
        self.way + self.faces + self.hips + self.feet + self.steps + self.drawn
    }
}

struct Seen<'a> {
    rig: &'a Rig,
    clip: usize,
    root: Carried,
    seconds: f32,
    goes_round: bool,
}

impl Seen<'_> {
    fn gone(&self, seconds: f32) -> Gone {
        self.rig
            .gone(&self.root, self.clip, seconds)
            .unwrap_or_default()
    }

    fn round(&self) -> Gone {
        self.gone(self.seconds).then(self.gone(0.0).back())
    }

    fn body_at(&self, seconds: f32) -> Gone {
        if (0.0..=self.seconds).contains(&seconds) {
            return self.gone(seconds);
        }

        if !self.goes_round || self.seconds <= 0.0 {
            return self.gone_past_an_end(seconds);
        }

        let rounds = (seconds / self.seconds).floor();
        let rounds = rounds.clamp(-(MOST_ROUNDS_AHEAD as f32), MOST_ROUNDS_AHEAD as f32);

        self.round()
            .rounds(rounds as i32)
            .then(self.gone(seconds - rounds * self.seconds))
    }

    fn gone_past_an_end(&self, seconds: f32) -> Gone {
        let end = seconds.clamp(0.0, self.seconds);
        let before = (end - SECONDS_TO_TELL_A_SPEED_BY).max(0.0);
        let after = (end + SECONDS_TO_TELL_A_SPEED_BY).min(self.seconds);

        if after <= before {
            return self.gone(end);
        }

        let went = self.gone(before).back().then(self.gone(after));
        let share = (seconds - end) / (after - before);

        self.gone(end).then(Gone {
            along: went.along * share,
            turned: went.turned * share,
        })
    }

    fn joint_at(&self, joint: usize, seconds: f32) -> Vec3 {
        let is_within = (0.0..=self.seconds).contains(&seconds);
        let held = if is_within {
            seconds
        } else if self.goes_round && self.seconds > 0.0 {
            seconds.rem_euclid(self.seconds)
        } else {
            seconds.clamp(0.0, self.seconds)
        };

        let at = self
            .rig
            .where_a_clip_has(joint, self.clip, held)
            .map_or(Vec3::ZERO, |stands| stands.translation.into());

        if is_within {
            at
        } else {
            let within = self.gone(held).back();
            let there = self.body_at(seconds);

            there.along + there.turn() * (within.along + within.turn() * at)
        }
    }

    fn numbers(&self, feet: &[usize], seconds: f32) -> Vec<f32> {
        let body = self.body_at(seconds).back();

        let [before, after] =
            [-SECONDS_TO_TELL_A_SPEED_BY, SECONDS_TO_TELL_A_SPEED_BY].map(|by| seconds + by);

        let speed_of = |joint: usize| {
            body.turn() * (self.joint_at(joint, after) - self.joint_at(joint, before))
                / (after - before)
        };
        let mut numbers = Vec::with_capacity(FEET_ARE_AT + feet.len() * NUMBERS_OF_A_FOOT);

        for ahead in SECONDS_AHEAD {
            let there = body.then(self.body_at(seconds + ahead));
            let (sine, cosine) = there.turned.sin_cos();

            numbers.extend([there.along.x, there.along.z, sine, cosine]);
        }

        numbers.extend(speed_of(self.root.joint).to_array());

        for foot in feet {
            let at = body.along + body.turn() * self.joint_at(*foot, seconds);

            numbers.extend(at.to_array());
            numbers.extend(speed_of(*foot).to_array());
        }

        numbers
    }
}

fn is_close(one: &Affine3A, other: &Affine3A) -> bool {
    (Vec3::from(one.translation)).distance(other.translation.into()) < COMES_ROUND_WITHIN
}

impl Rig {
    pub fn goes_round(&self, clip: usize, root: usize) -> bool {
        let Some(seconds) = self.clips.get(clip).map(|clip| clip.seconds) else {
            return false;
        };

        let held = |seconds: f32| {
            self.stands_under(
                &[Playing {
                    clip,
                    seconds,
                    share: 1.0,
                }],
                &[],
                Some(&Carried::from_rest(root)),
            )
        };

        held(0.0)
            .iter()
            .zip(&held(seconds))
            .all(|(first, last)| is_close(first, last))
    }
}

fn fineness_of(numbers: usize, moments: &[f32]) -> Vec<f32> {
    let count = (moments.len() / numbers).max(1) as f32;
    let deviations: Vec<f32> = (0..numbers)
        .map(|number| {
            let each = || moments.iter().skip(number).step_by(numbers);
            let middle = each().sum::<f32>() / count;

            each().map(|is| (is - middle).powi(2)).sum::<f32>() / count
        })
        .collect();

    (0..numbers)
        .map(|number| {
            let alike: Vec<f32> = (0..numbers)
                .filter(|other| alike(*other) == alike(number))
                .map(|other| deviations[other])
                .collect();
            let apart = (alike.iter().sum::<f32>() / alike.len() as f32).sqrt();

            apart.max(of(number).least_apart()).recip()
        })
        .collect()
}

fn least_of(lanes: &Lanes) -> f32 {
    lanes.iter().copied().fold(f32::INFINITY, f32::min)
}

impl Moments {
    pub fn of(rig: &Rig, sought: &Sought) -> Self {
        let numbers = FEET_ARE_AT + sought.feet.len() * NUMBERS_OF_A_FOOT;

        let of_each: Vec<(usize, f32, bool, Vec<f32>)> = sought
            .clips
            .par_iter()
            .filter_map(|clip| {
                let seconds = rig.clips.get(*clip)?.seconds;

                let seen = Seen {
                    rig,
                    clip: *clip,
                    root: Carried::from_rest(sought.root),
                    seconds,
                    goes_round: rig.goes_round(*clip, sought.root),
                };
                let count = (seconds * MOMENTS_A_SECOND).ceil().max(1.0) as usize;

                let found = (0..count)
                    .into_par_iter()
                    .flat_map_iter(|moment| {
                        seen.numbers(&sought.feet, moment as f32 / MOMENTS_A_SECOND)
                    })
                    .map(|number| if number.is_finite() { number } else { 0.0 })
                    .collect();

                Some((*clip, seconds, seen.goes_round, found))
            })
            .collect();

        let mut taken = Vec::with_capacity(of_each.len());
        let mut moments = Vec::new();
        let mut costs = Vec::new();

        for (clip, seconds, goes_round, found) in of_each {
            let first = costs.len();
            let count = found.len() / numbers;

            moments.extend(found);
            costs.extend((0..count).map(|moment| {
                let at = moment as f32 / MOMENTS_A_SECOND;
                let is_too_late =
                    !goes_round && at > 0.0 && at > seconds - SECONDS_LEFT_OF_A_CLIP_ENTERED;

                if is_too_late {
                    f32::INFINITY
                } else {
                    sought
                        .drawn
                        .iter()
                        .filter(|drawn| {
                            drawn.clip == clip
                                && (drawn.from..=drawn.from + drawn.lasts).contains(&at)
                        })
                        .map(|drawn| drawn.costs)
                        .sum()
                }
            }));
            taken.push(Taken {
                clip,
                moments: first..first + count,
                seconds,
                goes_round,
            });
        }

        let fineness = fineness_of(numbers, &moments);

        Self::packed(taken, numbers, fineness, &moments, &costs)
    }

    fn packed(
        taken: Vec<Taken>,
        numbers: usize,
        fineness: Vec<f32>,
        moments: &[f32],
        costs: &[f32],
    ) -> Self {
        let blocks = costs.len().div_ceil(ACROSS);
        let last = costs.len().saturating_sub(1);
        let within = |block: usize, lane: usize| (block * ACROSS + lane).min(last);

        let lanes: Vec<Lanes> = (0..blocks)
            .flat_map(|block| {
                let fineness = &fineness;

                (0..numbers).map(move |number| {
                    from_fn(|lane| {
                        moments[within(block, lane) * numbers + number] * fineness[number]
                    })
                })
            })
            .collect();
        let costs: Vec<Lanes> = (0..blocks)
            .map(|block| {
                from_fn(|lane| {
                    costs
                        .get(block * ACROSS + lane)
                        .copied()
                        .unwrap_or(f32::INFINITY)
                })
            })
            .collect();

        let boxes = lanes
            .chunks(numbers * BLOCKS_IN_A_BOX)
            .flat_map(|held| {
                (0..numbers).map(|number| {
                    held.iter()
                        .skip(number)
                        .step_by(numbers)
                        .flatten()
                        .fold([f32::INFINITY, f32::NEG_INFINITY], |[least, most], is| {
                            [least.min(*is), most.max(*is)]
                        })
                })
            })
            .collect();
        let least_costs = costs
            .chunks(BLOCKS_IN_A_BOX)
            .map(|held| held.iter().map(least_of).fold(f32::INFINITY, f32::min))
            .collect();

        Self {
            taken,
            numbers,
            fineness,
            lanes,
            costs,
            boxes,
            least_costs,
        }
    }

    pub fn count(&self) -> usize {
        self.taken.last().map_or(0, |last| last.moments.end)
    }

    pub fn bytes(&self) -> usize {
        size_of_val(&self.lanes[..])
            + size_of_val(&self.costs[..])
            + size_of_val(&self.boxes[..])
            + size_of_val(&self.least_costs[..])
    }

    pub fn weighed(&self, weights: &Weights) -> Vec<f32> {
        weights.of_each(self.numbers)
    }

    fn of_clip(&self, clip: usize) -> Option<&Taken> {
        self.taken.iter().find(|taken| taken.clip == clip)
    }

    pub fn holds(&self, clip: usize) -> bool {
        self.of_clip(clip).is_some()
    }

    pub fn first(&self) -> Option<usize> {
        self.taken.first().map(|taken| taken.clip)
    }

    pub fn goes_round(&self, clip: usize) -> bool {
        self.of_clip(clip).is_some_and(|taken| taken.goes_round)
    }

    pub fn is_over_soon(&self, clip: usize, seconds: f32) -> bool {
        self.of_clip(clip).is_none_or(|taken| {
            !taken.goes_round && seconds > taken.seconds - SECONDS_LEFT_OF_A_CLIP
        })
    }

    pub fn moment_at(&self, clip: usize, seconds: f32) -> Option<usize> {
        let taken = self.of_clip(clip)?;
        let count = taken.moments.len();

        if count == 0 {
            return None;
        }

        let at = (seconds * MOMENTS_A_SECOND).round().max(0.0) as usize;
        let within = if taken.goes_round {
            at % count
        } else {
            at.min(count - 1)
        };

        Some(taken.moments.start + within)
    }

    pub fn clip_at(&self, moment: usize) -> Option<(usize, f32)> {
        let taken = self
            .taken
            .iter()
            .find(|taken| taken.moments.contains(&moment))?;
        let seconds = (moment - taken.moments.start) as f32 / MOMENTS_A_SECOND;

        Some((taken.clip, seconds.min(taken.seconds)))
    }

    fn number(&self, moment: usize, number: usize) -> f32 {
        self.lanes[moment / ACROSS * self.numbers + number][moment % ACROSS]
    }

    pub fn speed_at(&self, moment: usize) -> Vec3 {
        Vec3::from_array(from_fn(|axis| {
            let number = HIPS_ARE_AT + axis;

            self.number(moment, number) / self.fineness[number]
        }))
    }

    pub fn body_at(&self, moment: usize) -> Vec<f32> {
        (HIPS_ARE_AT..self.numbers)
            .map(|number| self.number(moment, number))
            .collect()
    }

    pub fn body_going(&self, moment: usize, goes: Vec2) -> Vec<f32> {
        let mut body = self.body_at(moment);

        for (axis, goes) in [(0, goes.x), (2, goes.y)] {
            body[axis] = goes * self.fineness[HIPS_ARE_AT + axis];
        }

        body
    }

    pub fn body_of(&self, hips: Vec3, feet: &[[Vec3; 2]]) -> Vec<f32> {
        hips.to_array()
            .into_iter()
            .chain(
                feet.iter()
                    .flat_map(|[at, goes]| [at.to_array(), goes.to_array()])
                    .flatten(),
            )
            .chain(std::iter::repeat(0.0))
            .zip(&self.fineness[HIPS_ARE_AT..])
            .map(|(is, fineness)| is * fineness)
            .collect()
    }

    pub fn asks(&self, ahead: &[Ahead; MOMENTS_AHEAD], body: &[f32]) -> Vec<f32> {
        ahead
            .iter()
            .flat_map(|ahead| {
                let (sine, cosine) = ahead.turned.sin_cos();

                [ahead.at.x, ahead.at.y, sine, cosine]
            })
            .zip(&self.fineness)
            .map(|(is, fineness)| is * fineness)
            .chain(body.iter().copied())
            .collect()
    }

    pub fn likeness(&self, moment: usize, asked: &[f32], weights: &[f32]) -> Likeness {
        let mut likeness = Likeness {
            drawn: self.costs[moment / ACROSS][moment % ACROSS],
            ..Likeness::default()
        };

        for (number, (asked, weight)) in asked.iter().zip(weights).enumerate() {
            let costs = weight * (self.number(moment, number) - asked).powi(2);

            match of(number) {
                Of::Way => likeness.way += costs,
                Of::Faces => likeness.faces += costs,
                Of::Hips => likeness.hips += costs,
                Of::Feet => likeness.feet += costs,
                Of::Steps => likeness.steps += costs,
            }
        }

        likeness
    }

    fn least_in_a_box(&self, held: usize, asked: &[f32], weights: &[f32]) -> f32 {
        let bounds = &self.boxes[held * self.numbers..(held + 1) * self.numbers];

        bounds.iter().zip(asked).zip(weights).fold(
            self.least_costs[held],
            |sum, (([least, most], is), weight)| {
                let outside = (least - is).max(is - most).max(0.0);

                sum + weight * outside * outside
            },
        )
    }

    pub fn nearest(&self, asked: &[f32], weights: &[f32], cheaper_than: f32) -> Option<Found> {
        if asked.len() != self.numbers || weights.len() != self.numbers {
            return None;
        }

        let mut found = None;
        let mut least = cheaper_than;

        for held in 0..self.least_costs.len() {
            if self.least_in_a_box(held, asked, weights) >= least {
                continue;
            }

            let first = held * BLOCKS_IN_A_BOX;

            for block in first..(first + BLOCKS_IN_A_BOX).min(self.costs.len()) {
                let lanes = &self.lanes[block * self.numbers..(block + 1) * self.numbers];
                let mut costs = self.costs[block];

                for ((lanes, is), weight) in lanes.iter().zip(asked).zip(weights) {
                    for (costs, lane) in costs.iter_mut().zip(lanes) {
                        let apart = lane - is;

                        *costs += weight * apart * apart;
                    }
                }

                for (lane, costs) in costs.into_iter().enumerate() {
                    if costs < least {
                        least = costs;
                        found = Some(Found {
                            moment: block * ACROSS + lane,
                            costs,
                        });
                    }
                }
            }
        }

        found
    }
}
