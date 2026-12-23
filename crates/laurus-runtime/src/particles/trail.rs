use std::time::Duration;

use bevy_ecs::component::Component;
use glam::{DVec3, Quat};
use laurus_render::{Knot, MOST_KNOTS};
use laurus_scene::Particles;

use crate::game::STEP;

const HARDLY_OFF: f64 = 1e-4;
const LEAST_DRAG_THE_WIND_NEEDS: f64 = 1e-2;
const STEPS_KEPT_PAST_A_LIFE: f64 = 2.0;
const SECONDS_BETWEEN_BURSTS_TRIED: f64 = 0.5;
const MOST_WAITING: usize = 64;
const SECONDS_OF_A_STEP: f64 = STEP.as_secs_f64();

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub at: DVec3,
    pub turned: Quat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetsGo {
    pub plays: bool,
    pub a_second: f64,
    pub burst: f64,
    pub let_go: u32,
    pub each: f64,
    pub waits: f64,
    pub goes_on: f64,
    pub goes_already: bool,
    pub lasts: f64,
    pub drag: f64,
    pub tried_again_after: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Trail {
    knots: Vec<Knot>,
    played: bool,
    let_go: u32,
    waiting: Vec<(f64, f64)>,
    since_it_began: Option<f64>,
    drag: f64,
    is_tried: bool,
    since_a_burst: f64,
}

fn between(before: &Knot, after: &Knot, seconds: f64) -> Knot {
    let span = after.seconds - before.seconds;
    let share = if span > 0.0 {
        ((seconds - before.seconds) / span).clamp(0.0, 1.0)
    } else {
        1.0
    };

    Knot {
        seconds,
        births: before.births + (after.births - before.births) * share,
        at: before.at.lerp(after.at, share),
        turned: before.turned.lerp(after.turned, share as f32),
        blown: before.blown.lerp(after.blown, share),
        lagging: before.lagging.lerp(after.lagging, share),
    }
}

fn off_by_leaving_out(before: &Knot, knot: &Knot, after: &Knot) -> f64 {
    let without = between(before, after, knot.seconds);

    (without.births - knot.births).abs()
        + (without.at - knot.at).length()
        + (without.blown - knot.blown).length()
        + (without.lagging - knot.lagging).length()
        + f64::from(without.turned.angle_between(knot.turned))
}

fn lags_forever(wind: DVec3, drag: f64) -> DVec3 {
    if drag > LEAST_DRAG_THE_WIND_NEEDS {
        wind / drag
    } else {
        DVec3::ZERO
    }
}

impl From<&Particles> for LetsGo {
    fn from(particles: &Particles) -> Self {
        Self {
            plays: particles.plays,
            a_second: f64::from(particles.a_second),
            burst: f64::from(particles.burst),
            let_go: particles.let_go,
            each: 1.0,
            waits: 0.0,
            goes_on: 0.0,
            goes_already: particles.plays && particles.already_going,
            lasts: f64::from(particles.life),
            drag: f64::from(particles.drag),
            tried_again_after: (particles.a_second <= 0.0)
                .then(|| f64::from(particles.life) + SECONDS_BETWEEN_BURSTS_TRIED),
        }
    }
}

impl LetsGo {
    fn going_within(&self, since_it_began: f64, passed: f64) -> f64 {
        let ends_after = if self.goes_on > 0.0 {
            self.waits + self.goes_on
        } else {
            f64::INFINITY
        };

        if since_it_began.is_infinite()
            || (since_it_began >= self.waits && ends_after.is_infinite())
        {
            return passed;
        }

        ((since_it_began + passed).min(ends_after) - since_it_began.max(self.waits)).max(0.0)
    }
}

impl Trail {
    pub fn begun(lets: &LetsGo, stands: Stands, wind: DVec3) -> Self {
        let LetsGo {
            drag, goes_already, ..
        } = *lets;
        let past = lets.lasts + SECONDS_OF_A_STEP * STEPS_KEPT_PAST_A_LIFE;

        let now = Knot {
            seconds: 0.0,
            births: 0.0,
            at: stands.at,
            turned: stands.turned,
            blown: DVec3::ZERO,
            lagging: lags_forever(wind, drag),
        };
        let first = Knot {
            seconds: -past,
            births: if goes_already {
                -past * lets.a_second
            } else {
                0.0
            },
            blown: -wind * past,
            ..now
        };
        let lifted = |knot: Knot| Knot {
            births: knot.births - first.births,
            ..knot
        };

        Self {
            knots: vec![lifted(first), lifted(now)],
            played: goes_already,
            let_go: lets.let_go,
            waiting: Vec::new(),
            since_it_began: goes_already.then_some(f64::INFINITY),
            drag,
            is_tried: false,
            since_a_burst: 0.0,
        }
    }

    pub const fn is_being_tried(&self) -> bool {
        self.is_tried
    }

    pub fn holds_still(&mut self, lets: &LetsGo, stands: Stands, wind: DVec3) {
        let mut begun = Self::begun(lets, stands, wind);

        begun.played = lets.plays;

        if *self != begun {
            *self = begun;
        }
    }

    pub fn is_tried(&mut self, lets: &LetsGo, stands: Stands, wind: DVec3) {
        if !self.is_tried {
            *self = Self {
                played: false,
                since_it_began: None,
                is_tried: true,
                ..Self::begun(lets, stands, wind)
            };
        }

        if lets
            .tried_again_after
            .is_some_and(|after| self.since_a_burst > after)
        {
            self.begins_again();
        }
    }

    pub fn begins_again(&mut self) {
        self.played = false;
        self.since_a_burst = 0.0;
    }

    pub fn goes_on(&mut self, lets: &LetsGo, stands: Stands, wind: DVec3, passed: Duration) {
        let drag = lets.drag;

        self.drags_by(drag, wind);

        let Some(last) = self.knots.last().copied() else {
            return;
        };
        let passed = passed.as_secs_f64();
        let left = (-drag * passed).exp();
        let again = lets.let_go.saturating_sub(self.let_go);
        let starts = lets.plays && !self.played;

        if starts || (again > 0 && lets.goes_on > 0.0) {
            self.since_it_began = Some(0.0);
        } else if lets.plays {
            self.since_it_began.get_or_insert(f64::INFINITY);
        } else if self.played || lets.goes_on <= 0.0 {
            self.since_it_began = None;
        }

        let going = self
            .since_it_began
            .map_or(0.0, |since| lets.going_within(since, passed));
        let births = last.births + lets.a_second * going;

        let mut at_once = 0.0;
        let started = if starts { lets.burst } else { 0.0 };
        let many = f64::from(again) * lets.each + started;

        if lets.waits <= 0.0 {
            at_once += many;
        } else if many > 0.0 && self.waiting.len() < MOST_WAITING {
            self.waiting.push((lets.waits, many));
        }

        for (left, _) in &mut self.waiting {
            *left -= passed;
        }

        at_once += self
            .waiting
            .extract_if(.., |(left, _)| *left <= SECONDS_OF_A_STEP * 0.5)
            .map(|(_, many)| many)
            .sum::<f64>();

        let now = Knot {
            seconds: last.seconds + passed,
            births,
            at: stands.at,
            turned: stands.turned,
            blown: last.blown + wind * passed,
            lagging: last.lagging * left + lags_forever(wind, drag) * (1.0 - left),
        };

        self.since_it_began = self.since_it_began.map(|since| since + passed);
        self.played = lets.plays;
        self.let_go = lets.let_go;
        self.since_a_burst += passed;
        self.takes(now);

        if at_once > 0.0 {
            self.takes(Knot {
                births: now.births + at_once,
                ..now
            });
        }

        self.forgets(now.seconds - lets.lasts);
    }

    fn drags_by(&mut self, drag: f64, wind: DVec3) {
        if drag.to_bits() == self.drag.to_bits() {
            return;
        }

        let lagged_before = self.drag > LEAST_DRAG_THE_WIND_NEEDS;

        for knot in &mut self.knots {
            knot.lagging = if lagged_before && drag > LEAST_DRAG_THE_WIND_NEEDS {
                knot.lagging * (self.drag / drag)
            } else {
                lags_forever(wind, drag)
            };
        }

        self.drag = drag;
    }

    fn takes(&mut self, knot: Knot) {
        if let [.., before, last] = self.knots.as_slice()
            && off_by_leaving_out(before, last, &knot) < HARDLY_OFF
        {
            self.knots.pop();
        }

        self.knots.push(knot);

        if self.knots.len() > MOST_KNOTS {
            self.leaves_out_what_matters_least();
        }
    }

    fn leaves_out_what_matters_least(&mut self) {
        let least = self
            .knots
            .windows(3)
            .map(|around| off_by_leaving_out(&around[0], &around[1], &around[2]))
            .enumerate()
            .min_by(|one, other| one.1.total_cmp(&other.1))
            .map(|(before, _)| before + 1);

        if let Some(least) = least {
            self.knots.remove(least);
        }
    }

    fn forgets(&mut self, until: f64) {
        let until = until - SECONDS_OF_A_STEP * STEPS_KEPT_PAST_A_LIFE;
        let past = self.knots.partition_point(|knot| knot.seconds < until);

        self.knots.drain(..past.saturating_sub(1));

        if let [first, second, ..] = self.knots.as_mut_slice()
            && first.seconds < until
        {
            *first = between(first, second, until);
        }
    }

    pub fn shown(&self, share_of_a_step: f64) -> Vec<Knot> {
        let Some(last) = self.knots.last() else {
            return Vec::new();
        };
        let seconds = last.seconds - SECONDS_OF_A_STEP * (1.0 - share_of_a_step);
        let past = self.knots.partition_point(|knot| knot.seconds <= seconds);
        let mut shown = self.knots[..past].to_vec();

        if let (Some(before), Some(after)) = (self.knots[..past].last(), self.knots.get(past)) {
            shown.push(between(before, after, seconds));
        }

        shown
    }
}
