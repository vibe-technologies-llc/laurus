use std::{cell::Cell, f64::consts::TAU};

use glam::DVec3;
use laurus_audio::{Bands, Bent};
use laurus_physics::{Hearing, Stopped};

use super::{BANDS_HEARD_AT, Medium, PAST_A_FACE, SHORT_OF_THE_EARS, bands};

const MOST_CROSSED: usize = 4;
const WAYS_ROUND: usize = 8;
const FARTHEST_ROUND: f64 = 10.0;
const FIRST_STEP_ROUND: f64 = 0.25;
const MOST_PASSED_ON_THE_WAY_ROUND: usize = 4;
const TIMES_HALVED: usize = 7;
const WIDEST_OPENING: f64 = 1.5;
const MOST_LOST_ROUND_AN_EDGE: f64 = 24.0;
const SQUARE_ENOUGH_TO_NARROW: f64 = 0.3;
const AS_GOOD_AS_ALONGSIDE: f64 = 0.01;
const SHARE_THAT_STILL_NARROWS: f64 = 0.7;
const LEAST_TOLD_APART: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reached {
    pub passes: Bands,
    pub bent: Option<Bent>,
}

struct Way<'a> {
    medium: Medium,
    hearing: &'a Hearing<'a>,
    from: DVec3,
    ears: DVec3,
    toward: DVec3,
    straight: f64,
    widest: f64,
}

#[derive(Clone, Copy)]
struct Aside {
    middle: DVec3,
    along: DVec3,
}

impl Aside {
    fn by(&self, offset: f64) -> DVec3 {
        self.middle + self.along * offset
    }
}

impl Reached {
    pub const OPEN: Self = Self {
        passes: Bands::OPEN,
        bent: None,
    };
}

fn kept_round(medium: Medium, farther_by: f64) -> [f64; 3] {
    BANDS_HEARD_AT.map(|heard_at| {
        let fresnel = 2.0 * farther_by * heard_at / medium.sound_goes();
        let lost = (10.0 * (3.0 + 20.0 * fresnel).log10()).min(MOST_LOST_ROUND_AN_EDGE);

        10.0_f64.powf(-lost / 20.0)
    })
}

fn halved(clear_of_it: f64, within_it: f64, is_within: impl Fn(f64) -> bool) -> f64 {
    let (mut clear, mut within) = (clear_of_it, within_it);

    for _ in 0..TIMES_HALVED {
        let between = f64::midpoint(clear, within);

        if is_within(between) {
            within = between;
        } else {
            clear = between;
        }
    }

    clear
}

impl<'a> Way<'a> {
    fn between(medium: Medium, hearing: &'a Hearing<'a>, from: DVec3, ears: DVec3) -> Option<Self> {
        let way = ears - from;
        let straight = way.length();

        (straight > SHORT_OF_THE_EARS).then(|| Self {
            medium,
            hearing,
            from,
            ears,
            toward: way / straight,
            straight,
            widest: WIDEST_OPENING.min(straight / 2.0),
        })
    }

    fn across(&self) -> [DVec3; 2] {
        let level = self
            .toward
            .cross(DVec3::Y)
            .try_normalize()
            .unwrap_or_else(|| self.toward.any_orthonormal_vector());

        [level, level.cross(self.toward)]
    }

    fn just_past(&self, at: DVec3) -> DVec3 {
        at + self.toward * PAST_A_FACE
    }

    fn stopped_by_way_of(&self, at: DVec3) -> Option<Stopped> {
        self.hearing
            .stopped_between(self.from, self.just_past(at), 0.0)
            .or_else(|| {
                self.hearing
                    .stopped_between(at, self.ears, SHORT_OF_THE_EARS)
            })
    }

    fn is_shadowed_by(&self, stopped: &Stopped, at: DVec3) -> bool {
        self.hearing
            .is_stopped_by(stopped, self.from, self.just_past(at))
            || self.hearing.is_stopped_by(stopped, at, self.ears)
    }

    fn told_apart_across(&self, depth: f64) -> [f64; 3] {
        BANDS_HEARD_AT.map(|heard_at| {
            (self.medium.sound_goes() / heard_at * depth * (self.straight - depth) / self.straight)
                .max(LEAST_TOLD_APART)
                .sqrt()
                .min(self.widest)
        })
    }

    fn depth_of(&self, at: DVec3) -> f64 {
        (at - self.from).dot(self.toward).clamp(0.0, self.straight)
    }

    fn narrowed_from(&self, by_way_of: DVec3, depth: f64) -> f64 {
        let turns_at = self.depth_of(by_way_of);

        if depth <= turns_at {
            depth / turns_at.max(f64::EPSILON)
        } else {
            (self.straight - depth) / (self.straight - turns_at).max(f64::EPSILON)
        }
    }

    fn end_of_the_shadow(&self, of: &Stopped, aside: &Aside, begins: f64) -> Option<f64> {
        let mut within = begins;
        let mut step = FIRST_STEP_ROUND;

        while within < FARTHEST_ROUND {
            let next = (within + step).min(FARTHEST_ROUND);

            if !self.is_shadowed_by(of, aside.by(next)) {
                return Some(halved(next, within, |offset| {
                    self.is_shadowed_by(of, aside.by(offset))
                }));
            }

            within = next;
            step *= 2.0;
        }

        None
    }

    fn edge(&self, first: &Stopped, aside: &Aside) -> Option<f64> {
        let mut stopped = *first;
        let mut offset = 0.0;

        for _ in 0..MOST_PASSED_ON_THE_WAY_ROUND {
            offset = self.end_of_the_shadow(&stopped, aside, offset)?;

            match self.stopped_by_way_of(aside.by(offset)) {
                None => return Some(offset),
                Some(another) => stopped = another,
            }
        }

        None
    }

    fn open_beside(&self, by_way_of: DVec3, along: DVec3) -> [f64; 3] {
        const ALL_OF_IT: [f64; 3] = [1.0; 3];

        let aside = Aside {
            middle: by_way_of,
            along,
        };

        let Some(stopped) = self.stopped_by_way_of(aside.by(self.widest)) else {
            return ALL_OF_IT;
        };
        let square = stopped.met.facing.as_dvec3().dot(self.toward).abs();
        let is_across = (square / SQUARE_ENOUGH_TO_NARROW).min(1.0);

        if is_across < AS_GOOD_AS_ALONGSIDE {
            return ALL_OF_IT;
        }

        let last = Cell::new(stopped);
        let open = halved(0.0, self.widest, |offset| {
            let stopped = self.stopped_by_way_of(aside.by(offset));

            if let Some(stopped) = stopped {
                last.set(stopped);
            }

            stopped.is_some()
        });

        let depth = self.depth_of(last.get().met.at);
        let open_there = open * self.narrowed_from(by_way_of, depth);
        let is_nearly_out_of_the_way = (open / self.widest - SHARE_THAT_STILL_NARROWS).max(0.0)
            / (1.0 - SHARE_THAT_STILL_NARROWS);

        self.told_apart_across(depth).map(|wanted| {
            let narrowed = 1.0 - (2.0 * open_there / wanted).min(1.0);

            1.0 - narrowed * is_across * (1.0 - is_nearly_out_of_the_way)
        })
    }

    fn let_by(&self, by_way_of: DVec3) -> [f64; 3] {
        let grazed = kept_round(self.medium, 0.0);
        let axes = self.across().map(|along| {
            let (one, other) = (
                self.open_beside(by_way_of, along),
                self.open_beside(by_way_of, -along),
            );

            [0, 1, 2].map(|band| {
                let (nearer, farther) = (one[band].min(other[band]), one[band].max(other[band]));

                grazed[band] * farther + (1.0 - grazed[band]) * nearer
            })
        });

        [0, 1, 2].map(|band| axes[0][band].min(axes[1][band]))
    }

    fn round(&self, first: &Stopped) -> Option<Bent> {
        let [level, up] = self.across();

        let mut edges: Vec<(f64, Aside, f64)> = (0..WAYS_ROUND)
            .filter_map(|way| {
                let angle = TAU * way as f64 / WAYS_ROUND as f64;
                let aside = Aside {
                    middle: first.met.at,
                    along: level * angle.cos() + up * angle.sin(),
                };

                let edge = self.edge(first, &aside)?;
                let round = aside.by(edge);
                let farther_by =
                    self.from.distance(round) + round.distance(self.ears) - self.straight;

                Some((farther_by, aside, edge))
            })
            .collect();

        edges.sort_by(|(one, ..), (other, ..)| one.total_cmp(other));

        let mut best: Option<Bent> = None;

        for (farther_by, aside, edge) in edges {
            let kept = kept_round(self.medium, farther_by);
            let all_of_it = bands(kept.map(|kept| kept as f32));

            if best.is_some_and(|best| best.kept.loudness() >= all_of_it.loudness()) {
                break;
            }

            let round = aside.by(edge);
            let let_by = self.let_by(round);
            let grazed = kept_round(self.medium, 0.0);

            let through = bands(
                [0, 1, 2].map(|band| (kept[band] * (let_by[band] / grazed[band]).min(1.0)) as f32),
            );

            if best.is_none_or(|best| best.kept.loudness() < through.loudness()) {
                best = Some(Bent {
                    round,
                    farther_by,
                    kept: through,
                });
            }
        }

        best
    }

    fn straight_through(&self) -> Bands {
        let halfway = self.from + self.toward * self.straight / 2.0;

        bands(self.let_by(halfway).map(|kept| kept as f32))
    }
}

pub fn reached(medium: Medium, hearing: &Hearing<'_>, from: DVec3, ears: DVec3) -> Reached {
    reached_and_met(medium, hearing, from, ears).0
}

pub fn reached_and_met(
    medium: Medium,
    hearing: &Hearing<'_>,
    from: DVec3,
    ears: DVec3,
) -> (Reached, Vec<Stopped>) {
    let Some(way) = Way::between(medium, hearing, from, ears) else {
        return (Reached::OPEN, Vec::new());
    };
    let crossed = hearing.crossed(
        from,
        way.toward,
        way.straight - SHORT_OF_THE_EARS,
        MOST_CROSSED,
    );

    let Some(first) = crossed.first() else {
        let reached = Reached {
            passes: way.straight_through(),
            bent: None,
        };

        return (reached, crossed);
    };

    let reached = Reached {
        passes: crossed.iter().fold(Bands::OPEN, |kept, stopped| {
            kept.times(bands(stopped.sounds.lets_through()))
        }),
        bent: way.round(first),
    };

    (reached, crossed)
}
