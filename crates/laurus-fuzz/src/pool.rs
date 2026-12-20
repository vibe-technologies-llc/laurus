use std::collections::BTreeSet;

use crate::{Verdict, dice::Dice};

const LEARNT_AT_MOST: usize = 256;

pub struct Pool {
    seeds: Vec<Vec<u8>>,
    learnt: Vec<Vec<u8>>,
    refusals: BTreeSet<u64>,
}

impl Pool {
    pub fn new(seeds: Vec<Vec<u8>>) -> Self {
        Self {
            seeds,
            learnt: Vec::new(),
            refusals: BTreeSet::new(),
        }
    }

    pub fn pick(&self, dice: &mut Dice) -> &[u8] {
        let from = if dice.one_in(2) && !self.learnt.is_empty() {
            &self.learnt
        } else {
            &self.seeds
        };

        dice.one_of(from).map_or(&[], Vec::as_slice)
    }

    pub fn learn(&mut self, input: Vec<u8>, verdict: Verdict, dice: &mut Dice) {
        let worth_keeping = match verdict {
            Verdict::Taken => true,
            Verdict::Refused(reason) => self.refusals.insert(reason),
        };

        if !worth_keeping {
            return;
        }

        if self.learnt.len() < LEARNT_AT_MOST {
            self.learnt.push(input);
        } else {
            let replaced = dice.below(LEARNT_AT_MOST);

            self.learnt[replaced] = input;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LEARNT_AT_MOST, Pool};
    use crate::{Verdict, dice::Dice};

    #[test]
    fn a_reason_to_refuse_is_learnt_from_once() {
        let mut pool = Pool::new(vec![vec![0]]);
        let mut dice = Dice::new(1, "pool");

        pool.learn(vec![1], Verdict::Refused(7), &mut dice);
        pool.learn(vec![2], Verdict::Refused(7), &mut dice);
        pool.learn(vec![3], Verdict::Refused(8), &mut dice);

        assert_eq!(pool.learnt, [[1], [3]]);
    }

    #[test]
    fn what_is_learnt_never_grows_past_its_most() {
        let mut pool = Pool::new(vec![vec![0]]);
        let mut dice = Dice::new(1, "pool");

        for _ in 0..LEARNT_AT_MOST * 3 {
            pool.learn(vec![1], Verdict::Taken, &mut dice);
        }

        assert_eq!(pool.learnt.len(), LEARNT_AT_MOST);
    }
}
