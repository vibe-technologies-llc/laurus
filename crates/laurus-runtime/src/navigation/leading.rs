use glam::{DVec2, DVec3};
use laurus_navigation::{Able, By, Link};
use laurus_physics::{Doing, Walking};

use super::{riding::Ride, roping::Roping};

const DONE_WITHIN: f64 = 0.25;
const NEAR_A_RUN_UP_WITHIN: f64 = 0.15;
const LEAPS_PAST_THE_START_BY: f64 = 0.05;
const MORE_THAN_A_STEP: f64 = 0.1;
const LEAST_PACE_TO_VAULT: f64 = 2.6;
const FASTEST_OFF_AN_EDGE: f64 = 1.8;
const SLOWS_ABOVE_A_LANDING_WITHIN_SECONDS: f64 = 0.35;
const SECONDS_ALLOWED_AT_LEAST: f64 = 4.0;
const TIMES_AS_LONG_AS_IT_SHOULD_TAKE: f64 = 3.0;
const SHARE_OF_A_PACE_CLIMBED: f64 = 0.5;
const LEAST_PACE_RECKONED_WITH: f64 = 0.2;
const IN_FRONT_OF_A_LADDER_WITHIN: f64 = 0.1;
const OFF_A_LADDER_WITHIN: f64 = 0.15;
const OFF_A_LADDER_COME_DOWN_WITHIN: f64 = 0.03;
const STEPS_UP_OFF_A_LADDER_COME_DOWN_WITHIN: f64 = 0.1;
const STRAIGHT_DOWN_WITHIN: f64 = 0.1;
const DROPS_THROUGH: f32 = 0.01;

#[derive(Clone, Copy, Debug)]
pub struct Led {
    pub link: Link,
    runs_up_from: Option<DVec3>,
    seconds: f64,
    has_leapt: bool,
    is_given_up: bool,
    pub ride: Option<Ride>,
    pub roping: Option<Roping>,
}

pub struct Leads<'a> {
    pub able: &'a Able,
    pub speed: f64,
    pub step: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    On {
        wanted: DVec2,
        climbs: f64,
        leaps: f32,
    },
    Across,
    Back,
    Astray,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

impl Led {
    pub fn over(link: Link, runs_up_from: Option<DVec3>) -> Self {
        Self {
            link,
            runs_up_from,
            seconds: 0.0,
            has_leapt: false,
            is_given_up: false,
            ride: None,
            roping: None,
        }
    }

    pub fn by_lift(link: Link, ride: Ride) -> Self {
        Self {
            ride: Some(ride),
            ..Self::over(link, None)
        }
    }

    pub fn by_rope(link: Link, roping: Roping) -> Self {
        Self {
            roping: Some(roping),
            ..Self::over(link, None)
        }
    }

    pub fn takes_ropes(&self) -> bool {
        self.roping.is_some_and(|roping| !roping.lets_ropes_be())
    }

    pub fn needs_a_run_up(link: &Link) -> bool {
        let is_up_an_edge = link.by == By::Leap && link.over > link.rises().max(0.0);

        matches!(link.by, By::Leap | By::Vault) && !is_up_an_edge
    }

    pub fn faces(&self) -> DVec2 {
        if self.link.by == By::Climb && self.link.rises() < 0.0 {
            -self.link.along()
        } else {
            self.link.along()
        }
    }

    fn turns_back(&mut self) {
        self.link = Link {
            from: self.link.to,
            to: self.link.from,
            ..self.link
        };
        self.seconds = 0.0;
        self.is_given_up = true;
    }

    fn seconds_allowed(&self, speed: f64) -> f64 {
        let pace = speed.max(LEAST_PACE_RECKONED_WITH);
        let climbs = if self.link.by == By::Climb {
            self.link.rises().abs() / SHARE_OF_A_PACE_CLIMBED
        } else {
            0.0
        };

        SECONDS_ALLOWED_AT_LEAST
            + (self.link.along().length() + climbs) / pace * TIMES_AS_LONG_AS_IT_SHOULD_TAKE
    }

    fn pace(&self, feet: DVec3, walking: &Walking, leads: &Leads<'_>) -> f64 {
        let left = flat(self.link.to).distance(flat(feet));

        match self.link.by {
            By::Walk | By::Door | By::Climb | By::Lift | By::Rope | By::Passage => leads.speed,

            By::Drop if walking.stands => leads.speed.min(FASTEST_OFF_AN_EDGE),

            By::Drop => leads
                .speed
                .min(FASTEST_OFF_AN_EDGE)
                .min(left / SLOWS_ABOVE_A_LANDING_WITHIN_SECONDS),

            By::Vault => leads.able.runs.max(LEAST_PACE_TO_VAULT),

            By::Leap if walking.stands => leads
                .able
                .pace_of_a_leap(&self.link)
                .unwrap_or(leads.able.runs),

            By::Leap => leads
                .able
                .seconds_in_the_air(walking.goes().y.max(0.0), self.link.to.y - feet.y)
                .map_or(leads.able.runs, |seconds| {
                    (left / seconds.max(f64::EPSILON)).min(leads.able.runs)
                }),
        }
    }

    fn climbs_in_front(&self, at: f64, feet: DVec3, walking: &Walking, leads: &Leads<'_>) -> Goes {
        let to = self.link.to;
        let hangs = walking.does() == Doing::Climbing;
        let left = to.y - feet.y;

        let across = |x: f64| Goes::On {
            wanted: DVec2::X * (x - feet.x).signum() * leads.speed,
            climbs: 0.0,
            leaps: 0.0,
        };
        let climbing = |up: f64| Goes::On {
            wanted: DVec2::ZERO,
            climbs: up * leads.speed,
            leaps: 0.0,
        };

        if hangs {
            let gets_off = if self.link.rises() < 0.0 {
                (-OFF_A_LADDER_COME_DOWN_WITHIN..=STEPS_UP_OFF_A_LADDER_COME_DOWN_WITHIN)
                    .contains(&left)
            } else {
                (0.0..=OFF_A_LADDER_WITHIN).contains(&-left)
            };

            return if gets_off {
                across(to.x)
            } else {
                climbing(left.signum())
            };
        }

        if !walking.stands {
            return climbing(1.0);
        }

        if (at - feet.x).abs() > IN_FRONT_OF_A_LADDER_WITHIN {
            return across(at);
        }

        climbing(self.link.rises().signum())
    }

    pub fn goes(
        &mut self,
        feet: DVec3,
        walking: &Walking,
        leads: &Leads<'_>,
        seconds: f64,
    ) -> Goes {
        self.seconds += seconds;

        let Link { from, to, by, .. } = self.link;
        let along = self.link.along();

        let gone = (flat(feet) - flat(from)).dot(along.normalize_or_zero());

        let is_level_with = |at: DVec3| (feet.y - at.y).abs() <= leads.step + MORE_THAN_A_STEP;
        let is_there = gone >= along.length() - DONE_WITHIN && is_level_with(to);

        if walking.stands && is_there && self.runs_up_from.is_none() {
            return Goes::Across;
        }

        let is_below_both = feet.y < from.y.min(to.y) - leads.step - MORE_THAN_A_STEP;
        let fell = by != By::Climb && walking.stands && is_below_both;

        if fell || self.seconds > self.seconds_allowed(leads.speed) {
            if by != By::Climb || self.is_given_up {
                return Goes::Astray;
            }

            self.turns_back();
        }

        if let Some(back) = self.runs_up_from {
            let left = flat(back) - flat(feet);

            if left.length() > NEAR_A_RUN_UP_WITHIN {
                return Goes::On {
                    wanted: left.normalize_or_zero() * leads.speed,
                    climbs: 0.0,
                    leaps: 0.0,
                };
            }

            self.runs_up_from = None;
        }

        if let Some(at) = self.link.in_front_at {
            return self.climbs_in_front(at, feet, walking, leads);
        }

        if by == By::Drop && along.length() < STRAIGHT_DOWN_WITHIN {
            return Goes::On {
                wanted: DVec2::ZERO,
                climbs: -leads.speed,
                leaps: if walking.stands { DROPS_THROUGH } else { 0.0 },
            };
        }

        let toward = flat(self.link.to) - flat(feet);
        let wanted = toward.normalize_or_zero() * self.pace(feet, walking, leads);
        let leaps_now = by == By::Leap
            && walking.does() == Doing::OnFoot
            && !self.has_leapt
            && gone >= LEAPS_PAST_THE_START_BY.min(along.length() / 2.0);

        self.has_leapt |= leaps_now;

        Goes::On {
            wanted,
            climbs: 0.0,
            leaps: if leaps_now {
                leads.able.leaps as f32
            } else {
                0.0
            },
        }
    }
}
