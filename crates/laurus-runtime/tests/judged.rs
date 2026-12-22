use std::{
    collections::BTreeMap,
    fmt,
    ops::Range,
    time::{Duration, Instant},
};

const LEARNT_FROM: usize = 32;
const A_STRETCH: usize = 75;
const A_LONG_STRETCH: usize = 225;
const RIGHT_AT_LEAST: usize = 60;
const UNEXPLAINED_AT_MOST: usize = 18;
const FELT_FOR: usize = 20;
const IN_THE_MIDDLE: f64 = 0.5;
const USUAL_WHERE_MANY_ARE_UPSET: f64 = 0.25;
const ONE_IN_SO_MANY_IS_AN_OUTLIER_EACH_WAY: usize = 12;
const ENOUGH_TO_RAISE_A_PACE: usize = 16;
const LATE_AT_TIMES: f64 = 0.25;
const NEARLY_LATE: f64 = 0.1;
const MOST_OFF_ITS_PLACE: Duration = Duration::from_millis(1);
const LONGER_THAN_IT_USUALLY_WORKS: Duration = Duration::from_millis(3);
const KEPT_FROM_THE_PROCESSOR: Duration = Duration::from_millis(3);
const KEPT_BY_THE_CARD: Duration = Duration::from_millis(4);
const TOLD_LATE: Duration = Duration::from_millis(4);
const LONG_ENOUGH_WHERE_ALL_IS_UPSET: usize = LEARNT_FROM + A_LONG_STRETCH;
const WAITS_IN_VAIN_IN_A_LONG_STRETCH: usize = 8;
const LONGER_THAN_ANY_SPELL_A_MACHINE_CAUSES: usize = 500;
const WAITS_IN_VAIN_IN_EACH_STRETCH_OF_A_SPELL: usize = 5;
const ROUNDING_OF_A_REFRESH: f64 = 0.02;
const HELD_FOR_LESS_BY: f64 = 0.3;
const HELD_FOR_MORE_BY: f64 = 0.5;
const WOKEN_WITHIN: Duration = Duration::from_millis(3);
const WAITED_FOR_LONG: Duration = Duration::from_millis(5);
const TAKEN_UP_BEFORE_A_REFRESH: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug)]
pub struct Pictured {
    pub waited_before_input: Duration,
    pub let_begin_at: Option<Instant>,
    pub begun: Instant,
    pub step: Duration,
    pub held_for: Duration,
    pub asked: Duration,
    pub worked: Duration,
    pub stood: Duration,
    pub drawn: Instant,
    pub done: Option<Instant>,
    pub seen: Instant,
    pub world: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Upset {
    WorkedLongerThanAsked,
    StoodInLineForAProcessor,
    StoodInLineForTheCard,
    HeldByTheCompositor,
    ToldLateByTheCompositor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Misjudged {
    SteppedByNoWholeRefreshes,
    BegunBeforeItsTurn,
    LeftIdle,
    WaitedInVain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    TooSoon,
    Right,
    Wrong,
}

pub struct Judge {
    refresh: Duration,
    pictures: Vec<Pictured>,
}

struct Weighed {
    refreshes_called_for: [u32; 2],
    refreshes: u32,
    shown_for: Vec<u32>,
    off_its_place: Vec<Duration>,
    upsets: Vec<Vec<Upset>>,
    misjudged: BTreeMap<Misjudged, usize>,
    held_for: Vec<u32>,
    are_right: Vec<bool>,
    are_explained: Vec<bool>,
}

fn at_the_share<T: Copy + Ord>(share: f64, of: impl IntoIterator<Item = T>) -> Option<T> {
    let mut sorted: Vec<_> = of.into_iter().collect();

    sorted.sort_unstable();
    sorted.get((sorted.len() as f64 * share) as usize).copied()
}

impl Misjudged {
    const fn at_most_in(self, pictures: usize) -> usize {
        match self {
            Self::SteppedByNoWholeRefreshes | Self::BegunBeforeItsTurn | Self::LeftIdle => {
                pictures / 10
            }

            Self::WaitedInVain => pictures * WAITS_IN_VAIN_IN_A_LONG_STRETCH / A_LONG_STRETCH,
        }
    }

    const fn for_sure_past(self) -> usize {
        match self {
            Self::SteppedByNoWholeRefreshes | Self::BegunBeforeItsTurn | Self::LeftIdle => {
                A_STRETCH / 4
            }

            Self::WaitedInVain => A_STRETCH / 3,
        }
    }
}

impl Weighed {
    fn right(&self) -> usize {
        self.are_right.iter().filter(|is_right| **is_right).count()
    }

    fn unexplained(&self) -> usize {
        self.are_right
            .iter()
            .zip(&self.are_explained)
            .filter(|(is_right, is_explained)| !**is_right && !**is_explained)
            .count()
    }

    fn are_all_right(&self) -> bool {
        self.are_right.iter().all(|is_right| *is_right)
    }

    fn are_decided_rightly(&self) -> bool {
        self.misjudged
            .iter()
            .all(|(misjudged, count)| *count <= misjudged.at_most_in(self.are_right.len()))
    }

    fn is_right(&self) -> bool {
        self.right() >= RIGHT_AT_LEAST
            && self.unexplained() == 0
            && (self.are_all_right() || self.are_decided_rightly())
            && self.are_shown_for_what_their_work_calls_for()
    }

    fn usually_held_for(&self) -> Option<u32> {
        at_the_share(IN_THE_MIDDLE, self.held_for.iter().copied())
    }

    fn is_called_for(&self, refreshes: u32) -> bool {
        let [least, most] = self.refreshes_called_for;

        (least..=most).contains(&refreshes)
    }

    fn are_shown_for_what_their_work_calls_for(&self) -> bool {
        self.is_called_for(self.refreshes)
    }

    fn are_upset_throughout(&self) -> bool {
        let upset = self
            .upsets
            .iter()
            .filter(|upsets| !upsets.is_empty())
            .count();

        upset * 2 > self.upsets.len()
    }

    fn is_decided_rightly_whatever_became_of_it(&self) -> bool {
        self.unexplained() == 0
            && self.are_upset_throughout()
            && self.are_decided_rightly()
            && self
                .usually_held_for()
                .is_some_and(|held_for| self.is_called_for(held_for))
    }

    fn is_wrong(&self) -> bool {
        self.unexplained() > UNEXPLAINED_AT_MOST
            || self
                .misjudged
                .iter()
                .any(|(misjudged, count)| *count > misjudged.for_sure_past())
            || !self
                .held_for
                .iter()
                .any(|refreshes| self.is_called_for(*refreshes))
    }
}

impl Judge {
    pub fn of(refresh: Duration) -> Self {
        Self {
            refresh,
            pictures: Vec::new(),
        }
    }

    pub fn sees(&mut self, picture: Pictured) {
        self.pictures.push(picture);
    }

    pub fn last(&self) -> &[Pictured] {
        &self.pictures[self.pictures.len().saturating_sub(A_STRETCH)..]
    }

    fn overhead(picture: &Pictured) -> Duration {
        picture.worked.saturating_sub(picture.asked)
    }

    fn upsets_of(&self, index: usize, usual_overhead: Duration) -> Vec<Upset> {
        let picture = &self.pictures[index];
        let before = &self.pictures[index - 1];

        let done = picture.done.unwrap_or(picture.drawn).max(picture.drawn);
        let free = before.seen + self.refresh;

        let shown_by = free.max(done + TAKEN_UP_BEFORE_A_REFRESH) + self.refresh;

        let told_late = picture.let_begin_at.is_some_and(|let_begin_at| {
            self.pictures[..index]
                .iter()
                .rev()
                .find(|other| other.seen <= let_begin_at)
                .is_some_and(|other| let_begin_at - other.seen > TOLD_LATE)
        });

        [
            (
                Upset::WorkedLongerThanAsked,
                Self::overhead(picture) > usual_overhead + LONGER_THAN_IT_USUALLY_WORKS,
            ),
            (
                Upset::StoodInLineForAProcessor,
                picture.stood > KEPT_FROM_THE_PROCESSOR,
            ),
            (
                Upset::StoodInLineForTheCard,
                done - picture.drawn > KEPT_BY_THE_CARD,
            ),
            (
                Upset::HeldByTheCompositor,
                picture.seen + self.refresh / 10 >= shown_by,
            ),
            (Upset::ToldLateByTheCompositor, told_late),
        ]
        .into_iter()
        .filter_map(|(upset, is_so)| is_so.then_some(upset))
        .collect()
    }

    fn misjudged_in(&self, index: usize) -> Vec<Misjudged> {
        let picture = &self.pictures[index];
        let before = &self.pictures[index - 1];

        let refreshes = picture.step.div_duration_f64(self.refresh);
        let turn = before.held_for;
        let after_the_last = picture.begun.saturating_duration_since(before.begun);

        let was_free = before
            .drawn
            .max(before.begun + turn + self.refresh.mul_f64(HELD_FOR_MORE_BY));
        let could_begin = picture
            .let_begin_at
            .map_or(was_free, |let_begin_at| was_free.max(let_begin_at));
        let idle = picture.begun.saturating_duration_since(could_begin);

        let came_late = picture.seen - before.seen > turn + self.refresh / 2;
        let the_card_stood_idle = before.done.is_none_or(|done| done < picture.drawn);
        let done = picture.done.unwrap_or(picture.drawn).max(picture.drawn);
        let would_have_come_sooner = done + TAKEN_UP_BEFORE_A_REFRESH + self.refresh
            < picture.seen + picture.waited_before_input;

        [
            (
                Misjudged::SteppedByNoWholeRefreshes,
                (refreshes - refreshes.round()).abs() > ROUNDING_OF_A_REFRESH,
            ),
            (
                Misjudged::BegunBeforeItsTurn,
                turn > self.refresh.mul_f64(1.5)
                    && after_the_last + self.refresh.mul_f64(HELD_FOR_LESS_BY) < turn,
            ),
            (Misjudged::LeftIdle, idle > picture.stood + WOKEN_WITHIN),
            (
                Misjudged::WaitedInVain,
                came_late
                    && the_card_stood_idle
                    && would_have_come_sooner
                    && picture.waited_before_input > WAITED_FOR_LONG,
            ),
        ]
        .into_iter()
        .filter_map(|(misjudged, is_so)| is_so.then_some(misjudged))
        .collect()
    }

    fn time_on_the_card(&self, index: usize) -> Duration {
        let picture = &self.pictures[index];
        let free = self.pictures[index - 1]
            .done
            .map_or(picture.drawn, |done| done.max(picture.drawn));

        picture
            .done
            .map_or(Duration::ZERO, |done| done.saturating_duration_since(free))
    }

    fn usual_refreshes(&self, over: Range<usize>, of: impl Fn(usize) -> Duration) -> f64 {
        let mut works: Vec<_> = over.map(of).collect();

        let outliers = works.len() / ONE_IN_SO_MANY_IS_AN_OUTLIER_EACH_WAY;

        works.sort_unstable();

        let kept = &works[outliers..works.len() - outliers];

        kept.iter().sum::<Duration>().div_duration_f64(self.refresh) / kept.len() as f64
    }

    fn at_once(&self, index: usize) -> Duration {
        self.pictures[index]
            .worked
            .max(self.time_on_the_card(index))
    }

    fn refreshes_held_for(&self, index: usize) -> u32 {
        self.pictures[index]
            .held_for
            .div_duration_f64(self.refresh)
            .round() as u32
    }

    fn proved_too_heavy_to_hold_for(&self, refreshes: u32) -> bool {
        (1..self.pictures.len().saturating_sub(ENOUGH_TO_RAISE_A_PACE)).any(|first| {
            let over = first..first + ENOUGH_TO_RAISE_A_PACE;

            over.clone()
                .all(|index| self.refreshes_held_for(index) == refreshes)
                && self.usual_refreshes(over, |index| self.at_once(index)) + NEARLY_LATE
                    > f64::from(refreshes)
        })
    }

    fn refreshes_called_for(&self, first: usize) -> [u32; 2] {
        let over = first..self.pictures.len();
        let [least, mut most] = [
            self.usual_refreshes(over.clone(), |index| self.pictures[index].worked) - LATE_AT_TIMES,
            self.usual_refreshes(over, |index| self.at_once(index)) + NEARLY_LATE,
        ]
        .map(|refreshes| refreshes.ceil().max(1.0) as u32);

        let is_held_for_more = self.refreshes_held_for(self.pictures.len() - 1) > most;

        if is_held_for_more && self.proved_too_heavy_to_hold_for(most) {
            most += 1;
        }

        [least, most]
    }

    fn weighed_over(&self, stretch: usize) -> Option<Weighed> {
        let first = self
            .pictures
            .len()
            .checked_sub(stretch)
            .filter(|first| *first > 0)?;
        let stretch = first..self.pictures.len();
        let epoch = self.pictures[0].seen;
        let ahead = |picture: &Pictured| {
            picture.world.as_nanos() as i128 - (picture.seen - epoch).as_nanos() as i128
        };

        let usual_overhead = at_the_share(
            USUAL_WHERE_MANY_ARE_UPSET,
            self.pictures[first..].iter().map(Self::overhead),
        )?;
        let usually_ahead = at_the_share(IN_THE_MIDDLE, self.pictures[first..].iter().map(ahead))?;

        let apart: Vec<_> = stretch
            .clone()
            .map(|index| self.pictures[index].seen - self.pictures[index - 1].seen)
            .collect();
        let shown_for: Vec<_> = apart
            .iter()
            .map(|apart| apart.div_duration_f64(self.refresh).round() as u32)
            .collect();
        let refreshes = at_the_share(IN_THE_MIDDLE, shown_for.iter().copied())?;

        let off_its_place: Vec<_> = self.pictures[first..]
            .iter()
            .map(|picture| {
                let off = ahead(picture).abs_diff(usually_ahead);

                Duration::from_nanos(u64::try_from(off).unwrap_or(u64::MAX))
            })
            .collect();
        let are_right = apart
            .iter()
            .zip(&off_its_place)
            .map(|(apart, off)| {
                apart.abs_diff(self.refresh * refreshes) < self.refresh / 10
                    && *off < MOST_OFF_ITS_PLACE
            })
            .collect();

        let upsets_from = first.saturating_sub(FELT_FOR).max(1);
        let upsets: Vec<_> = (upsets_from..self.pictures.len())
            .map(|index| self.upsets_of(index, usual_overhead))
            .collect();
        let is_shown_as_it_is_held = |index: usize| {
            let at = index - first;
            let refreshes_off = off_its_place[at].div_duration_f64(self.refresh);

            shown_for[at] == self.refreshes_held_for(index)
                && (refreshes_off - refreshes_off.round()).abs() < ROUNDING_OF_A_REFRESH
        };

        let are_explained = stretch
            .map(|index| {
                if is_shown_as_it_is_held(index) {
                    return true;
                }

                let felt_from = index.saturating_sub(FELT_FOR).max(1);

                upsets[felt_from - upsets_from..=index - upsets_from]
                    .iter()
                    .any(|upsets| !upsets.is_empty())
            })
            .collect();

        let mut misjudged = BTreeMap::new();

        for one in (first..self.pictures.len()).flat_map(|index| self.misjudged_in(index)) {
            *misjudged.entry(one).or_insert(0) += 1;
        }

        let held_for = (first..self.pictures.len())
            .map(|index| self.refreshes_held_for(index))
            .collect();

        Some(Weighed {
            misjudged,
            held_for,
            refreshes_called_for: self.refreshes_called_for(first),
            refreshes,
            shown_for,
            off_its_place,
            upsets: upsets[first - upsets_from..].to_vec(),
            are_right,
            are_explained,
        })
    }

    fn go_on_waiting_in_vain(&self) -> bool {
        let Some(first) = self
            .pictures
            .len()
            .checked_sub(LONGER_THAN_ANY_SPELL_A_MACHINE_CAUSES)
            .filter(|first| *first > 0)
        else {
            return false;
        };

        let waited_in_vain: Vec<_> = (first..self.pictures.len())
            .map(|index| self.misjudged_in(index).contains(&Misjudged::WaitedInVain))
            .collect();

        waited_in_vain.windows(A_STRETCH).all(|stretch| {
            stretch.iter().filter(|in_vain| **in_vain).count()
                >= WAITS_IN_VAIN_IN_EACH_STRETCH_OF_A_SPELL
        })
    }

    pub fn verdict(&self) -> Verdict {
        let is_right = [RIGHT_AT_LEAST, A_STRETCH]
            .into_iter()
            .filter_map(|stretch| self.weighed_over(stretch))
            .any(|weighed| weighed.is_right());

        if is_right {
            return Verdict::Right;
        }

        let Some(weighed) = self
            .weighed_over(A_STRETCH)
            .filter(|_| self.pictures.len() >= LEARNT_FROM + A_STRETCH)
        else {
            return Verdict::TooSoon;
        };

        if weighed.is_wrong() || self.go_on_waiting_in_vain() {
            Verdict::Wrong
        } else if self.pictures.len() >= LONG_ENOUGH_WHERE_ALL_IS_UPSET
            && self
                .weighed_over(A_LONG_STRETCH)
                .is_some_and(|weighed| weighed.is_decided_rightly_whatever_became_of_it())
        {
            Verdict::Right
        } else {
            Verdict::TooSoon
        }
    }
}

impl fmt::Display for Judge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(weighed) = self.weighed_over(A_STRETCH) else {
            return write!(
                f,
                "only {} pictures were seen, too few to judge",
                self.pictures.len()
            );
        };

        let [least, most] = weighed.refreshes_called_for;
        let mut counted = BTreeMap::new();

        for upset in weighed.upsets.iter().flatten() {
            *counted.entry(*upset).or_insert(0) += 1;
        }

        writeln!(
            f,
            "of the last {A_STRETCH} pictures of {} {} were shown for {} refreshes and in their place, where their \
             work calls for {least} to {most}, and {} were not with nothing the machine did to explain it",
            self.pictures.len(),
            weighed.right(),
            weighed.refreshes,
            weighed.unexplained(),
        )?;
        writeln!(f, "shown for {:?}", weighed.shown_for)?;
        writeln!(f, "what the machine did to them {counted:?}")?;
        writeln!(
            f,
            "what the pace decided wrongly {:?}, holding each for {}",
            weighed.misjudged,
            weighed.usually_held_for().unwrap_or_default()
        )?;

        if self.go_on_waiting_in_vain() {
            writeln!(
                f,
                "frames waited before input only to be shown late in every stretch of the last \
                 {LONGER_THAN_ANY_SPELL_A_MACHINE_CAUSES} pictures"
            )?;
        }

        let rows = self
            .last()
            .iter()
            .zip(&weighed.shown_for)
            .zip(&weighed.off_its_place)
            .zip(&weighed.upsets)
            .zip(&weighed.are_right);

        for ((((picture, shown_for), off), upsets), is_right) in rows {
            if *is_right && upsets.is_empty() {
                continue;
            }

            let done = picture.done.unwrap_or(picture.drawn).max(picture.drawn);

            writeln!(
                f,
                "for {shown_for}, {off:.1?} off: worked {:.1?} of {:.1?} asked, waited {:.1?}, stood {:.1?}, on the card for {:.1?}, \
                 seen {:.1?} after it was done and {:.1?} after it was begun {upsets:?}",
                picture.worked,
                picture.asked,
                picture.waited_before_input,
                picture.stood,
                done - picture.drawn,
                picture.seen.saturating_duration_since(done),
                picture.seen.saturating_duration_since(picture.begun),
            )?;
        }

        Ok(())
    }
}

mod tests {
    use std::time::{Duration, Instant};

    use super::{Judge, Misjudged, Pictured, Upset, Verdict};

    const REFRESH: Duration = Duration::from_millis(16);
    const ENOUGH: usize = 200;
    const ENOUGH_WHERE_ALL_IS_UPSET: usize = 400;
    const OVER_WHAT_IS_ASKED: Duration = Duration::from_millis(2);
    const DONE_BEFORE_IT_IS_SEEN: Duration = Duration::from_millis(12);

    #[derive(Clone, Copy)]
    struct Paced<'a> {
        asked: Duration,
        held_for: u32,
        shown_for: &'a [u32],
    }

    impl Paced<'_> {
        fn picture(self, before: Instant, index: usize) -> Pictured {
            let shown_for = REFRESH * self.shown_for[index % self.shown_for.len()];
            let seen = before + shown_for;
            let worked = self.asked + OVER_WHAT_IS_ASKED;
            let drawn = seen - DONE_BEFORE_IT_IS_SEEN;

            Pictured {
                waited_before_input: Duration::ZERO,
                let_begin_at: None,
                begun: drawn - worked,
                step: shown_for,
                held_for: REFRESH * self.held_for,
                asked: self.asked,
                worked,
                stood: Duration::ZERO,
                drawn,
                done: Some(drawn),
                seen,
                world: Duration::ZERO,
            }
        }

        fn judged(self, count: usize, changed: impl Fn(usize, &mut Pictured)) -> Judge {
            let epoch = Instant::now() + Duration::from_secs(1);
            let mut judge = Judge::of(REFRESH);
            let mut before = epoch;

            for index in 0..count {
                let mut picture = self.picture(before, index);

                picture.world = picture.seen - epoch;
                before = picture.seen;
                changed(index, &mut picture);
                judge.sees(picture);
            }

            judge
        }
    }

    const fn light(shown_for: &[u32]) -> Paced<'_> {
        Paced {
            asked: Duration::from_millis(8),
            held_for: 1,
            shown_for,
        }
    }

    const fn heavy(shown_for: &[u32]) -> Paced<'_> {
        Paced {
            asked: Duration::from_millis(24),
            held_for: 2,
            shown_for,
        }
    }

    const fn as_it_is(_: usize, _: &mut Pictured) {}

    #[test]
    fn even_pictures_with_the_world_in_its_place_are_right() {
        assert_eq!(
            light(&[1]).judged(ENOUGH, as_it_is).verdict(),
            Verdict::Right
        );
        assert_eq!(
            heavy(&[2]).judged(ENOUGH, as_it_is).verdict(),
            Verdict::Right
        );
    }

    #[test]
    fn uneven_pictures_a_calm_machine_does_not_explain_are_wrong() {
        for shown_for in [&[1, 2][..], &[1, 1, 2], &[1, 3, 1, 1]] {
            assert_eq!(
                light(shown_for).judged(ENOUGH, as_it_is).verdict(),
                Verdict::Wrong,
                "{shown_for:?}"
            );
        }

        assert_eq!(
            heavy(&[2, 2, 1, 2, 3]).judged(ENOUGH, as_it_is).verdict(),
            Verdict::Wrong
        );
        assert_ne!(
            light(&[1, 1, 1, 1, 1, 1, 1, 2])
                .judged(ENOUGH, as_it_is)
                .verdict(),
            Verdict::Right
        );
    }

    #[test]
    fn a_world_that_is_not_where_it_is_seen_is_wrong() {
        let off_by_a_little = |index: usize, picture: &mut Pictured| {
            picture.world += Duration::from_millis([0, 4, 9][index % 3]);
        };

        assert_eq!(
            light(&[1]).judged(ENOUGH, off_by_a_little).verdict(),
            Verdict::Wrong
        );
    }

    #[test]
    fn pictures_shown_evenly_for_longer_than_their_work_calls_for_are_never_right() {
        assert_ne!(
            light(&[2]).judged(ENOUGH, as_it_is).verdict(),
            Verdict::Right
        );

        let held_too_long = [
            Paced {
                held_for: 2,
                ..light(&[2])
            },
            Paced {
                held_for: 3,
                ..heavy(&[3])
            },
        ];

        for paced in held_too_long {
            let judge = paced.judged(ENOUGH_WHERE_ALL_IS_UPSET, |_, picture| {
                picture.stood = Duration::from_millis(20);
            });

            assert_eq!(judge.verdict(), Verdict::Wrong, "{judge}");
        }
    }

    #[test]
    fn a_few_pictures_the_machine_upset_are_passed_over_and_told_and_half_of_them_are_not() {
        let upset_once_in = |frames: usize| {
            move |index: usize, picture: &mut Pictured| {
                if index % frames == frames - 1 {
                    picture.stood = Duration::from_millis(12);
                }
            }
        };

        let seldom = light(&[1, 1, 1, 1, 1, 1, 1, 1, 1, 2]).judged(ENOUGH, upset_once_in(10));
        let every_other = light(&[1, 2]).judged(ENOUGH, upset_once_in(2));

        assert_eq!(seldom.verdict(), Verdict::Right);
        assert!(
            seldom
                .to_string()
                .contains(&format!("{:?}", Upset::StoodInLineForAProcessor))
        );
        assert_eq!(every_other.verdict(), Verdict::TooSoon);
    }

    #[test]
    fn where_the_machine_upsets_every_picture_a_pace_is_judged_by_what_it_decided() {
        const UNEVEN: [u32; 5] = [1, 2, 1, 1, 3];

        let judged = |changed: &dyn Fn(usize, &mut Pictured)| {
            light(&UNEVEN)
                .judged(ENOUGH_WHERE_ALL_IS_UPSET, |index, picture| {
                    picture.stood = Duration::from_millis(40);
                    changed(index, picture);
                })
                .verdict()
        };

        assert_eq!(judged(&as_it_is), Verdict::Right);
        assert_eq!(
            judged(&|index, picture| picture.step += Duration::from_millis(index as u64 % 5)),
            Verdict::Wrong
        );
        assert_eq!(
            judged(&|_, picture| picture.waited_before_input = REFRESH),
            Verdict::Wrong
        );
        assert_eq!(
            judged(&|_, picture| {
                picture.waited_before_input = REFRESH;
                picture.done = Some(picture.drawn + REFRESH * 3);
            }),
            Verdict::Right
        );
        assert_eq!(
            judged(&|_, picture| picture.stood = Duration::from_millis(4)),
            Verdict::Wrong
        );
        assert_eq!(
            judged(&|_, picture| picture.waited_before_input = REFRESH / 2),
            Verdict::Right
        );
        assert_eq!(
            judged(&|_, picture| picture.held_for = REFRESH * 3),
            Verdict::Wrong
        );
    }

    #[test]
    fn a_card_that_is_always_shared_does_not_excuse_a_pace_that_waits_and_is_late_for_it_now_and_then()
     {
        const ONE_LATE_IN_TWELVE: [u32; 12] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2];
        const LONG_ENOUGH_FOR_A_SPELL: usize = 700;

        let judged_waiting_for = |waited: Duration, count: usize| {
            light(&ONE_LATE_IN_TWELVE)
                .judged(count, |index, picture| {
                    if index % ONE_LATE_IN_TWELVE.len() == ONE_LATE_IN_TWELVE.len() - 1 {
                        picture.waited_before_input = waited;
                        picture.begun -= REFRESH;
                        picture.drawn -= REFRESH;
                    } else {
                        picture.done = Some(picture.drawn + REFRESH / 3);
                    }
                })
                .verdict()
        };

        let long = REFRESH * 3 / 2;

        assert_eq!(
            judged_waiting_for(Duration::ZERO, ENOUGH_WHERE_ALL_IS_UPSET),
            Verdict::Right
        );
        assert_eq!(
            judged_waiting_for(long, ENOUGH_WHERE_ALL_IS_UPSET),
            Verdict::TooSoon
        );
        assert_eq!(
            judged_waiting_for(long, LONG_ENOUGH_FOR_A_SPELL),
            Verdict::Wrong
        );
    }

    #[test]
    fn frames_may_stay_held_for_longer_where_holding_them_for_less_proved_too_little() {
        const HELD_FOR_LESS: usize = 40;

        let judged = |over_what_is_asked: Duration| {
            let pictures = |index: usize, picture: &mut Pictured| {
                if index < HELD_FOR_LESS {
                    picture.held_for = REFRESH;
                    picture.worked += over_what_is_asked;
                    picture.begun -= over_what_is_asked;
                }
            };
            let held_for_two = Paced {
                held_for: 2,
                ..light(&[2])
            };

            held_for_two.judged(ENOUGH, pictures).verdict()
        };

        assert_eq!(judged(REFRESH / 2), Verdict::Right);
        assert_eq!(judged(Duration::ZERO), Verdict::Wrong);
    }

    #[test]
    fn a_pace_that_turns_from_one_refresh_to_two_as_frames_grow_heavier_is_not_wrong() {
        const TURNS_AT: usize = 130;

        let grows_heavier = |index: usize, picture: &mut Pictured| {
            if index >= TURNS_AT {
                picture.held_for = REFRESH * 2;
                picture.asked += REFRESH;
                picture.worked += REFRESH;
                picture.begun -= REFRESH;
            }
        };
        let shown_for: Vec<u32> = (0..ENOUGH)
            .map(|index| if index < TURNS_AT { 1 } else { 2 })
            .collect();

        let mut judge = light(&shown_for).judged(ENOUGH, grows_heavier);

        for left in (TURNS_AT..ENOUGH).rev() {
            judge.pictures.truncate(left);

            assert_ne!(judge.verdict(), Verdict::Wrong, "after {left}: {judge}");
        }
    }

    #[test]
    fn frames_begun_before_their_turn_are_wrong_however_the_machine_upsets_them() {
        let judge = heavy(&[2, 1, 2, 2, 1]).judged(ENOUGH_WHERE_ALL_IS_UPSET, |_, picture| {
            picture.stood = Duration::from_millis(40);
        });

        assert_eq!(judge.verdict(), Verdict::Wrong);
        assert!(
            judge
                .to_string()
                .contains(&format!("{:?}", Misjudged::BegunBeforeItsTurn))
        );
    }

    #[test]
    fn a_picture_the_card_took_long_over_may_be_held_for_longer_than_its_frame_worked() {
        let held_for_two = Paced {
            held_for: 2,
            ..light(&[2])
        };

        let on_the_card_for = |of_a_refresh: f64| {
            held_for_two
                .judged(ENOUGH_WHERE_ALL_IS_UPSET, |_, picture| {
                    picture.done = Some(picture.drawn + REFRESH.mul_f64(of_a_refresh));
                })
                .verdict()
        };

        assert_eq!(on_the_card_for(1.4), Verdict::Right);
        assert_eq!(on_the_card_for(0.4), Verdict::Wrong);
    }

    #[test]
    fn each_thing_a_machine_does_to_a_picture_is_told_apart() {
        let late = Duration::from_millis(11);
        let upset_by = |change: &dyn Fn(&mut Pictured)| {
            let mut judge = light(&[1]).judged(ENOUGH, as_it_is);

            change(judge.pictures.last_mut().expect("pictures"));
            judge.upsets_of(ENOUGH - 1, OVER_WHAT_IS_ASKED)
        };

        assert_eq!(upset_by(&|_| {}), []);
        assert_eq!(
            upset_by(&|picture| picture.worked += late),
            [Upset::WorkedLongerThanAsked]
        );
        assert_eq!(
            upset_by(&|picture| picture.stood += late),
            [Upset::StoodInLineForAProcessor]
        );
        assert_eq!(
            upset_by(&|picture| picture.done = Some(picture.drawn + late)),
            [Upset::StoodInLineForTheCard]
        );
        assert_eq!(
            upset_by(&|picture| picture.seen += REFRESH),
            [Upset::HeldByTheCompositor]
        );
        assert_eq!(
            upset_by(&|picture| picture.let_begin_at = Some(picture.seen - REFRESH + late)),
            [Upset::ToldLateByTheCompositor]
        );
    }
}
