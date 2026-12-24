use std::collections::VecDeque;

use crate::net::input::Stepped;

pub const WAIT_BEFORE_ONE_IS_TAKEN: usize = 2;
const MOST_WAITING: usize = 32;
const MOST_TAKEN_IN_A_STEP: usize = 2;
const MOST_OWED: usize = 16;
const STEPS_LOOKED_BACK_ON: u8 = 60;
const OWED_FOR_A_CLOCK_THAT_RUNS_FASTER: usize = 1;

#[derive(Debug)]
pub struct Queued {
    waiting: VecDeque<Stepped>,
    newest: u32,
    gathers: bool,
    owed: usize,
    least_left: usize,
    looked_back_on: u8,
    pub last_taken: Stepped,
}

impl Default for Queued {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            newest: 0,
            gathers: true,
            owed: 0,
            least_left: usize::MAX,
            looked_back_on: 0,
            last_taken: Stepped::default(),
        }
    }
}

impl Queued {
    pub fn hears(&mut self, steps: Vec<Stepped>) {
        for step in steps {
            if step.number > self.newest {
                self.newest = step.number;
                self.waiting.push_back(step);
            }
        }

        while self.waiting.len() > MOST_WAITING {
            let left_out = self
                .waiting
                .iter()
                .position(|step| !step.must_be_heard())
                .unwrap_or(0);

            self.waiting.remove(left_out);
        }
    }

    pub fn starts_over(&mut self) {
        self.waiting.clear();
        self.gathers = true;
    }

    fn drains(&mut self) -> bool {
        self.least_left = self.least_left.min(self.waiting.len());
        self.looked_back_on += 1;

        if self.looked_back_on < STEPS_LOOKED_BACK_ON {
            return false;
        }

        let least_left = std::mem::replace(&mut self.least_left, usize::MAX);

        self.looked_back_on = 0;
        self.owed += OWED_FOR_A_CLOCK_THAT_RUNS_FASTER;
        least_left > WAIT_BEFORE_ONE_IS_TAKEN
    }

    pub fn takes(&mut self) -> Vec<Stepped> {
        self.owed = (self.owed + 1).min(MOST_OWED);

        if self.gathers && self.waiting.len() < WAIT_BEFORE_ONE_IS_TAKEN {
            return Vec::new();
        }

        self.gathers = self.waiting.is_empty();

        let is_behind = self.waiting.len() > WAIT_BEFORE_ONE_IS_TAKEN * 3 || self.drains();
        let most = if is_behind { MOST_TAKEN_IN_A_STEP } else { 1 };
        let taken: Vec<Stepped> = self
            .waiting
            .drain(..most.min(self.waiting.len()).min(self.owed))
            .collect();

        self.owed -= taken.len();

        if let Some(last) = taken.last() {
            self.last_taken = last.clone();
        }

        taken
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MOST_OWED, MOST_WAITING, OWED_FOR_A_CLOCK_THAT_RUNS_FASTER, Queued, STEPS_LOOKED_BACK_ON,
        WAIT_BEFORE_ONE_IS_TAKEN,
    };
    use crate::net::input::{Gets, Stepped};

    fn steps(numbers: impl IntoIterator<Item = u32>) -> Vec<Stepped> {
        numbers
            .into_iter()
            .map(|number| Stepped {
                number,
                ..Stepped::default()
            })
            .collect()
    }

    fn taken(queued: &mut Queued) -> Vec<u32> {
        queued.takes().iter().map(|step| step.number).collect()
    }

    #[test]
    fn a_step_heard_twice_or_late_is_taken_once_and_in_order() {
        let mut queued = Queued::default();

        queued.hears(steps([1]));

        assert_eq!(taken(&mut queued), [0; 0]);

        queued.hears(steps([1, 2, 3]));
        queued.hears(steps([2, 3]));

        let all: Vec<Vec<u32>> = (0..4).map(|_| taken(&mut queued)).collect();

        assert_eq!(all, [vec![1], vec![2], vec![3], vec![]]);
        assert_eq!(queued.last_taken.number, 3);

        queued.hears(steps([2, 4]));

        assert_eq!(taken(&mut queued), [0; 0]);

        queued.hears(steps([5]));

        assert_eq!(taken(&mut queued), [4]);
    }

    #[test]
    fn what_waits_longer_than_it_must_is_caught_up_with() {
        let mut queued = Queued::default();
        let mut sent = 5;

        queued.hears(steps(1..=5));

        for _ in 0..300 {
            sent += 1;
            queued.hears(steps([sent]));
            taken(&mut queued);
        }

        assert!((sent - queued.last_taken.number) as usize <= WAIT_BEFORE_ONE_IS_TAKEN + 1);
    }

    #[test]
    fn what_must_be_heard_is_taken_though_more_waits_than_there_is_room_for() {
        let mut queued = Queued::default();
        let gets_in = Stepped {
            number: 1,
            gets: Some(Gets::In),
            ..Stepped::default()
        };

        queued.hears(vec![gets_in]);
        queued.hears(steps(2..=100));

        assert_eq!(queued.waiting.len(), MOST_WAITING);

        let first = queued.takes();

        assert_eq!(first[0].gets, Some(Gets::In));
    }

    #[test]
    fn one_who_sends_steps_faster_than_they_pass_goes_no_faster_and_fills_no_memory() {
        const PASSED: usize = 600;

        let mut queued = Queued::default();
        let mut count = 0;

        for step in 0..PASSED as u32 {
            queued.hears(steps((step * 4 + 1)..=(step * 4 + 4)));
            count += taken(&mut queued).len();

            assert!(queued.waiting.len() <= MOST_WAITING);
        }

        let for_its_clock =
            PASSED / usize::from(STEPS_LOOKED_BACK_ON) * OWED_FOR_A_CLOCK_THAT_RUNS_FASTER;

        assert!(count <= PASSED + MOST_OWED + for_its_clock, "{count}");
    }
}
