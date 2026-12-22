use std::{f32::consts::TAU, iter::once};

use glam::{Quat, Vec2, Vec3};

use super::{
    Foot, LEGS, SIDEWAYS, SINKS_IN_A_BREATH, SINKS_STANDING, Stands, moving, rest, smooth,
};
use crate::plain::Swings;

const MOMENTS_A_SECOND: f32 = 240.0;
const SECONDS_BESIDE: f32 = 2.5;
const LEAST_PACE: f32 = 0.05;
const TURNING_IS_AS_GOING: f32 = 0.35;
const PASSED_OVER_AT: f32 = 0.42;
const ON_THE_TOES_FROM: f32 = 0.6;
const NOT_WORTH_A_STEP: f32 = 0.015;
const NOT_WORTH_A_TURN: f32 = 0.04;
const HIGHEST_AT: f32 = 0.8;

const STROLLING: f32 = 0.8;
const WALKING: f32 = 1.4;
const JOGGING: f32 = 3.0;

#[derive(Clone, Copy)]
struct Manner {
    pace: f32,
    strides_a_second: f32,
    on_the_ground: f32,
    lifts: f32,
    tips: f32,
    sinks: f32,
    bounces: f32,
    leans: f32,
    swings: f32,
    elbows: f32,
}

const MANNERS: [Manner; 5] = [
    Manner {
        pace: 0.0,
        strides_a_second: 0.95,
        on_the_ground: 0.66,
        lifts: 0.07,
        tips: 0.0,
        sinks: SINKS_STANDING,
        bounces: 0.0,
        leans: 0.0,
        swings: 0.0,
        elbows: 0.0,
    },
    Manner {
        pace: 0.5,
        strides_a_second: 0.95,
        on_the_ground: 0.66,
        lifts: 0.08,
        tips: 0.1,
        sinks: 0.03,
        bounces: 0.004,
        leans: 0.02,
        swings: 0.15,
        elbows: 0.02,
    },
    Manner {
        pace: WALKING,
        strides_a_second: 1.12,
        on_the_ground: 0.6,
        lifts: 0.1,
        tips: 0.5,
        sinks: 0.06,
        bounces: 0.012,
        leans: 0.05,
        swings: 0.42,
        elbows: 0.1,
    },
    Manner {
        pace: JOGGING,
        strides_a_second: 1.45,
        on_the_ground: 0.36,
        lifts: 0.2,
        tips: 0.6,
        sinks: 0.09,
        bounces: 0.022,
        leans: 0.14,
        swings: 0.6,
        elbows: 0.95,
    },
    Manner {
        pace: 4.5,
        strides_a_second: 1.65,
        on_the_ground: 0.28,
        lifts: 0.3,
        tips: 0.7,
        sinks: 0.1,
        bounces: 0.03,
        leans: 0.2,
        swings: 0.8,
        elbows: 1.2,
    },
];

#[derive(Clone, Copy, Default)]
struct Key {
    at: f32,
    along: f32,
    aside: f32,
    turns: f32,
}

#[derive(Clone, Copy, Default)]
struct Body {
    at: Vec2,
    faces: f32,
    pace: f32,
}

struct Way {
    first: f32,
    bodies: Vec<Body>,
    phases: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Step {
    lifts: f32,
    lands: f32,
    to: Print,
    tips: f32,
    high: f32,
}

#[derive(Clone, Copy)]
struct Print {
    at: Vec2,
    faces: f32,
}

struct Leg {
    first: Print,
    steps: Vec<Step>,
}

impl Manner {
    fn at(pace: f32) -> Self {
        let after = MANNERS
            .iter()
            .position(|manner| manner.pace > pace)
            .unwrap_or(MANNERS.len() - 1);
        let [slower, faster] = [MANNERS[after - 1], MANNERS[after]];

        let share = ((pace - slower.pace) / (faster.pace - slower.pace)).clamp(0.0, 1.0);
        let mix = |of: fn(&Self) -> f32| of(&slower) + (of(&faster) - of(&slower)) * share;

        Self {
            pace,
            strides_a_second: mix(|manner| manner.strides_a_second),
            on_the_ground: mix(|manner| manner.on_the_ground),
            lifts: mix(|manner| manner.lifts),
            tips: mix(|manner| manner.tips),
            sinks: mix(|manner| manner.sinks),
            bounces: mix(|manner| manner.bounces),
            leans: mix(|manner| manner.leans),
            swings: mix(|manner| manner.swings),
            elbows: mix(|manner| manner.elbows),
        }
    }
}

fn asked_at(keys: &[Key], at: f32) -> Key {
    let after = keys.iter().position(|key| key.at > at);

    match after {
        Some(0) => keys[0],
        None => keys.last().copied().unwrap_or_default(),

        Some(after) => {
            let [from, to] = [keys[after - 1], keys[after]];

            let share = smooth((at - from.at) / (to.at - from.at));
            let mix = |from: f32, to: f32| from + (to - from) * share;

            Key {
                at,
                along: mix(from.along, to.along),
                aside: mix(from.aside, to.aside),
                turns: mix(from.turns, to.turns),
            }
        }
    }
}

fn ahead(faces: f32) -> Vec2 {
    Vec2::from(faces.sin_cos())
}

fn aside(faces: f32) -> Vec2 {
    let (sine, cosine) = faces.sin_cos();

    Vec2::new(cosine, -sine)
}

impl Way {
    fn of(keys: &[Key], seconds: f32, leads: usize) -> Self {
        let first = -SECONDS_BESIDE;
        let count = ((seconds + 2.0 * SECONDS_BESIDE) * MOMENTS_A_SECOND) as usize;
        let passed = MOMENTS_A_SECOND.recip();
        let begins = ((SECONDS_BESIDE * MOMENTS_A_SECOND) as usize).min(count);

        let mut bodies = Vec::with_capacity(count + 1);
        let mut phases = Vec::with_capacity(count + 1);
        let mut body = Body::default();
        let mut phase = 0.0;

        for moment in 0..=count {
            let asked = asked_at(keys, first + moment as f32 * passed);
            let turns = asked.turns.to_radians();

            body.pace =
                Vec2::new(asked.along, asked.aside).length() + turns.abs() * TURNING_IS_AS_GOING;
            bodies.push(body);
            phases.push(phase);

            let midway = body.faces + turns * passed / 2.0;

            body.at += (ahead(midway) * asked.along + aside(midway) * asked.aside) * passed;
            body.faces += turns * passed;
            phase += Manner::at(body.pace).strides_a_second * passed;
        }

        let origin = bodies[begins];

        for body in &mut bodies {
            let apart = body.at - origin.at;

            body.at = Vec2::new(
                apart.dot(aside(origin.faces)),
                apart.dot(ahead(origin.faces)),
            );
            body.faces -= origin.faces;
        }

        let set_off = bodies
            .iter()
            .position(|body| body.pace > LEAST_PACE)
            .unwrap_or(begins);
        let is_going_already = set_off == 0;

        let off_by = if is_going_already {
            0.5 * leads as f32 - phases[begins]
        } else {
            Manner::at(0.0).on_the_ground + 0.5 * leads as f32 - phases[set_off]
        };

        for phase in &mut phases {
            *phase += off_by + 8.0;
        }

        Self {
            first,
            bodies,
            phases,
        }
    }

    fn moment(&self, at: f32) -> usize {
        (((at - self.first) * MOMENTS_A_SECOND).round().max(0.0) as usize)
            .min(self.bodies.len() - 1)
    }

    fn body(&self, at: f32) -> Body {
        self.bodies[self.moment(at)]
    }

    fn print(&self, leg: usize, at: f32) -> Print {
        let body = self.body(at);

        Print {
            at: body.at + aside(body.faces) * rest(LEGS[leg][2]).x,
            faces: body.faces,
        }
    }

    fn leg(&self, leg: usize) -> Leg {
        let at = |moment: usize| self.first + moment as f32 / MOMENTS_A_SECOND;
        let phase = |moment: usize| self.phases[moment] + 0.5 * leg as f32;
        let is_down = |moment: usize| {
            phase(moment).fract() < Manner::at(self.bodies[moment].pace).on_the_ground
        };

        let last = self.bodies.len() - 1;
        let mut turns = Vec::new();

        for moment in 1..=last {
            if is_down(moment) != is_down(moment - 1) {
                turns.push(moment);
            }
        }

        if turns.first().is_some_and(|first| is_down(*first)) {
            turns.remove(0);
        }

        let first = self.print(leg, self.first);
        let mut stands = first;
        let mut steps = Vec::new();

        for (index, lifts) in turns.iter().copied().enumerate().step_by(2) {
            let Some(lands) = turns.get(index + 1).copied() else {
                break;
            };
            let leaves = turns.get(index + 2).copied().unwrap_or(last);

            let over = at(lands) + (at(leaves) - at(lands)) * PASSED_OVER_AT;
            let to = self.print(leg, over);

            if to.at.distance(stands.at) < NOT_WORTH_A_STEP
                && (to.faces - stands.faces).abs() < NOT_WORTH_A_TURN
            {
                continue;
            }

            let manner = Manner::at(self.bodies[(lifts + lands) / 2].pace);

            steps.push(Step {
                lifts: at(lifts),
                lands: at(lands),
                to,
                tips: Manner::at(self.bodies[lifts].pace).tips,
                high: manner.lifts,
            });
            stands = to;
        }

        Leg { first, steps }
    }

    fn stands(&self, legs: &[Leg; 2], at: f32) -> Stands {
        let body = self.body(at);
        let manner = Manner::at(body.pace);

        let phase = self.phases[self.moment(at)];
        let swing = manner.swings * ((phase - 0.1) * TAU).cos();
        let bounce = manner.bounces * ((phase * 2.0 + 0.6 - manner.on_the_ground) * TAU).cos();
        let breath = SINKS_IN_A_BREATH * (body.pace / WALKING).min(1.0);

        Stands {
            sinks: manner.sinks + bounce + breath,
            along: body.at.y,
            aside: body.at.x,
            turned: body.faces,
            feet: [legs[0].stands(0, at), legs[1].stands(1, at)],
            swing: [-swing, swing],
            leans: manner.leans,
            elbows: [manner.elbows; 2],
            ..Stands::default()
        }
    }
}

fn tipped_on_its_toes(leg: usize, print: Print, tips: f32) -> Foot {
    let [ankle, toes] = [rest(LEGS[leg][2]), rest(LEGS[leg][2] + 1)];
    let turned = Quat::from_rotation_y(print.faces);
    let under = Vec3::new(print.at.x, 0.0, print.at.y);

    Foot {
        ankle: under
            + turned
                * (toes.with_x(0.0) + Quat::from_rotation_x(tips) * (ankle - toes).with_x(0.0)),
        turned: print.faces,
        tipped: tips,
    }
}

impl Leg {
    fn stands(&self, leg: usize, at: f32) -> Foot {
        let after = self.steps.partition_point(|step| step.lifts <= at);
        let from = |step: usize| {
            step.checked_sub(1)
                .map_or(self.first, |before| self.steps[before].to)
        };

        if let Some(step) = after.checked_sub(1).map(|step| self.steps[step])
            && at < step.lands
        {
            let share = (at - step.lifts) / (step.lands - step.lifts);
            let left = tipped_on_its_toes(leg, from(after - 1), step.tips);
            let lands = tipped_on_its_toes(leg, step.to, 0.0);

            let along = smooth(share);
            let up = step.high * (share.powf(HIGHEST_AT) * TAU / 2.0).sin().max(0.0).powi(2);

            return Foot {
                ankle: left.ankle.lerp(lands.ankle, along) + Vec3::Y * up,
                turned: left.turned + (lands.turned - left.turned) * along,
                tipped: step.tips * (1.0 - share).powi(2) * (1.0 - 1.6 * share),
            };
        }

        let landed = after
            .checked_sub(1)
            .map_or(f32::NEG_INFINITY, |step| self.steps[step].lands);
        let tips = self
            .steps
            .get(after)
            .filter(|_| landed.is_finite())
            .map_or(0.0, |next| {
                let since = (at - landed) / (next.lifts - landed);
                let up = ((since - ON_THE_TOES_FROM) / (1.0 - ON_THE_TOES_FROM)).clamp(0.0, 1.0);

                next.tips * up * up
            });

        tipped_on_its_toes(leg, from(after), tips)
    }
}

fn roams(name: &'static str, seconds: f32, leads: usize, keys: &[Key]) -> Swings {
    let way = Way::of(keys, seconds, leads);
    let legs = [way.leg(0), way.leg(1)];

    moving(name, seconds, |share| way.stands(&legs, share * seconds))
}

fn steadily(name: &'static str, along: f32, aside: f32, turns: f32, strides: f32) -> Swings {
    let key = Key {
        at: 0.0,
        along,
        aside,
        turns,
    };
    let pace = Vec2::new(along, aside).length() + turns.to_radians().abs() * TURNING_IS_AS_GOING;

    roams(name, strides / Manner::at(pace).strides_a_second, 0, &[key])
}

const fn goes(at: f32, along: f32) -> Key {
    Key {
        at,
        along,
        aside: 0.0,
        turns: 0.0,
    }
}

const fn turning(at: f32, along: f32, turns: f32) -> Key {
    Key {
        at,
        along,
        aside: 0.0,
        turns,
    }
}

fn turned_through(
    degrees: f32,
    [from, to]: [f32; 2],
    [before, within, after]: [f32; 3],
) -> Vec<Key> {
    let halfway = (from + to) / 2.0;
    let fastest = degrees / ((to - from) / 2.0);

    vec![
        turning(from, before, 0.0),
        turning(halfway, within, fastest),
        turning(to, after, 0.0),
    ]
}

const LEFT_AND_RIGHT: [f32; 2] = SIDEWAYS;

fn sided(
    names: [&'static str; 2],
    made: impl Fn(&'static str, usize, f32) -> Swings,
) -> Vec<Swings> {
    names
        .into_iter()
        .zip(LEFT_AND_RIGHT)
        .enumerate()
        .map(|(side, (name, sign))| made(name, side, sign))
        .collect()
}

fn round_and_round() -> Vec<Swings> {
    let steady = [
        steadily("stroll", STROLLING, 0.0, 0.0, 2.0),
        steadily("walk", WALKING, 0.0, 0.0, 2.0),
        steadily("jog", JOGGING, 0.0, 0.0, 2.0),
        steadily("walk back", -STROLLING, 0.0, 0.0, 2.0),
    ];
    let circling = [
        (["walk left", "walk right"], WALKING, 45.0),
        (["walk hard left", "walk hard right"], WALKING, 110.0),
        (["jog left", "jog right"], JOGGING, 70.0),
        (["jog hard left", "jog hard right"], JOGGING, 140.0),
    ];
    let sidestepping = sided(["step left", "step right"], |name, _, sign| {
        steadily(name, 0.0, 0.7 * sign, 0.0, 2.0)
    });

    steady
        .into_iter()
        .chain(circling.into_iter().flat_map(|(names, pace, turns)| {
            sided(names, move |name, _, sign| {
                steadily(name, pace, 0.0, turns * sign, 2.0)
            })
        }))
        .chain(sidestepping)
        .collect()
}

fn from_pace_to_pace() -> Vec<Swings> {
    let changes = [
        (["set off left", "set off right"], [0.0, WALKING], 0.6, 0.45),
        (["halt left", "halt right"], [WALKING, 0.0], 0.5, 0.5),
        (
            ["halt in passing left", "halt in passing right"],
            [WALKING, 0.0],
            0.78,
            0.5,
        ),
        (
            ["stroll off left", "stroll off right"],
            [0.0, STROLLING],
            0.6,
            0.35,
        ),
        (["stop left", "stop right"], [STROLLING, 0.0], 0.5, 0.4),
        (["dash left", "dash right"], [0.0, JOGGING], 0.6, 0.7),
        (["pull up left", "pull up right"], [JOGGING, 0.0], 0.5, 0.7),
        (
            ["break into a jog left", "break into a jog right"],
            [WALKING, JOGGING],
            0.5,
            0.5,
        ),
        (
            ["slow to a walk left", "slow to a walk right"],
            [JOGGING, WALKING],
            0.5,
            0.5,
        ),
    ];

    changes
        .into_iter()
        .flat_map(|(names, [from, to], begins, over)| {
            sided(names, move |name, side, _| {
                let after = if to > 0.0 { 0.8 } else { 1.4 };

                roams(
                    name,
                    begins + over + after,
                    side,
                    &[goes(begins, from), goes(begins + over, to)],
                )
            })
        })
        .collect()
}

fn turning_about() -> Vec<Swings> {
    let turns = [
        (["turn left", "turn right"], 90.0, 0.8, [0.0; 3]),
        (
            ["turn about left", "turn about right"],
            180.0,
            1.2,
            [0.0; 3],
        ),
        (
            ["set off to the left", "set off to the right"],
            90.0,
            0.7,
            [0.0, 0.7, WALKING],
        ),
        (
            ["set off behind left", "set off behind right"],
            180.0,
            1.0,
            [0.0, 0.4, WALKING],
        ),
        (
            ["corner left", "corner right"],
            90.0,
            0.7,
            [WALKING, 0.9, WALKING],
        ),
        (
            ["walk about left", "walk about right"],
            180.0,
            1.0,
            [WALKING, 0.3, WALKING],
        ),
        (
            ["jog a corner left", "jog a corner right"],
            90.0,
            0.6,
            [JOGGING, 2.0, JOGGING],
        ),
        (
            ["jog about left", "jog about right"],
            180.0,
            1.0,
            [JOGGING, 0.5, JOGGING],
        ),
    ];

    turns
        .into_iter()
        .flat_map(|(names, degrees, over, paces)| {
            sided(names, move |name, side, sign| {
                let begins = if paces[0] > 0.0 { 0.5 } else { 0.6 };
                let after = if paces[2] > 0.0 { 0.6 } else { 1.3 };

                roams(
                    name,
                    begins + over + after,
                    side,
                    &turned_through(degrees * sign, [begins, begins + over], paces),
                )
            })
        })
        .collect()
}

pub fn clips() -> Vec<Swings> {
    once(round_and_round())
        .chain([from_pace_to_pace(), turning_about()])
        .flatten()
        .collect()
}
