use std::time::Duration;

use laurus_render::{Effort, Traced, Turns};

const LEVELS: [Level; 9] = [
    Level::new(Turns::EveryOther, 100),
    Level::new(Turns::EveryOther, 87),
    Level::new(Turns::EveryOther, 77),
    Level::new(Turns::EveryOther, 67),
    Level::new(Turns::EveryOther, 59),
    Level::new(Turns::OneInFour, 59),
    Level::new(Turns::OneInFour, 50),
    Level::new(Turns::OneInFour, 42),
    Level::new(Turns::OneInFour, 33),
];
pub const A_SIXTIETH: Duration = Duration::from_nanos(16_666_667);
const ROUNDING: f64 = 0.02;
const FIRST: usize = 3;
const FRAMES_LISTENED_TO: usize = 7;
const FRAMES_STILL_IN_FLIGHT: u32 = 4;
const FRAMES_BEFORE_A_RISE: u32 = 60;
const FRAMES_A_RISE_IS_ON_TRIAL: u32 = 300;
const MOST_OF_THE_BUDGET: f64 = 0.95;
const AIMED_AT_OF_THE_BUDGET: f64 = 0.85;
const IDLE_ENOUGH_TO_TRY: f64 = 0.8;
const CHEAPER_THAN_WHEN_REFUSED: f64 = 0.9;
const SHARE_THAT_DOES_NOT_SHRINK: f64 = 0.06;
const SHARE_OF_THE_BOUNCES: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Level {
    turns: Turns,
    percent: u32,
}

#[derive(Clone, Debug)]
pub struct Governor {
    budget: Duration,
    level: usize,
    frames_here: u32,
    rose_from: Option<Duration>,
    refused: Option<Refused>,
    heard: Vec<Duration>,
}

#[derive(Clone, Copy, Debug)]
struct Refused {
    level: usize,
    took_below: Duration,
}

impl Level {
    const fn new(turns: Turns, percent: u32) -> Self {
        Self { turns, percent }
    }

    fn cost(self) -> f64 {
        let side = f64::from(self.percent) / 100.0;
        let bounces = match self.turns {
            Turns::All => 2.0,
            Turns::EveryOther => 1.0,
            Turns::OneInFour => 0.5,
        };
        let of_a_pixel = 1.0 - SHARE_OF_THE_BOUNCES + SHARE_OF_THE_BOUNCES * bounces;

        SHARE_THAT_DOES_NOT_SHRINK + (1.0 - SHARE_THAT_DOES_NOT_SHRINK) * side * side * of_a_pixel
    }

    fn would_take(self, took: Duration, at: Self) -> Duration {
        took.mul_f64(self.cost() / at.cost())
    }
}

pub fn time_for(refresh: Duration, wanted: Duration) -> Duration {
    let refreshes = (wanted.as_secs_f64() / refresh.as_secs_f64() + ROUNDING).floor();

    refresh.mul_f64(refreshes.max(1.0))
}

impl Governor {
    pub fn aim(&mut self, budget: Duration) {
        if self.budget != budget {
            tracing::debug!(?budget, "a frame has another time to keep to");

            self.budget = budget;
            self.refused = None;
        }
    }

    pub const fn new(budget: Duration) -> Self {
        Self {
            budget,
            level: FIRST,
            frames_here: 0,
            rose_from: None,
            refused: None,
            heard: Vec::new(),
        }
    }

    pub fn effort(&self) -> Effort {
        let Level { turns, percent } = LEVELS[self.level];

        Effort {
            turns,
            traced: Traced::percent_of_each_side(percent),
            ..Effort::LIVE
        }
    }

    pub fn hear(&mut self, took: Option<Duration>) {
        self.frames_here = self.frames_here.saturating_add(1);

        let Some(took) = took.filter(|_| self.frames_here > FRAMES_STILL_IN_FLIGHT) else {
            return;
        };

        if self.heard.len() == FRAMES_LISTENED_TO {
            self.heard.remove(0);
        }

        self.heard.push(took);

        if self.heard.len() < FRAMES_LISTENED_TO {
            return;
        }

        let usual = self.usual();

        let aim = self.budget.mul_f64(AIMED_AT_OF_THE_BUDGET);

        if usual > self.budget.mul_f64(MOST_OF_THE_BUDGET) {
            self.fall(usual, aim);
        } else if self.frames_here >= FRAMES_BEFORE_A_RISE {
            self.rise(usual, aim);
        }
    }

    fn usual(&self) -> Duration {
        let mut heard = self.heard.clone();

        heard.sort_unstable();

        heard[heard.len() / 2]
    }

    fn fall(&mut self, usual: Duration, aim: Duration) {
        let here = LEVELS[self.level];
        let lowest = LEVELS.len() - 1;

        let level = (self.level + 1..=lowest)
            .find(|level| LEVELS[*level].would_take(usual, here) <= aim)
            .unwrap_or(lowest);

        if level == self.level {
            return;
        }

        self.refused = self
            .rose_from
            .filter(|_| self.frames_here < FRAMES_A_RISE_IS_ON_TRIAL)
            .map(|took_below| Refused {
                level: self.level,
                took_below,
            });
        self.rose_from = None;
        self.move_to(level);
    }

    fn rise(&mut self, usual: Duration, aim: Duration) {
        let here = LEVELS[self.level];
        let idle = usual <= self.budget.mul_f64(IDLE_ENOUGH_TO_TRY);

        let above = self
            .level
            .checked_sub(1)
            .filter(|level| idle || LEVELS[*level].would_take(usual, here) <= aim)
            .filter(|level| !self.was_refused(*level, usual));

        if let Some(level) = above {
            self.rose_from = Some(usual);
            self.move_to(level);
        }
    }

    fn was_refused(&self, level: usize, usual: Duration) -> bool {
        self.refused.is_some_and(|refused| {
            refused.level == level && usual >= refused.took_below.mul_f64(CHEAPER_THAN_WHEN_REFUSED)
        })
    }

    fn move_to(&mut self, level: usize) {
        let Level { turns, percent } = LEVELS[level];

        tracing::debug!(
            ?turns,
            percent,
            "the frame is traced otherwise to keep to its time"
        );

        self.level = level;
        self.frames_here = 0;
        self.heard.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use laurus_render::{Traced, Turns};

    use super::{A_SIXTIETH, Governor, LEVELS, time_for};

    const BUDGET: Duration = Duration::from_millis(16);

    fn governed(governor: &mut Governor, frames: u32, at_full: Duration) -> u32 {
        let mut moves = 0;

        for _ in 0..frames {
            let level = governor.level;
            let took = LEVELS[level].would_take(at_full, LEVELS[0]);

            governor.hear(Some(took));
            moves += u32::from(governor.level != level);
        }

        moves
    }

    #[test]
    fn a_frame_is_given_the_whole_refreshes_that_fit_in_a_sixtieth_and_never_less_than_one() {
        let milliseconds = |hertz: f64| {
            let time = time_for(Duration::from_secs_f64(1.0 / hertz), A_SIXTIETH);

            (time.as_secs_f64() * 1e4).round() / 10.0
        };

        assert_eq!(
            [30.0, 59.94, 60.0, 75.0, 120.0, 144.0, 240.0].map(milliseconds),
            [33.3, 16.7, 16.7, 13.3, 16.7, 13.9, 16.7]
        );

        let a_thirtieth = time_for(A_SIXTIETH, 2 * A_SIXTIETH);

        assert_eq!(a_thirtieth.as_millis(), 33);
    }

    #[test]
    fn each_level_costs_less_than_the_one_above() {
        for pair in LEVELS.windows(2) {
            assert!(pair[0].cost() > pair[1].cost(), "{pair:?}");
        }
    }

    #[test]
    fn a_scene_that_is_cheap_comes_to_be_traced_whole() {
        let mut governor = Governor::new(BUDGET);

        governed(&mut governor, 1000, Duration::from_millis(9));

        assert_eq!(governor.effort().traced, Traced::WHOLE);
        assert_eq!(governor.effort().turns, Turns::EveryOther);
    }

    #[test]
    fn a_scene_that_turns_dear_is_back_in_its_budget_within_a_fifth_of_a_second() {
        let mut governor = Governor::new(BUDGET);

        governed(&mut governor, 1000, Duration::from_millis(9));

        let dear = Duration::from_millis(50);

        governed(&mut governor, 12, dear);

        assert!(LEVELS[governor.level].would_take(dear, LEVELS[0]) < BUDGET);
    }

    #[test]
    fn one_late_frame_changes_nothing() {
        let mut governor = Governor::new(BUDGET);

        governed(&mut governor, 1000, Duration::from_millis(9));
        governor.hear(Some(Duration::from_millis(80)));

        assert_eq!(governed(&mut governor, 100, Duration::from_millis(9)), 0);
    }

    #[test]
    fn a_level_comes_to_rest() {
        for millis in 5..80 {
            let mut governor = Governor::new(BUDGET);
            let at_full = Duration::from_millis(millis);

            governed(&mut governor, 2000, at_full);

            assert_eq!(governed(&mut governor, 2000, at_full), 0, "{millis}");
        }
    }

    #[test]
    fn a_rise_that_did_not_hold_is_not_tried_again_until_the_scene_is_cheaper() {
        let mut governor = Governor::new(BUDGET);
        let mut moves = 0;

        for _ in 0..20_000 {
            let level = governor.level;
            let took = if level < 2 { 17 } else { 10 };

            governor.hear(Some(Duration::from_millis(took)));
            moves += u32::from(governor.level != level);
        }

        assert_eq!(moves, 4);
        assert_eq!(governor.level, 2);

        governed(&mut governor, 1000, Duration::from_millis(8));

        assert_eq!(governor.level, 0);
    }

    #[test]
    fn a_device_that_slows_down_when_it_idles_is_still_asked_for_more() {
        let mut governor = Governor::new(BUDGET);

        for _ in 0..1000 {
            governor.hear(Some(Duration::from_micros(12_500)));
        }

        assert_eq!(governor.level, 0);
    }

    #[test]
    fn a_device_that_keeps_no_time_is_left_where_it_began() {
        let mut governor = Governor::new(BUDGET);

        let began = governor.effort();

        for _ in 0..1000 {
            governor.hear(None);
        }

        assert_eq!(governor.effort(), began);
    }
}
