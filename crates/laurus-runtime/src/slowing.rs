use std::time::Duration;

use bevy_ecs::{resource::Resource, world::World};
use laurus_scene::Clock;
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};

use crate::{game::pace_within_bounds, net::Net};

const MOST_SECONDS: f64 = 60.0;
const MOST_AT_ONCE: usize = 16;
const LONGEST_PIECE: f64 = 0.004;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Goes {
    There,
    Holds,
    Back { over: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Slowed {
    to: f64,
    eases: f64,
    depth: f64,
    held_for: f64,
    goes: Goes,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Slowing(Vec<Slowed>);

fn eased(depth: f64) -> f64 {
    depth * depth * (3.0 - 2.0 * depth)
}

fn finite(call: &Call<'_>, index: usize) -> Result<f64, Refusal> {
    Some(call.number(index)?)
        .filter(|number| number.is_finite())
        .ok_or_else(|| call.refusal(index, Takes::Number))
}

fn moved_over(seconds: f64, over: f64) -> f64 {
    if over > 0.0 { seconds / over } else { 1.0 }
}

impl Slowed {
    fn until_it_turns(&self) -> f64 {
        match self.goes {
            Goes::There => (1.0 - self.depth) * self.eases,
            Goes::Holds => self.held_for,
            Goes::Back { over } => self.depth * over,
        }
    }

    fn depth_in(&self, seconds: f64) -> f64 {
        match self.goes {
            Goes::There => (self.depth + moved_over(seconds, self.eases)).min(1.0),
            Goes::Holds => 1.0,
            Goes::Back { over } => (self.depth - moved_over(seconds, over)).max(0.0),
        }
    }

    fn pace_in(&self, seconds: f64) -> f64 {
        1.0 + (self.to - 1.0) * eased(self.depth_in(seconds))
    }

    fn goes_on(&mut self, seconds: f64) {
        let turns = seconds >= self.until_it_turns();

        self.goes = match self.goes {
            Goes::There if turns => {
                self.depth = 1.0;

                Goes::Holds
            }

            Goes::Holds if turns => Goes::Back { over: self.eases },

            Goes::Holds => {
                self.held_for -= seconds;

                Goes::Holds
            }

            Goes::Back { .. } if turns => {
                self.depth = 0.0;

                self.goes
            }

            goes => {
                self.depth = self.depth_in(seconds);

                goes
            }
        };
    }

    fn settles(&mut self) {
        while !self.is_over() && self.until_it_turns() <= 0.0 {
            self.goes_on(0.0);
        }
    }

    fn is_over(&self) -> bool {
        matches!(self.goes, Goes::Back { .. }) && self.depth <= 0.0
    }
}

impl Slowing {
    fn slows(&mut self, to: f64, seconds: f64, eases: f64) {
        let [seconds, eases] = [seconds, eases].map(|seconds| seconds.clamp(0.0, MOST_SECONDS));
        let to = to.clamp(0.0, 1.0);

        if to >= 1.0 {
            for slowed in &mut self.0 {
                slowed.goes = Goes::Back { over: eases };
            }

            self.settles();

            return;
        }

        let asked_before = self
            .0
            .iter_mut()
            .find(|slowed| slowed.to == to && slowed.eases == eases);

        match asked_before {
            Some(slowed) => {
                let left = match slowed.goes {
                    Goes::There | Goes::Holds => slowed.held_for,
                    Goes::Back { .. } => 0.0,
                };

                slowed.held_for = left.max(seconds);
                slowed.goes = Goes::There;
            }

            None => self.0.push(Slowed {
                to,
                eases,
                depth: 0.0,
                held_for: seconds,
                goes: Goes::There,
            }),
        }

        if self.0.len() > MOST_AT_ONCE {
            self.0.sort_by(|one, other| one.to.total_cmp(&other.to));
            self.0.truncate(MOST_AT_ONCE);
        }

        self.settles();
    }

    fn settles(&mut self) {
        for slowed in &mut self.0 {
            slowed.settles();
        }

        self.0.retain(|slowed| !slowed.is_over());
    }

    fn pace(&self) -> f64 {
        self.pace_in(0.0)
    }

    fn pace_in(&self, seconds: f64) -> f64 {
        self.0
            .iter()
            .map(|slowed| slowed.pace_in(seconds))
            .fold(1.0, f64::min)
    }

    fn passes_in_a_stretch(&self, stretch: f64) -> f64 {
        let pieces = (stretch / LONGEST_PIECE).ceil().max(1.0) as u32;
        let piece = stretch / f64::from(pieces);

        (0..pieces)
            .map(|index| {
                let from = f64::from(index) * piece;
                let [first, middle, last] =
                    [0.0, 0.5, 1.0].map(|share| self.pace_in(from + piece * share));

                (first + 4.0 * middle + last) / 6.0 * piece
            })
            .sum()
    }

    fn goes_on(&mut self, passed: Duration) -> f32 {
        if self.0.is_empty() {
            return 1.0;
        }

        let mut left = passed.as_secs_f64();
        let mut went = 0.0;

        if left <= 0.0 {
            return self.pace() as f32;
        }

        while left > 0.0 && !self.0.is_empty() {
            let stretch = self
                .0
                .iter()
                .map(Slowed::until_it_turns)
                .fold(left, f64::min);

            went += self.passes_in_a_stretch(stretch);
            left -= stretch;

            for slowed in &mut self.0 {
                slowed.goes_on(stretch);
            }

            self.settles();
        }

        ((went + left) / passed.as_secs_f64()) as f32
    }
}

pub fn slows_by_now(world: &mut World, passed: Duration) -> f32 {
    let everybody_goes_at_one_pace = world.contains_resource::<Net>();
    let mut slowing = world.resource_mut::<Slowing>();

    if everybody_goes_at_one_pace {
        slowing.0.clear();
    }

    slowing.goes_on(passed)
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "slow_down",
        takes: &[
            ("to", Takes::Number),
            ("seconds", Takes::Number),
            ("eases", Takes::Number),
        ],
        gives: Gives::Flag,
        refuses: &[],
        says: "Slows the world, and stops it at 0, to so many times its usual pace for so many seconds of the person's own time, eased there and back over so many more each way, and says whether it does: over the network everybody goes at one pace and it does not. Of several asked at once the slowest holds, and asking for 1 ends them all.",
        example: "slow_down(0.0, 0.06, 0.0);\nslow_down(0.3, 1.5, 0.2);",
        does: |world, call| {
            let [to, seconds, eases] = [finite(call, 0)?, finite(call, 1)?, finite(call, 2)?];

            if world.contains_resource::<Net>() {
                return Ok(Said::Flag(false));
            }

            world.resource_mut::<Slowing>().slows(to, seconds, eases);

            Ok(Said::Flag(true))
        },
    },
    Verb {
        name: "pace",
        takes: &[],
        gives: Gives::Number,
        refuses: &[],
        says: "How fast the world goes beside the person's own time: 1 as it usually does, less while it is slowed and 0 while it is stopped or paused.",
        example: "if pace() < 1.0 {\n    print(\"the world is slowed\");\n}",
        does: |world, _| {
            let clock = world.resource::<Clock>();

            let pace = if clock.is_paused {
                0.0
            } else {
                f64::from(pace_within_bounds(clock.pace)) * world.resource::<Slowing>().pace()
            };

            Ok(Said::Number(pace))
        },
    },
];

#[cfg(test)]
mod tests;
