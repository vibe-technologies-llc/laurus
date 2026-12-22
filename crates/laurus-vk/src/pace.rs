use std::{
    num::NonZeroU64,
    thread::{self, ThreadId},
    time::{Duration, Instant},
};

use parking_lot::{Condvar, Mutex};

const AS_LONG_AS_FRAMES_ARE_AWAITED: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BuiltSoFar {
    pub turns: u64,
    pub triangles: u64,
    pub most_in_a_turn: u64,
}

#[derive(Debug)]
struct Purse {
    left: i64,
    in_this_turn: u64,
    turned_at: Option<Instant>,
    turned_by: Option<ThreadId>,
    spent: BuiltSoFar,
}

#[derive(Debug)]
pub struct Pace {
    a_turn: NonZeroU64,
    purse: Mutex<Purse>,
    turned: Condvar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Granted,
    WaitsFor(Duration),
}

impl Purse {
    fn frames_awaited_for(&self, now: Instant) -> Option<Duration> {
        let since = now.saturating_duration_since(self.turned_at?);

        AS_LONG_AS_FRAMES_ARE_AWAITED
            .checked_sub(since)
            .filter(|left| !left.is_zero())
    }

    fn is_turned_by_who_asks(&self) -> bool {
        self.turned_by == Some(thread::current().id())
    }

    fn turns(&mut self, a_turn: u64, now: Instant) {
        self.left = self
            .left
            .saturating_add_unsigned(a_turn)
            .min(a_turn.cast_signed());
        self.in_this_turn = 0;
        self.turned_at = Some(now);
        self.spent.turns += 1;
    }

    fn asked(&mut self, triangles: u64, a_turn: u64, now: Instant) -> Answer {
        let Some(awaited) = self.frames_awaited_for(now) else {
            self.spent.triangles += triangles;

            return Answer::Granted;
        };

        let is_untouched = self.left == a_turn.cast_signed();
        let is_within = i64::try_from(triangles).is_ok_and(|triangles| triangles <= self.left);

        if !is_untouched && !is_within {
            return Answer::WaitsFor(awaited);
        }

        self.left = self.left.saturating_sub_unsigned(triangles);
        self.in_this_turn += triangles;
        self.spent.triangles += triangles;
        self.spent.most_in_a_turn = self.spent.most_in_a_turn.max(self.in_this_turn);

        Answer::Granted
    }
}

impl Pace {
    pub fn of(triangles_a_turn: NonZeroU64) -> Self {
        Self {
            a_turn: triangles_a_turn,
            purse: Mutex::new(Purse {
                left: triangles_a_turn.get().cast_signed(),
                in_this_turn: 0,
                turned_at: None,
                turned_by: None,
                spent: BuiltSoFar::default(),
            }),
            turned: Condvar::new(),
        }
    }

    pub const fn triangles_a_turn(&self) -> u64 {
        self.a_turn.get()
    }

    pub fn turns(&self) {
        let mut purse = self.purse.lock();

        purse.turns(self.a_turn.get(), Instant::now());
        purse.turned_by = Some(thread::current().id());
        self.turned.notify_all();
    }

    pub fn built(&self) -> BuiltSoFar {
        self.purse.lock().spent
    }

    pub(crate) fn is_awaited(&self) -> bool {
        let purse = self.purse.lock();

        !purse.is_turned_by_who_asks() && purse.frames_awaited_for(Instant::now()).is_some()
    }

    pub(crate) fn takes(&self, triangles: u64) {
        let mut purse = self.purse.lock();

        if purse.is_turned_by_who_asks() {
            purse.spent.triangles += triangles;

            return;
        }

        while let Answer::WaitsFor(awaited) =
            purse.asked(triangles, self.a_turn.get(), Instant::now())
        {
            self.turned.wait_for(&mut purse, awaited);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        num::NonZeroU64,
        time::{Duration, Instant},
    };

    use super::{AS_LONG_AS_FRAMES_ARE_AWAITED, Answer, BuiltSoFar, Pace, Purse};

    const A_TURN: u64 = 100;
    const A_FRAME: Duration = Duration::from_millis(16);
    const AS_SOON_AS_ASKED: Duration = Duration::from_millis(50);

    fn full() -> Purse {
        Purse {
            left: A_TURN.cast_signed(),
            in_this_turn: 0,
            turned_at: None,
            turned_by: None,
            spent: BuiltSoFar::default(),
        }
    }

    fn turns_until_granted(purse: &mut Purse, triangles: u64, now: &mut Instant) -> u32 {
        let mut turns = 0;

        while purse.asked(triangles, A_TURN, *now) != Answer::Granted {
            *now += A_FRAME;
            purse.turns(A_TURN, *now);
            turns += 1;
        }

        turns
    }

    #[test]
    fn no_turn_spends_more_than_it_has_and_all_that_was_asked_is_granted_in_the_end() {
        let mut purse = full();
        let mut now = Instant::now();

        purse.turns(A_TURN, now);

        let waited: Vec<u32> = [60, 30, 30, 100, 1, 99]
            .into_iter()
            .map(|triangles| turns_until_granted(&mut purse, triangles, &mut now))
            .collect();

        assert_eq!(waited, [0, 0, 1, 1, 1, 0]);
        assert_eq!(purse.spent.triangles, 320);
        assert_eq!(purse.spent.most_in_a_turn, A_TURN);
    }

    #[test]
    fn what_is_larger_than_a_turn_has_one_to_itself_and_is_paid_for_by_those_after() {
        let mut purse = full();
        let mut now = Instant::now();

        purse.turns(A_TURN, now);

        assert_eq!(turns_until_granted(&mut purse, 10, &mut now), 0);
        assert_eq!(turns_until_granted(&mut purse, 350, &mut now), 1);
        assert_eq!(turns_until_granted(&mut purse, 100, &mut now), 4);
    }

    #[test]
    fn where_no_frame_is_drawn_nothing_waits_for_one() {
        let mut purse = full();
        let now = Instant::now();

        assert_eq!(purse.asked(1000, A_TURN, now), Answer::Granted);

        purse.turns(A_TURN, now);

        assert_eq!(purse.asked(1000, A_TURN, now), Answer::Granted);
        assert_eq!(
            purse.asked(1000, A_TURN, now + A_FRAME),
            Answer::WaitsFor(AS_LONG_AS_FRAMES_ARE_AWAITED - A_FRAME)
        );
        assert_eq!(
            purse.asked(1000, A_TURN, now + AS_LONG_AS_FRAMES_ARE_AWAITED),
            Answer::Granted
        );
    }
    #[test]
    fn who_turns_it_is_never_kept_waiting_by_what_it_builds_itself() {
        let pace = Pace::of(NonZeroU64::MIN);

        pace.turns();

        let begun = Instant::now();

        assert!(!pace.is_awaited());

        pace.takes(A_TURN);
        pace.takes(A_TURN);

        assert!(begun.elapsed() < AS_SOON_AS_ASKED);
    }
}
