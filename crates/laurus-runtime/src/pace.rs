use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use laurus_platform::Picture;

pub const A_SIXTIETH: Duration = Duration::from_nanos(16_666_667);
const ROUNDING: f64 = 0.02;
const SELDOM_LATE: f64 = 0.15;
const HARDLY_EVER_LATE: f64 = 0.05;
const FRAMES_WEIGHED: usize = 16;
const OUTLIERS_EACH_WAY: usize = 2;
const TAKEN_UP_AHEAD_AT_FIRST: Duration = Duration::from_micros(4_500);
const MOST_REFRESHES_AHEAD: u32 = 3;
const CLEAR_OF_THE_EDGE: Duration = Duration::from_micros(500);
const UNHEARD_FOR_TOO_LONG: Duration = Duration::from_millis(250);
const FEWEST_ON_THEIR_WAY: u32 = 2;
const MOST_ON_THEIR_WAY: u32 = 4;
const A_WAY_IN_SO_MANY_MAY_BE_LONGER: usize = 5;
const FRAMES_OF_A_TRIAL: usize = 4;
const FEWER_ARE_TRIED_AFTER: Duration = Duration::from_secs(2);
const FEWER_ARE_TRIED_AFTER_AT_MOST: Duration = Duration::from_secs(64);
const HELD_FOR_LESS_AGAIN_AFTER_AT_MOST: Duration = Duration::from_secs(16);

#[derive(Clone, Copy, Debug)]
pub struct Took {
    pub waited: Duration,
    pub on_the_device: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Worked {
    processor: Duration,
    device: Duration,
}

impl Worked {
    fn at_once(self) -> Duration {
        self.processor.max(self.device)
    }
}

#[derive(Debug, Default)]
struct Works(VecDeque<Worked>);

impl Works {
    fn add(&mut self, worked: Worked) {
        if self.0.len() == FRAMES_WEIGHED {
            self.0.pop_front();
        }

        self.0.push_back(worked);
    }

    fn are_enough(&self) -> bool {
        self.0.len() == FRAMES_WEIGHED
    }

    fn usual(&self, of: impl Fn(Worked) -> Duration) -> Duration {
        let mut sorted: Vec<_> = self.0.iter().copied().map(of).collect();

        sorted.sort_unstable();

        let kept = if sorted.len() > 2 * OUTLIERS_EACH_WAY {
            &sorted[OUTLIERS_EACH_WAY..sorted.len() - OUTLIERS_EACH_WAY]
        } else {
            &sorted[..]
        };

        u32::try_from(kept.len())
            .ok()
            .and_then(|count| kept.iter().sum::<Duration>().checked_div(count))
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug)]
struct Awaited {
    picture: Picture,
    begun: Instant,
    ready: Instant,
}

#[derive(Debug)]
struct OnTheirWay {
    at_most: u32,
    since: Instant,
    is_tried: bool,
    fewer_are_tried_after: Duration,
    were_longer_than_let: VecDeque<bool>,
}

impl OnTheirWay {
    fn from(now: Instant) -> Self {
        Self {
            at_most: FEWEST_ON_THEIR_WAY,
            since: now,
            is_tried: false,
            fewer_are_tried_after: FEWER_ARE_TRIED_AFTER,
            were_longer_than_let: VecDeque::new(),
        }
    }

    fn lets(&mut self, at_most: u32, now: Instant) {
        self.at_most = at_most;
        self.since = now;
        self.were_longer_than_let.clear();
    }

    fn are_often_longer_than_let(&self) -> bool {
        let weighed = self.were_longer_than_let.len();
        let longer = self
            .were_longer_than_let
            .iter()
            .filter(|was_longer| **was_longer)
            .count();

        if weighed == FRAMES_WEIGHED {
            longer > weighed / A_WAY_IN_SO_MANY_MAY_BE_LONGER
        } else {
            self.is_tried && weighed >= FRAMES_OF_A_TRIAL && longer > weighed / 2
        }
    }

    fn takes(&mut self, was_longer_than_let: bool, now: Instant) {
        if self.were_longer_than_let.len() == FRAMES_WEIGHED {
            self.were_longer_than_let.pop_front();
        }

        self.were_longer_than_let.push_back(was_longer_than_let);

        if self.at_most < MOST_ON_THEIR_WAY && self.are_often_longer_than_let() {
            let lasted = now.saturating_duration_since(self.since);

            if self.is_tried {
                self.fewer_are_tried_after = if lasted < self.fewer_are_tried_after {
                    (self.fewer_are_tried_after * 2).min(FEWER_ARE_TRIED_AFTER_AT_MOST)
                } else {
                    FEWER_ARE_TRIED_AFTER
                };
            }

            self.is_tried = false;
            self.lets(self.at_most + 1, now);
        }
    }

    fn tries_fewer(&mut self, works: Duration, each_is_shown_for: Duration, now: Instant) {
        let have_been_let_long_enough =
            now.saturating_duration_since(self.since) > self.fewer_are_tried_after;

        if self.at_most > FEWEST_ON_THEIR_WAY
            && have_been_let_long_enough
            && works < each_is_shown_for * (self.at_most - 1)
        {
            self.is_tried = true;
            self.lets(self.at_most - 1, now);
        }
    }
}

#[derive(Debug)]
struct HeldForLess {
    since: Option<Instant>,
    is_tried_after: Duration,
}

impl HeldForLess {
    const NEVER_YET: Self = Self {
        since: None,
        is_tried_after: Duration::ZERO,
    };

    fn proved_too_little(&mut self, now: Instant) {
        let lasted = self
            .since
            .take()
            .map(|since| now.saturating_duration_since(since));
        let was_too_soon =
            lasted.is_some_and(|lasted| lasted < self.is_tried_after.max(FEWER_ARE_TRIED_AFTER));

        self.is_tried_after = if was_too_soon {
            (self.is_tried_after * 2)
                .clamp(FEWER_ARE_TRIED_AFTER, HELD_FOR_LESS_AGAIN_AFTER_AT_MOST)
        } else {
            Duration::ZERO
        };
    }
}

#[derive(Debug)]
pub struct Pace {
    is_in_turn: bool,
    refresh: Duration,
    varies: bool,
    sighted: Option<Instant>,
    awaited: VecDeque<Awaited>,
    taken_up_ahead: Duration,
    works: Works,
    refreshes_each: u32,
    refreshes_changed: Instant,
    held_for_less: HeldForLess,
    pictures_each: u32,
    keeps_latency_low: bool,
    on_their_way: OnTheirWay,
    weighed_for: usize,
    began: Instant,
    due: Option<Instant>,
    world: Option<Instant>,
}

fn refresh_no_sooner(sighted: Instant, refresh: Duration, than: Instant) -> Instant {
    let after = than.saturating_duration_since(sighted);
    let refreshes = after.as_nanos().div_ceil(refresh.as_nanos().max(1));

    sighted + refresh * u32::try_from(refreshes).unwrap_or(u32::MAX)
}

fn nearest_refresh(sighted: Instant, refresh: Duration, to: Instant) -> Instant {
    let before = refresh_no_sooner(sighted, refresh, to);

    if before.saturating_duration_since(to) > refresh / 2 {
        before - refresh
    } else {
        before
    }
}

impl Pace {
    pub fn from(now: Instant) -> Self {
        Self {
            is_in_turn: true,
            refresh: A_SIXTIETH,
            varies: false,
            sighted: None,
            awaited: VecDeque::new(),
            taken_up_ahead: TAKEN_UP_AHEAD_AT_FIRST,
            works: Works::default(),
            refreshes_each: 1,
            refreshes_changed: now,
            held_for_less: HeldForLess::NEVER_YET,
            pictures_each: 1,
            keeps_latency_low: false,
            on_their_way: OnTheirWay::from(now),
            weighed_for: 0,
            began: now,
            due: None,
            world: Some(now),
        }
    }

    pub fn starts_over(&mut self, now: Instant) {
        self.works = Works::default();
        self.refreshes_each = 1;
        self.refreshes_changed = now;
        self.held_for_less = HeldForLess::NEVER_YET;
        self.on_their_way = OnTheirWay::from(now);
        self.weighed_for = 0;
        self.began = now;
        self.world = None;
    }

    pub fn shows_in_turn(&mut self, in_turn: bool) {
        self.is_in_turn = in_turn;
    }

    pub fn shows_pictures_a_frame(&mut self, pictures: u32) {
        self.pictures_each = pictures.max(1);
    }

    fn held_for(&self) -> u32 {
        self.refreshes_each.max(self.pictures_each)
    }

    pub fn keeps_latency_low(&mut self, is_low: bool) {
        if self.keeps_latency_low != is_low {
            self.keeps_latency_low = is_low;
            self.on_their_way = OnTheirWay::from(self.began);
        }
    }

    pub const fn frames_on_their_way(&self) -> u32 {
        self.on_their_way.at_most
    }

    fn weighs_the_way(&mut self, begun: Instant, seen: Instant) {
        if !self.keeps_latency_low || self.varies || begun < self.on_their_way.since {
            return;
        }

        let refreshes = self.held_for() * self.on_their_way.at_most - (self.pictures_each - 1);
        let way = seen.saturating_duration_since(begun);

        let was_longer_than_let = way > self.refresh * refreshes + self.refresh / 2;

        self.on_their_way.takes(was_longer_than_let, seen);
    }

    pub fn sees(&mut self, picture: Picture, at: Instant, refresh: Option<Duration>) {
        self.varies = refresh.is_none();
        self.refresh = refresh
            .filter(|refresh| !refresh.is_zero())
            .unwrap_or(self.refresh);

        let seen = self
            .awaited
            .iter()
            .find(|awaited| awaited.picture == picture)
            .copied();

        if let Some(seen) = seen {
            self.learns_when_pictures_are_taken_up(seen.ready, at);
            self.weighs_the_way(seen.begun, at);
        }

        self.awaited.retain(|awaited| awaited.picture > picture);
        self.sighted = Some(at);
    }

    fn learns_when_pictures_are_taken_up(&mut self, ready: Instant, seen: Instant) {
        let before_it_was_seen = seen.saturating_duration_since(ready);
        let before_the_refresh_it_missed = before_it_was_seen.saturating_sub(self.refresh);
        let was_free_to_be_seen_sooner = self.sighted.is_some_and(|before| {
            seen.saturating_duration_since(before) > self.refresh.mul_f64(1.5)
        });

        if before_it_was_seen < self.taken_up_ahead + CLEAR_OF_THE_EDGE {
            self.taken_up_ahead = before_it_was_seen.saturating_sub(CLEAR_OF_THE_EDGE);
        } else if was_free_to_be_seen_sooner && before_the_refresh_it_missed > self.taken_up_ahead {
            self.taken_up_ahead = (before_the_refresh_it_missed + CLEAR_OF_THE_EDGE)
                .min(self.refresh * MOST_REFRESHES_AHEAD);
        }
    }

    pub fn never_sees(&mut self, picture: Picture) {
        self.awaited.retain(|awaited| awaited.picture != picture);
    }

    pub fn begins_at(&self, limit: Option<Duration>, now: Instant) -> Option<Instant> {
        if !self.is_in_turn || self.varies {
            return limit.map(|limit| self.began + limit);
        }

        let limit = limit.filter(|limit| *limit > self.refresh.mul_f64(1.0 + ROUNDING));
        let refreshes = limit.map_or(1.0, |limit| limit.div_duration_f64(self.refresh));
        let falls_on_a_refresh = (refreshes - refreshes.round()).abs() < ROUNDING * refreshes;
        let held_for = f64::from(self.held_for());

        if !falls_on_a_refresh && refreshes > held_for {
            return limit.map(|limit| self.began + limit);
        }

        let held_for = held_for.max(refreshes.round()) as u32;

        if held_for == 1 {
            return None;
        }

        let begins = self.began + self.refresh * held_for;

        let Some(sighted) = self.sighted.filter(|_| !self.is_unheard(now)) else {
            return limit.map(|limit| self.began + limit);
        };

        let in_the_middle = self.works.usual(|worked| worked.processor)
            + self.works.usual(|worked| worked.device)
            + self.taken_up_ahead
            + self.refresh / 2;

        let seen = begins + in_the_middle;

        nearest_refresh(sighted, self.refresh, seen).checked_sub(in_the_middle)
    }

    pub fn meant_to_take(&self) -> Duration {
        self.refresh * self.held_for()
    }

    fn is_unheard(&self, now: Instant) -> bool {
        self.sighted.is_none_or(|sighted| {
            now.saturating_duration_since(sighted)
                > UNHEARD_FOR_TOO_LONG.max(self.refresh * (self.held_for() + 1) * 4)
        })
    }

    fn due_by_the_refreshes(&self, sighted: Instant, now: Instant) -> Instant {
        let refresh = self.refresh;
        let shown_for = refresh * self.pictures_each;
        let usual = |of: fn(Worked) -> Duration| self.works.usual(of);

        let none_yet_seen = refresh_no_sooner(sighted, refresh, now - refresh / 2);

        let shown =
            |ready: Instant| refresh_no_sooner(sighted, refresh, ready + self.taken_up_ahead);

        let before = self.awaited.iter().fold(sighted, |before, awaited| {
            (before + shown_for)
                .max(shown(awaited.ready))
                .max(none_yet_seen)
        });

        let begun = now + usual(|worked| worked.processor);
        let free = self
            .awaited
            .back()
            .map_or(begun, |awaited| awaited.ready.max(begun));

        (before + shown_for).max(shown(free + usual(|worked| worked.device)))
    }

    fn due(&self, now: Instant) -> Option<Instant> {
        if !self.is_in_turn || self.varies || self.is_unheard(now) {
            return None;
        }

        self.sighted
            .map(|sighted| self.due_by_the_refreshes(sighted, now))
    }

    pub fn begins(&mut self, now: Instant) -> Duration {
        let since_the_last = now.saturating_duration_since(self.began);

        self.began = now;
        self.due = self.due(now);

        if self.due.is_none() {
            self.awaited.clear();
        }

        let Some(world) = self.world else {
            self.world = Some(self.due.unwrap_or(now));

            return Duration::ZERO;
        };

        let passed = self
            .due
            .map_or(since_the_last, |due| due.saturating_duration_since(world));

        self.world = Some(world + passed);

        passed
    }

    pub fn drew(&mut self, picture: Picture, now: Instant, took: Took) {
        self.works.add(Worked {
            processor: now
                .saturating_duration_since(self.began)
                .saturating_sub(took.waited),
            device: took.on_the_device,
        });

        let free = self
            .awaited
            .back()
            .map_or(now, |awaited| awaited.ready.max(now));

        self.awaited.push_back(Awaited {
            picture,
            begun: self.began,
            ready: free + self.works.usual(|worked| worked.device),
        });

        self.weigh(now);
        self.on_their_way.tries_fewer(
            self.works.usual(|worked| worked.processor) + self.works.usual(|worked| worked.device),
            self.meant_to_take(),
            now,
        );
    }

    fn weigh(&mut self, now: Instant) {
        self.weighed_for += 1;

        if !self.works.are_enough() || self.weighed_for < FRAMES_WEIGHED {
            return;
        }

        let refreshes = self
            .works
            .usual(Worked::at_once)
            .div_duration_f64(self.refresh);
        let [needed, surely_enough] =
            [SELDOM_LATE, HARDLY_EVER_LATE].map(|late| (refreshes - late).ceil().max(1.0) as u32);

        let may_be_held_for_less = now.saturating_duration_since(self.refreshes_changed)
            >= self.held_for_less.is_tried_after;

        let held_for = if needed > self.refreshes_each {
            self.held_for_less.proved_too_little(now);

            needed
        } else if surely_enough < self.refreshes_each && may_be_held_for_less {
            self.held_for_less.since = Some(now);

            surely_enough
        } else {
            self.refreshes_each
        };

        if held_for != self.refreshes_each {
            self.refreshes_each = held_for;
            self.refreshes_changed = now;
            self.on_their_way.were_longer_than_let.clear();
            self.weighed_for = 0;
        }
    }
}

#[cfg(test)]
mod tests;
