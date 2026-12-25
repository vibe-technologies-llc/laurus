use glam::{DVec2, DVec3, FloatExt};
use laurus_navigation::{Able, Grip, Hanging, Link};
use laurus_physics::{Dangle, SECONDS_TO_GATHER_PACE_IN_THE_AIR, Walking};

use super::leading::Goes;

const THERE_WITHIN: f64 = 0.06;
const DONE_WITHIN: f64 = 0.25;
const MORE_THAN_A_STEP: f64 = 0.1;
const SLOWS_WITHIN_SECONDS: f64 = 0.2;
const SECONDS_TO_COME_UNDER_IT: f64 = 3.0;
const SECONDS_TO_TAKE_IT: f64 = 5.0;
const SECONDS_BETWEEN_LEAPS_AT_IT: f64 = 1.2;
const SECONDS_IT_IS_SWUNG_ON: f64 = 12.0;
const SECONDS_TO_LAND: f64 = 5.0;
const SECONDS_ALLOWED_AT_LEAST: f64 = 4.0;
const TIMES_AS_LONG_AS_IT_SHOULD_TAKE: f64 = 3.0;
const SHARE_OF_A_PACE_CLIMBED: f64 = 0.5;
const LEAST_PACE_RECKONED_WITH: f64 = 0.2;
const METRES_ABOVE_A_LEDGE_ONE_LEAPS_FROM: f64 = 0.3;
const METRES_ABOVE_ITS_LOWEST_ONE_HOLDS_ON: f64 = 0.1;
const AS_HIGH_AS_MEANT_WITHIN: f64 = 0.05;
const SHARE_OF_A_REACH_THAT_IS_SURE: f64 = 0.6;
const CLEARED_BY: f64 = 0.08;
const METRES_LANDED_PAST_IT: f64 = 0.1;
const LEAPS_WEIGHED: u32 = 4;
const METRES_RUN_BEFORE_A_LEAP: f64 = 0.15;
const SHARE_OF_A_RUN_THAT_IS_ONE: f64 = 0.9;
const GENTLEST_LEAP: f64 = 1.5;
const LETS_GO: f32 = 0.01;
const METRES_A_SECOND_LEAPT_ALONG_A_WISH: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    ComesUnder,
    Takes,
    Climbs,
    Swings,
    Lands,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Roping {
    stage: Stage,
    seconds: f64,
    takes_it_from: Option<DVec2>,
    leapt_ago: f64,
    is_turned_back: bool,
}

pub struct Ropes<'a> {
    pub feet: DVec3,
    pub walking: &'a Walking,
    pub able: &'a Able,
    pub speed: f64,
    pub step: f64,
    pub grip: Grip,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Leap {
    pace: f64,
    up: f64,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn wish(wanted: DVec2, climbs: f64, leaps: f64) -> Goes {
    Goes::On {
        wanted,
        climbs,
        leaps: leaps as f32,
    }
}

pub fn is_leapt_at(link: &Link, hanging: &Hanging, grip: &Grip) -> bool {
    link.over > 0.0 && link.rises() > 0.0 || hanging.aside(link.from).length() > grip.reach
}

pub fn comes_near(hanging: &Hanging, dangle: &Dangle, feet: DVec3, grip: &Grip) -> bool {
    let height = (feet.y + grip.hands).clamp(hanging.lowest().y, hanging.from.y);

    dangle
        .nearest_to(hanging.from.with_y(height))
        .is_some_and(|(_, at)| {
            hanging.aside(at).length() <= grip.reach * SHARE_OF_A_REACH_THAT_IS_SURE
        })
}

impl Ropes<'_> {
    fn hangs(&self) -> bool {
        self.walking.on_a_rope().is_some()
    }

    fn is_level_with(&self, at: DVec3) -> bool {
        (self.feet.y - at.y).abs() <= self.step + MORE_THAN_A_STEP
    }

    fn on_foot_to(&self, to: DVec2) -> Goes {
        let left = to - flat(self.feet);
        let pace = self.speed.min(left.length() / SLOWS_WITHIN_SECONDS);

        wish(left.normalize_or_zero() * pace, 0.0, 0.0)
    }

    fn leap_over(&self, left: DVec2, rises: f64, fastest: f64) -> Option<Leap> {
        let goes = self.walking.goes();
        let begins = if self.hangs() {
            flat(goes).dot(left.normalize_or_zero()) + METRES_A_SECOND_LEAPT_ALONG_A_WISH
        } else {
            fastest
        };
        let rising = if self.hangs() { goes.y } else { 0.0 };

        (1..=LEAPS_WEIGHED).find_map(|part| {
            let share = f64::from(part) / f64::from(LEAPS_WEIGHED);
            let up = GENTLEST_LEAP
                .min(self.able.leaps)
                .lerp(self.able.leaps, share);

            let seconds = self
                .able
                .seconds_in_the_air(up + rising, rises + CLEARED_BY)?;
            let pace = pace_in_the_air(left.length() + METRES_LANDED_PAST_IT, begins, seconds);

            (pace <= fastest.max(begins)).then_some(Leap { pace, up })
        })
    }
}

fn pace_in_the_air(metres: f64, goes: f64, seconds: f64) -> f64 {
    let gathers = SECONDS_TO_GATHER_PACE_IN_THE_AIR;
    let held_back = gathers * (1.0 - (-seconds / gathers).exp());

    ((metres - goes * held_back) / (seconds - held_back).max(f64::EPSILON)).max(0.0)
}

impl Roping {
    pub const fn begins(takes_it_from: Option<DVec2>) -> Self {
        Self {
            stage: if takes_it_from.is_some() {
                Stage::ComesUnder
            } else {
                Stage::Takes
            },
            seconds: 0.0,
            takes_it_from,
            leapt_ago: f64::INFINITY,
            is_turned_back: false,
        }
    }

    pub const fn is_on_it() -> Self {
        Self {
            stage: Stage::Climbs,
            ..Self::begins(None)
        }
    }

    pub const fn lets_ropes_be(&self) -> bool {
        matches!(self.stage, Stage::ComesUnder | Stage::Lands)
    }

    fn is_now(&mut self, stage: Stage) {
        if self.stage != stage {
            self.stage = stage;
            self.seconds = 0.0;
        }
    }

    pub fn goes(
        &mut self,
        link: &mut Link,
        hanging: &Hanging,
        ropes: &Ropes<'_>,
        seconds: f64,
    ) -> Goes {
        self.seconds += seconds;
        self.leapt_ago += seconds;

        match self.stage {
            Stage::Takes | Stage::Lands if ropes.hangs() => self.is_now(Stage::Climbs),

            Stage::Climbs | Stage::Swings if !ropes.hangs() => self.is_now(Stage::Lands),

            Stage::ComesUnder if self.is_under_it(ropes) => self.is_now(Stage::Takes),

            _ => {}
        }

        match self.stage {
            Stage::ComesUnder => {
                ropes.on_foot_to(self.takes_it_from.unwrap_or_else(|| flat(ropes.feet)))
            }

            Stage::Takes => self.takes(link, hanging, ropes),
            Stage::Climbs => self.climbs(link, hanging, ropes),
            Stage::Swings => self.swings(link, ropes),
            Stage::Lands => self.lands(link, ropes),
        }
    }

    fn is_under_it(&self, ropes: &Ropes<'_>) -> bool {
        self.seconds > SECONDS_TO_COME_UNDER_IT
            || self
                .takes_it_from
                .is_none_or(|from| from.distance(flat(ropes.feet)) <= THERE_WITHIN)
    }

    fn takes(&mut self, link: &Link, hanging: &Hanging, ropes: &Ropes<'_>) -> Goes {
        let stands = ropes.walking.stands;

        if self.seconds > SECONDS_TO_TAKE_IT || stands && !ropes.is_level_with(link.from) {
            return Goes::Astray;
        }

        let left = -hanging.aside(ropes.feet);
        let may_leap = stands && self.leapt_ago > SECONDS_BETWEEN_LEAPS_AT_IT;

        if left.length() <= ropes.grip.reach {
            let lacks = hanging.lowest().y - ropes.feet.y - ropes.grip.hands
                + ropes.grip.reach * (SHARE_OF_A_REACH_THAT_IS_SURE - 1.0);
            let leaps = if may_leap && lacks > 0.0 {
                (2.0 * ropes.able.falls * (lacks + CLEARED_BY))
                    .sqrt()
                    .clamp(GENTLEST_LEAP.min(ropes.able.leaps), ropes.able.leaps)
            } else {
                0.0
            };

            if leaps > 0.0 {
                self.leapt_ago = 0.0;
            }

            return wish(DVec2::ZERO, ropes.speed, leaps);
        }

        let toward = left.normalize_or_zero();
        let short_of_it = toward * (left.length() - ropes.grip.reach);

        let leap = ropes.leap_over(short_of_it, 0.0, ropes.able.runs);
        let runs = flat(ropes.walking.goes()).dot(toward);
        let gone = flat(ropes.feet).distance(flat(link.from));

        let is_running = runs >= ropes.able.runs * SHARE_OF_A_RUN_THAT_IS_ONE
            || gone >= METRES_RUN_BEFORE_A_LEAP;
        let leaps = leap
            .filter(|_| may_leap && is_running)
            .map_or(0.0, |leap| leap.up);

        if leaps > 0.0 {
            self.leapt_ago = 0.0;
        }

        wish(toward * ropes.able.runs, 0.0, leaps)
    }

    fn climbs(&mut self, link: &mut Link, hanging: &Hanging, ropes: &Ropes<'_>) -> Goes {
        let Some(on) = ropes.walking.on_a_rope() else {
            return Goes::Astray;
        };
        let feet = hanging.from.y - on.metres - ropes.grip.hands;

        let ends_right_under =
            link.rises() < 0.0 && hanging.aside(link.to).length() <= ropes.grip.reach;

        let pace = ropes.speed.max(LEAST_PACE_RECKONED_WITH) * SHARE_OF_A_PACE_CLIMBED;
        let allowed =
            SECONDS_ALLOWED_AT_LEAST + link.rises().abs() / pace * TIMES_AS_LONG_AS_IT_SHOULD_TAKE;

        if self.seconds > allowed {
            return self.turns_back(link);
        }

        if ends_right_under {
            return wish(DVec2::ZERO, -ropes.speed, 0.0);
        }

        let highest = hanging.highest_feet(&ropes.grip);
        let lowest = hanging.lowest().y - ropes.grip.hands + METRES_ABOVE_ITS_LOWEST_ONE_HOLDS_ON;

        let meant = (link.to.y + METRES_ABOVE_A_LEDGE_ONE_LEAPS_FROM)
            .max(lowest)
            .min(highest);

        let left = meant - feet;

        if left.abs() > AS_HIGH_AS_MEANT_WITHIN {
            return wish(DVec2::ZERO, left.signum() * ropes.speed, 0.0);
        }

        self.is_now(Stage::Swings);
        self.swings(link, ropes)
    }

    fn swings(&mut self, link: &mut Link, ropes: &Ropes<'_>) -> Goes {
        let left = flat(link.to) - flat(ropes.feet);
        let toward = left.normalize_or_zero();
        let rises = link.to.y - ropes.feet.y;

        let fastest = if self.seconds > SECONDS_IT_IS_SWUNG_ON / 2.0 {
            ropes.able.runs
        } else {
            ropes.speed
        };
        let goes = flat(ropes.walking.goes()).dot(toward);

        if let Some(leap) = ropes.leap_over(left, rises, fastest) {
            self.is_now(Stage::Lands);

            return wish(
                toward * leap.pace.max(LEAST_PACE_RECKONED_WITH),
                0.0,
                leap.up,
            );
        }

        if self.seconds > SECONDS_IT_IS_SWUNG_ON {
            self.is_now(Stage::Climbs);

            return self.turns_back(link);
        }

        let pumps = if goes >= 0.0 { toward } else { -toward };

        wish(pumps * ropes.speed, 0.0, 0.0)
    }

    fn turns_back(&mut self, link: &mut Link) -> Goes {
        self.seconds = 0.0;

        if self.is_turned_back {
            self.stage = Stage::Lands;

            return wish(DVec2::ZERO, -1.0, f64::from(LETS_GO));
        }

        self.is_turned_back = true;
        *link = Link {
            from: link.to,
            to: link.from,
            ..*link
        };

        wish(DVec2::ZERO, 0.0, 0.0)
    }

    fn lands(&self, link: &Link, ropes: &Ropes<'_>) -> Goes {
        let left = flat(link.to) - flat(ropes.feet);

        if self.seconds > SECONDS_TO_LAND {
            return Goes::Astray;
        }

        if !ropes.walking.stands {
            let goes = ropes.walking.goes();
            let toward = left.normalize_or_zero();

            let pace = ropes
                .able
                .seconds_until_level(goes.y, link.to.y - ropes.feet.y)
                .map_or(ropes.speed, |seconds| {
                    pace_in_the_air(left.length(), flat(goes).dot(toward), seconds)
                });

            return wish(toward * pace.min(ropes.able.runs), 0.0, 0.0);
        }

        if !ropes.is_level_with(link.to) {
            return Goes::Astray;
        }

        if left.length() > DONE_WITHIN {
            return ropes.on_foot_to(flat(link.to));
        }

        if self.is_turned_back {
            Goes::Astray
        } else {
            Goes::Across
        }
    }
}
