use glam::DVec3;

use crate::{
    ledges::{
        DROPPED_AT_MOST, DROPPED_PAST_THE_EDGE, LEAPT_ACROSS_AT_MOST, METRES_BETWEEN,
        MOST_IN_A_TILE, ROOM_OVER_A_LEAP, THICKEST_THAT_IS_VAULTED, VAULTED_AT_MOST,
    },
    link::{By, End, Sought},
    profile::{Ladder, Profile},
    section::LEVEL_WITHIN,
};

const LEAPT_UP_AT_MOST: f64 = 4.0;
const CLEARED_ABOVE_AN_EDGE: f64 = 0.3;
const LEAPT_UP_FROM_FURTHER_OFF_BY: f64 = 0.3;
const FOUND_WITHIN: f64 = 0.35;
const LEVEL_AS_ONE: f64 = 0.12;
const BESIDE_A_LADDER: f64 = 0.3;
const SHARE_OF_THE_HEIGHT_A_LADDER_HANGS_AT: f64 = 0.5;
const MOST_STOPS_OF_A_LADDER: usize = 8;

#[derive(Clone, Copy)]
struct Stop {
    top: usize,
    height: f64,
    aside: f64,
}

struct Hops<'a> {
    profile: &'a Profile<'a>,
    told: Vec<Sought>,
}

#[derive(Clone, Copy)]
struct Toward {
    from: usize,
    is_right: bool,
}

struct Passed {
    lowest: f64,
    over: f64,
    roof: f64,
    has_dropped: bool,
    runs: Vec<usize>,
}

impl Hops<'_> {
    fn tells(&mut self, from: usize, to: usize, by: By, over: f64) {
        let end = |top: usize| End {
            at: self.profile.place_of(top),
            across: FOUND_WITHIN,
            below: LEVEL_AS_ONE,
            above: LEVEL_AS_ONE,
        };

        self.told.push(Sought {
            from: end(from),
            to: end(to),
            by,
            over,
            costs: 0.0,
            goes_back: false,
            in_front_at: None,
        });
    }

    fn height_of(&self, top: usize) -> f64 {
        self.profile.tops[top].height
    }

    fn above_and_below(&mut self, run: &[usize]) {
        let profile = self.profile;
        let stride = profile.stride;
        let felt = ((run.len() as f64 * profile.rows.across) / METRES_BETWEEN)
            .ceil()
            .max(1.0) as usize;

        for number in 0..felt {
            let top = run[(2 * number + 1) * run.len() / (2 * felt)];
            let one = profile.tops[top];

            if !profile.is_within(one.column) {
                continue;
            }

            let next_up = profile.tops_in(one.column).find(|other| {
                let other = profile.tops[*other];

                other.is_passed && other.height > one.height + stride.step
            });

            if let Some(next_up) = next_up
                && let rises = self.height_of(next_up) - one.height
                && rises <= LEAPT_UP_AT_MOST
                && profile.run_of(next_up).is_some()
                && profile.has_room(
                    one.column,
                    one.height,
                    self.height_of(next_up) + stride.height,
                )
            {
                self.tells(top, next_up, By::Leap, rises);
            }

            if !one.is_passed {
                continue;
            }

            let next_down = profile
                .highest_under(one.column, one.height - LEVEL_WITHIN)
                .filter(|under| {
                    (stride.step..=DROPPED_AT_MOST).contains(&(one.height - *under))
                        && profile.has_room(one.column, *under, one.height + stride.height)
                })
                .and_then(|under| self.standing_at(one.column, under));

            if let Some(next_down) = next_down {
                self.tells(top, next_down, By::Drop, 0.0);
            }
        }
    }

    fn standing_at(&self, column: usize, height: f64) -> Option<usize> {
        self.profile.tops_in(column).find(|top| {
            (self.height_of(*top) - height).abs() <= LEVEL_WITHIN
                && self.profile.run_of(*top).is_some()
        })
    }

    fn past(&mut self, toward: Toward) {
        let profile = self.profile;
        let from = profile.tops[toward.from];
        let across = profile.rows.across;

        if !profile.is_within(from.column) {
            return;
        }

        let steps = (LEAPT_ACROSS_AT_MOST / across) as usize;
        let mut passed = Passed {
            lowest: from.height,
            over: 0.0,
            roof: f64::INFINITY,
            has_dropped: false,
            runs: profile.run_of(toward.from).into_iter().collect(),
        };

        for step in 1..=steps {
            let column = if toward.is_right {
                Some(from.column + step).filter(|column| *column < profile.rows.count)
            } else {
                from.column.checked_sub(step)
            };
            let Some(column) = column else {
                return;
            };

            self.is_passed(&mut passed, column, from.height);

            if passed.over > VAULTED_AT_MOST {
                return;
            }

            for other in profile.tops_in(column).rev() {
                let is_over = self.lands(&mut passed, toward.from, other, step as f64 * across);

                if is_over {
                    return;
                }
            }
        }
    }

    fn is_passed(&self, passed: &mut Passed, column: usize, height: f64) {
        let stride = self.profile.stride;
        let solids = self.profile.solids_in(column);
        let overhead = height + stride.height;

        let wall = solids
            .iter()
            .filter(|solid| solid.least < overhead && solid.most > height + stride.step)
            .map(|solid| solid.most - height)
            .reduce(f64::max);

        passed.roof = solids
            .iter()
            .map(|solid| solid.least)
            .filter(|least| *least >= overhead)
            .fold(passed.roof, f64::min);

        match wall {
            Some(over) => passed.over = passed.over.max(over),

            None => {
                passed.lowest = passed.lowest.min(
                    self.profile
                        .highest_under(column, height + stride.step)
                        .unwrap_or(f64::NEG_INFINITY),
                );
            }
        }
    }

    fn lands(&mut self, passed: &mut Passed, from: usize, to: usize, far: f64) -> bool {
        let profile = self.profile;
        let stride = profile.stride;
        let wide = stride.radius * 2.0;
        let (one, other) = (profile.tops[from], profile.tops[to]);

        let Some(run) = profile
            .run_of(to)
            .filter(|run| far >= wide && !passed.runs.contains(run))
        else {
            return false;
        };

        let rises = other.height - one.height;
        let room_over = |height: f64| passed.roof - height - stride.height;
        let is_over_a_gap = passed.lowest < one.height.min(other.height) - stride.step;

        if rises.abs() <= stride.step {
            let over = passed.over;
            let is_thin = far <= wide + THICKEST_THAT_IS_VAULTED;

            if over > 0.0 {
                if is_thin && !is_over_a_gap {
                    self.tells(from, to, By::Vault, over);
                }

                if room_over(one.height + over) >= CLEARED_ABOVE_AN_EDGE {
                    self.tells(from, to, By::Leap, over + CLEARED_ABOVE_AN_EDGE);
                }
            } else if is_over_a_gap && room_over(one.height) >= ROOM_OVER_A_LEAP {
                self.tells(from, to, By::Leap, rises.max(0.0));
            }

            return true;
        }

        if passed.over > 0.0 {
            return false;
        }

        if rises > 0.0 {
            let is_leapt_onto = other.is_passed
                && rises <= LEAPT_UP_AT_MOST
                && room_over(other.height) >= CLEARED_ABOVE_AN_EDGE;

            if is_leapt_onto {
                self.tells(from, to, By::Leap, rises);
                passed.runs.push(run);
            }

            return false;
        }

        let is_what_is_landed_on = -rises <= DROPPED_AT_MOST
            && profile
                .highest_under(other.column, one.height + stride.step)
                .is_some_and(|under| (under - other.height).abs() <= LEVEL_WITHIN)
            && profile.has_room(other.column, other.height, one.height + stride.height);

        if !is_what_is_landed_on {
            return false;
        }

        if !passed.has_dropped && far <= wide + DROPPED_PAST_THE_EDGE {
            passed.has_dropped = true;
            passed.runs.push(run);
            self.tells(from, to, By::Drop, 0.0);

            if !one.is_passed && room_over(one.height) >= CLEARED_ABOVE_AN_EDGE {
                if -rises <= VAULTED_AT_MOST {
                    self.tells(to, from, By::Vault, -rises);
                }

                if -rises <= LEAPT_UP_AT_MOST {
                    let begins = self.further_off(to, other.column > one.column);

                    self.tells(begins, from, By::Leap, CLEARED_ABOVE_AN_EDGE - rises);
                }
            }
        } else if is_over_a_gap && room_over(one.height) >= ROOM_OVER_A_LEAP {
            passed.runs.push(run);
            self.tells(from, to, By::Leap, 0.0);
        }

        false
    }

    fn further_off(&self, top: usize, is_right: bool) -> usize {
        let profile = self.profile;
        let from = profile.tops[top].column;
        let columns = (LEAPT_UP_FROM_FURTHER_OFF_BY / profile.rows.across) as usize;

        let column = if is_right {
            from + columns
        } else {
            from.saturating_sub(columns)
        };

        profile
            .run_of(top)
            .and_then(|run| {
                profile.runs[run]
                    .iter()
                    .copied()
                    .find(|other| profile.tops[*other].column == column)
            })
            .unwrap_or(top)
    }

    fn stops_of(&self, ladder: &Ladder) -> Vec<Stop> {
        let profile = self.profile;
        let stride = profile.stride;
        let beside = stride.radius + BESIDE_A_LADDER;
        let hangs = stride.height * SHARE_OF_THE_HEIGHT_A_LADDER_HANGS_AT;

        let [first, last] =
            [ladder.least.x - beside, ladder.most.x + beside].map(|x| profile.rows.row_of(x));
        let heights = ladder.least.y - hangs..=ladder.most.y + LEVEL_WITHIN;

        let mut found: Vec<Stop> = (first..=last)
            .flat_map(|column| profile.tops_in(column))
            .filter(|top| profile.run_of(*top).is_some())
            .map(|top| {
                let at = profile.place_of(top);
                let aside = if at.x < ladder.least.x || at.x > ladder.most.x {
                    (at.x - ladder.middle()).signum()
                } else {
                    0.0
                };

                Stop {
                    top,
                    height: at.y,
                    aside,
                }
            })
            .filter(|stop| heights.contains(&stop.height))
            .collect();

        let off_the_middle = |stop: &Stop| (profile.place_of(stop.top).x - ladder.middle()).abs();

        found.sort_by(|one, other| {
            (one.aside.abs().total_cmp(&other.aside.abs()))
                .then(off_the_middle(one).total_cmp(&off_the_middle(other)))
        });

        let mut stops: Vec<Stop> = Vec::new();

        for one in found {
            let is_told = stops.iter().any(|stop| {
                (stop.height - one.height).abs() <= stride.step
                    && (stop.aside == 0.0 || stop.aside == one.aside)
            });

            if !is_told && stops.len() < MOST_STOPS_OF_A_LADDER {
                stops.push(one);
            }
        }

        stops
    }

    fn up_and_down(&mut self, ladder: &Ladder) {
        let profile = self.profile;
        let column = profile.rows.row_of(ladder.middle());

        let is_ours = profile.is_within(column)
            && (profile.rows.middle(column) - ladder.middle()).abs() <= profile.rows.across;

        if !is_ours {
            return;
        }

        let stops = self.stops_of(ladder);

        for (index, one) in stops.iter().enumerate() {
            for other in &stops[index + 1..] {
                let (low, high) = if one.height <= other.height {
                    (one, other)
                } else {
                    (other, one)
                };
                let end = |stop: &Stop| End {
                    at: profile.place_of(stop.top),
                    across: FOUND_WITHIN,
                    below: LEVEL_AS_ONE,
                    above: LEVEL_AS_ONE,
                };

                if profile.has_room(column, low.height, high.height + profile.stride.height) {
                    self.told.push(Sought {
                        from: end(low),
                        to: end(high),
                        by: By::Climb,
                        over: high.height - low.height,
                        costs: 0.0,
                        goes_back: true,
                        in_front_at: Some(ladder.middle()),
                    });
                }
            }
        }
    }
}

pub(crate) fn past_the_ends_of(profile: &Profile<'_>) -> Vec<Sought> {
    let mut hops = Hops {
        profile,
        told: Vec::new(),
    };

    for ladder in &profile.ladders {
        hops.up_and_down(ladder);
    }

    if profile.stride.leaves_the_ground {
        for run in &profile.runs {
            hops.above_and_below(run);
            hops.past(Toward {
                from: run[0],
                is_right: false,
            });
            hops.past(Toward {
                from: run[run.len() - 1],
                is_right: true,
            });
        }
    }

    let is_somewhere = |at: DVec3| at.is_finite();

    hops.told
        .retain(|sought| is_somewhere(sought.from.at) && is_somewhere(sought.to.at));
    hops.told.truncate(MOST_IN_A_TILE);
    hops.told
}
