use std::time::Duration;

use bevy_ecs::component::Component;
use glam::{DVec3, Quat};
use laurus_render::{Knot, MOST_KNOTS};
use laurus_scene::Particles;

use crate::game::STEP;

const HARDLY_OFF: f64 = 1e-4;
const LEAST_DRAG_THE_WIND_NEEDS: f64 = 1e-2;
const STEPS_KEPT_PAST_A_LIFE: f64 = 2.0;
const SECONDS_OF_A_STEP: f64 = STEP.as_secs_f64();

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stands {
    pub at: DVec3,
    pub turned: Quat,
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Trail {
    knots: Vec<Knot>,
    played: bool,
    let_go: u32,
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

impl Trail {
    pub fn begun(particles: &Particles, stands: Stands, wind: DVec3) -> Self {
        let drag = f64::from(particles.drag);
        let goes_already = particles.plays && particles.already_going;
        let past = f64::from(particles.life) + SECONDS_OF_A_STEP * STEPS_KEPT_PAST_A_LIFE;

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
                -past * f64::from(particles.a_second)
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
            let_go: particles.let_go,
            drag,
            is_tried: false,
            since_a_burst: 0.0,
        }
    }

    pub const fn is_being_tried(&self) -> bool {
        self.is_tried
    }

    pub fn holds_still(&mut self, particles: &Particles, stands: Stands, wind: DVec3) {
        let mut begun = Self::begun(particles, stands, wind);

        begun.played = particles.plays;

        if *self != begun {
            *self = begun;
        }
    }

    pub fn is_tried(&mut self, particles: &Particles, stands: Stands, wind: DVec3, between: f64) {
        if !self.is_tried {
            *self = Self {
                played: false,
                is_tried: true,
                ..Self::begun(particles, stands, wind)
            };
        }

        let has_none = particles.a_second <= 0.0;

        if has_none && self.since_a_burst > f64::from(particles.life) + between {
            self.played = false;
            self.since_a_burst = 0.0;
        }
    }

    pub fn goes_on(
        &mut self,
        particles: &Particles,
        stands: Stands,
        wind: DVec3,
        passed: Duration,
    ) {
        let drag = f64::from(particles.drag);

        self.drags_by(drag, wind);

        let Some(last) = self.knots.last().copied() else {
            return;
        };
        let passed = passed.as_secs_f64();
        let left = (-drag * passed).exp();
        let rate = if particles.plays {
            f64::from(particles.a_second)
        } else {
            0.0
        };

        let starts = particles.plays && !self.played;
        let at_once = f64::from(particles.let_go.saturating_sub(self.let_go))
            + if starts {
                f64::from(particles.burst)
            } else {
                0.0
            };

        let now = Knot {
            seconds: last.seconds + passed,
            births: last.births + rate * passed,
            at: stands.at,
            turned: stands.turned,
            blown: last.blown + wind * passed,
            lagging: last.lagging * left + lags_forever(wind, drag) * (1.0 - left),
        };

        self.played = particles.plays;
        self.let_go = particles.let_go;
        self.since_a_burst += passed;
        self.takes(now);

        if at_once > 0.0 {
            self.takes(Knot {
                births: now.births + at_once,
                ..now
            });
        }

        self.forgets(now.seconds - f64::from(particles.life));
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
