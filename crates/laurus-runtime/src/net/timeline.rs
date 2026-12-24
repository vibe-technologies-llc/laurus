use std::collections::VecDeque;

use crate::net::moves::MILLISECONDS_BETWEEN_TELLINGS;

const A_TELLING: f64 = MILLISECONDS_BETWEEN_TELLINGS as f64;
const GOES_ON_UNTOLD_FOR: f64 = A_TELLING;
const WHAT_IS_HEARD_LATE_IS_GONE_TO_OVER: f64 = A_TELLING;
const WHAT_BEGINS_LATE_IS_LED_THERE_OVER: f64 = 2.0 * A_TELLING;
const MOST_KEPT: usize = 32;

pub trait Moment: Clone {
    fn at(&self) -> f64;

    fn moved_to(self, at: f64) -> Self;

    fn toward(&self, to: &Self, at: f64) -> Self;

    fn jumps_to(&self, _to: &Self) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timeline<M> {
    moments: VecDeque<M>,
    before: Option<M>,
    heard_last: f64,
    rests: bool,
}

impl<M: Moment> Timeline<M> {
    pub fn beginning(moment: M, rests: bool) -> Self {
        Self {
            heard_last: moment.at(),
            moments: [moment].into(),
            before: None,
            rests,
        }
    }

    pub fn goes_on(&mut self, told: M, rests: bool, shown: f64) {
        let told_at = told.at();

        if told_at <= self.heard_last {
            return;
        }

        self.heard_last = told_at;

        let ends = self.moments.back().map_or(shown, M::at);

        if ends < shown || ends >= told_at {
            self.goes_on_from_what_is_seen(shown);
        }

        let sets_off = told_at - A_TELLING;

        if self.rests
            && let Some(last) = self.moments.back().filter(|last| last.at() < sets_off)
        {
            let last = last.clone().moved_to(sets_off);

            self.moments.push_back(last);
        }

        let is_there_at = told_at.max(shown + WHAT_IS_HEARD_LATE_IS_GONE_TO_OVER);

        self.moments.push_back(told.moved_to(is_there_at));
        self.rests = rests;

        while self.moments.len() > MOST_KEPT {
            self.moments.pop_front();
        }
    }

    fn goes_on_from_what_is_seen(&mut self, shown: f64) {
        if let Some(seen) = self.shown(shown) {
            self.before = None;
            self.moments = [seen.moved_to(shown)].into();
        }
    }

    pub fn is_led_there_from(&mut self, seen: M) {
        let there = seen.at() + WHAT_BEGINS_LATE_IS_LED_THERE_OVER;

        let mut ahead: VecDeque<M> = self
            .moments
            .iter()
            .filter(|moment| moment.at() >= there)
            .cloned()
            .collect();

        if ahead.is_empty() {
            ahead.extend(self.moments.pop_back().map(|last| last.moved_to(there)));
        }

        ahead.push_front(seen);
        self.before = None;
        self.moments = ahead;
    }

    pub fn has_run_out(&self, at: f64) -> bool {
        self.moments.back().is_none_or(|last| last.at() <= at)
    }

    pub fn is_over(&self, at: f64) -> bool {
        self.rests && self.has_run_out(at)
    }

    pub fn shown(&mut self, at: f64) -> Option<M> {
        while self.moments.get(1).is_some_and(|next| next.at() <= at) {
            self.before = self.moments.pop_front();
        }

        let from = self.moments.front()?;

        if at <= from.at() {
            return Some(from.clone());
        }

        let next = self.moments.get(1);

        if let Some(to) = next {
            return Some(if from.jumps_to(to) {
                from.clone()
            } else {
                from.toward(to, at)
            });
        }

        let goes_on_from = self
            .before
            .as_ref()
            .filter(|before| !self.rests && !before.jumps_to(from));

        Some(goes_on_from.map_or_else(
            || from.clone(),
            |before| before.toward(from, at.min(from.at() + GOES_ON_UNTOLD_FOR)),
        ))
    }

    pub fn goes_between(&self, at: f64) -> Option<(&M, &M)> {
        let next = self.moments.iter().position(|moment| moment.at() > at);

        let (from, to) = match next {
            Some(next) => (
                self.moments.get(next.checked_sub(1)?)?,
                self.moments.get(next)?,
            ),

            None => {
                let last = self.moments.back()?;

                if self.rests || at > last.at() + GOES_ON_UNTOLD_FOR {
                    return None;
                }

                (self.before.as_ref()?, last)
            }
        };

        (!from.jumps_to(to)).then_some((from, to))
    }
}

#[cfg(test)]
mod tests {
    use std::{mem, ops::Range};

    use super::{Moment, Timeline};

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Along {
        at: f64,
        metres: f64,
    }

    impl Moment for Along {
        fn at(&self) -> f64 {
            self.at
        }

        fn moved_to(self, at: f64) -> Self {
            Self { at, ..self }
        }

        fn toward(&self, to: &Self, at: f64) -> Self {
            let share = (at - self.at) / (to.at - self.at);

            Self {
                at,
                metres: self.metres + (to.metres - self.metres) * share,
            }
        }
    }

    fn along(at: f64, metres: f64) -> Along {
        Along { at, metres }
    }

    fn goes_a_metre_a_telling() -> Timeline<Along> {
        let mut timeline = Timeline::beginning(along(0.0, 0.0), false);

        timeline.goes_on(along(50.0, 1.0), false, 0.0);
        timeline
    }

    fn metres(timeline: &mut Timeline<Along>, at: f64) -> f64 {
        timeline.shown(at).expect("a moment").metres
    }

    fn furthest_gone_in_a_millisecond(timeline: &mut Timeline<Along>, shown: Range<u32>) -> f64 {
        let mut was = metres(timeline, shown.start.into());

        shown
            .map(|at| {
                let is = metres(timeline, at.into());

                (is - mem::replace(&mut was, is)).abs()
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn what_no_more_is_heard_of_goes_on_for_one_telling_and_then_stands() {
        let mut timeline = goes_a_metre_a_telling();

        assert_eq!(metres(&mut timeline, 50.0), 1.0);
        assert_eq!(metres(&mut timeline, 75.0), 1.5);
        assert!(timeline.goes_between(75.0).is_some());
        assert_eq!(metres(&mut timeline, 100.0), 2.0);
        assert_eq!(metres(&mut timeline, 500.0), 2.0);
        assert!(timeline.goes_between(500.0).is_none());
        assert!(timeline.has_run_out(500.0) && !timeline.is_over(500.0));
    }

    #[test]
    fn what_rests_goes_no_further_than_it_was_told() {
        let mut timeline = goes_a_metre_a_telling();

        timeline.goes_on(along(100.0, 2.0), true, 0.0);

        assert_eq!(metres(&mut timeline, 130.0), 2.0);
        assert!(timeline.is_over(130.0));
    }

    #[test]
    fn a_moment_heard_once_it_is_past_is_gone_to_evenly_and_never_at_once() {
        for (told_at, rests) in [(100.0, true), (150.0, false), (300.0, false)] {
            let mut timeline = goes_a_metre_a_telling();

            metres(&mut timeline, 400.0);
            timeline.goes_on(along(told_at, 7.0), rests, 400.0);

            assert_eq!(metres(&mut timeline, 400.0), 2.0);
            assert_eq!(metres(&mut timeline, 425.0), 4.5);
            assert_eq!(metres(&mut timeline, 450.0), 7.0);
        }
    }

    #[test]
    fn a_moment_heard_out_of_turn_changes_nothing() {
        let mut timeline = goes_a_metre_a_telling();

        let as_it_was = timeline.clone();

        timeline.goes_on(along(40.0, 9.0), true, 0.0);

        assert_eq!(timeline, as_it_was);
    }

    #[test]
    fn what_is_led_here_and_let_go_is_gone_over_to_where_it_was_told() {
        let mut timeline = Timeline::beginning(along(0.0, 0.0), false);

        for telling in 1..10 {
            timeline.goes_on(
                along(f64::from(telling) * 50.0, f64::from(telling)),
                false,
                0.0,
            );
        }

        timeline.is_led_there_from(along(120.0, 5.0));

        assert_eq!(metres(&mut timeline, 120.0), 5.0);
        assert_eq!(metres(&mut timeline, 250.0), 5.0);
        assert_eq!(metres(&mut timeline, 300.0), 6.0);
        assert!(furthest_gone_in_a_millisecond(&mut timeline, 300..500) < 0.021);

        let mut rested = Timeline::beginning(along(0.0, 0.0), true);

        rested.is_led_there_from(along(120.0, 5.0));

        assert_eq!(metres(&mut rested, 170.0), 2.5);
        assert_eq!(metres(&mut rested, 220.0), 0.0);
        assert!(rested.is_over(220.0));
    }

    #[test]
    fn no_more_than_one_telling_in_a_row_lost_is_seen_and_more_are_made_up_for_evenly() {
        for lost in 1..5_u32 {
            let mut timeline = goes_a_metre_a_telling();

            for telling in 2..=4_u32 {
                let at = f64::from(telling) * 50.0;

                timeline.goes_on(along(at, f64::from(telling)), false, at - 100.0);
            }

            let next = 5 + lost;
            let heard_at = next * 50 - 100;
            let before = furthest_gone_in_a_millisecond(&mut timeline, 100..heard_at);

            timeline.goes_on(
                along(f64::from(next) * 50.0, f64::from(next)),
                false,
                heard_at.into(),
            );

            let after = furthest_gone_in_a_millisecond(&mut timeline, heard_at..next * 50);
            let made_up_for = f64::from(lost.saturating_sub(1)).max(1.0);

            assert!(before < 0.021, "{lost}: {before}");
            assert!(after < 0.021 * made_up_for, "{lost}: {after}");
            assert_eq!(
                metres(&mut timeline, f64::from(next) * 50.0),
                f64::from(next)
            );
        }
    }
}
