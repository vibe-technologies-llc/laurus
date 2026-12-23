use std::collections::{BTreeMap, BTreeSet};

use super::super::{
    Step,
    flow::{Block, Rules, come_from},
    grammar::op,
    kinds::Kinds,
};

const LEAST_OF_TWO_UNSIGNED: u32 = 38;
const LEAST_OF_TWO_SIGNED: u32 = 39;
const MOST_OF_TWO_UNSIGNED: u32 = 41;
const MOST_OF_TWO_SIGNED: u32 = 42;
const LONGEST_STEP: i64 = 1 << 20;
const TESTED_AFTER_IT_ENDED: i64 = 2;
const MOST_BLOCKS_LOOKED_THROUGH: usize = 1024;
const MOST_TESTS_LOOKED_AT: usize = 8;

pub struct Round {
    pub header: usize,
    pub leaves_to: usize,
    pub goes_on_at: usize,
    pub blocks: BTreeSet<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Goes {
    Below(bool),
    Above(bool),
}

#[derive(Clone, Copy)]
struct While {
    goes: Goes,
    is_signed: bool,
}

struct Turning {
    begins: u32,
    by: i64,
}

struct Made<'a> {
    block: usize,
    step: &'a Step,
}

struct Stored {
    block: usize,
    what: u32,
}

pub struct Turns<'a> {
    kinds: &'a Kinds,
    blocks: &'a [Block<'a>],
    numbered: &'a BTreeMap<u32, usize>,
    rules: &'a Rules,
    made: BTreeMap<u32, Made<'a>>,
    stored: BTreeMap<u32, Vec<Stored>>,
    come_from: Vec<BTreeSet<usize>>,
}

pub fn reached_from(blocks: &[Block<'_>], from: usize, but: usize) -> BTreeSet<usize> {
    let mut met = BTreeSet::from([from]);
    let mut left = vec![from];

    while let Some(at) = left.pop() {
        for to in &blocks[at].goes_to {
            if *to != but && met.insert(*to) {
                left.push(*to);
            }
        }
    }

    met
}

impl While {
    const fn of(op: u32) -> Option<Self> {
        let goes = match op {
            op::UNSIGNED_MORE | op::SIGNED_MORE => Goes::Above(false),
            op::UNSIGNED_AT_LEAST | op::SIGNED_AT_LEAST => Goes::Above(true),
            op::UNSIGNED_LESS | op::SIGNED_LESS => Goes::Below(false),
            op::UNSIGNED_AT_MOST | op::SIGNED_AT_MOST => Goes::Below(true),
            _ => return None,
        };

        Some(Self {
            goes,
            is_signed: matches!(
                op,
                op::SIGNED_MORE | op::SIGNED_AT_LEAST | op::SIGNED_LESS | op::SIGNED_AT_MOST
            ),
        })
    }

    const fn turned_about(self) -> Self {
        Self {
            goes: match self.goes {
                Goes::Below(too) => Goes::Above(too),
                Goes::Above(too) => Goes::Below(too),
            },
            ..self
        }
    }

    const fn otherwise(self) -> Self {
        Self {
            goes: match self.goes {
                Goes::Below(too) => Goes::Above(!too),
                Goes::Above(too) => Goes::Below(!too),
            },
            ..self
        }
    }

    fn read(self, word: u32) -> i64 {
        if self.is_signed {
            i64::from(word.cast_signed())
        } else {
            i64::from(word)
        }
    }

    fn holds(self, number: i64) -> bool {
        if self.is_signed {
            i32::try_from(number).is_ok()
        } else {
            u32::try_from(number).is_ok()
        }
    }
}

fn stored_by_name(blocks: &[Block<'_>]) -> BTreeMap<u32, Vec<Stored>> {
    let steps = || {
        blocks
            .iter()
            .enumerate()
            .flat_map(|(at, block)| block.steps.iter().map(move |step| (at, step)))
    };
    let mut stored: BTreeMap<u32, Vec<Stored>> = steps()
        .filter(|(_, step)| step.op == op::VARIABLE)
        .map(|(_, step)| (step.operands[1], Vec::new()))
        .collect();

    for (block, step) in steps() {
        let handed_on = match (step.op, step.operands.as_slice()) {
            (op::VARIABLE | op::LOAD, _) => &[],

            (op::STORE, [held_in, handed_on @ ..]) => {
                if let (Some(stored), Some(what)) = (stored.get_mut(held_in), handed_on.first()) {
                    stored.push(Stored { block, what: *what });
                }

                handed_on
            }

            (_, operands) => operands,
        };

        for id in handed_on {
            stored.remove(id);
        }
    }

    stored
}

impl<'a> Turns<'a> {
    pub fn of(
        kinds: &'a Kinds,
        blocks: &'a [Block<'a>],
        numbered: &'a BTreeMap<u32, usize>,
        rules: &'a Rules,
    ) -> Self {
        let mut made = BTreeMap::new();

        for (block, one) in blocks.iter().enumerate() {
            for step in one.steps {
                if let Some(id) = step.result() {
                    made.insert(id, Made { block, step });
                }
            }
        }

        Self {
            kinds,
            blocks,
            numbered,
            rules,
            made,
            stored: stored_by_name(blocks),
            come_from: come_from(blocks),
        }
    }

    fn bound(&self, id: u32, held: While) -> Option<i64> {
        if let Some(word) = self.kinds.number(id) {
            return Some(held.read(word));
        }

        let wanted = match (held.goes, held.is_signed) {
            (Goes::Below(_), false) => LEAST_OF_TWO_UNSIGNED,
            (Goes::Below(_), true) => LEAST_OF_TWO_SIGNED,
            (Goes::Above(_), false) => MOST_OF_TWO_UNSIGNED,
            (Goes::Above(_), true) => MOST_OF_TWO_SIGNED,
        };
        let step = self
            .made
            .get(&id)
            .map(|made| made.step)
            .filter(|step| step.op == op::EXTENDED)?;
        let [_, _, _, number, one, other] = step.operands.as_slice() else {
            return None;
        };

        [one, other]
            .into_iter()
            .find_map(|id| self.kinds.number(*id))
            .filter(|_| *number == wanted)
            .map(|word| held.read(word))
    }

    fn made_in(&self, id: u32, round: &Round) -> Option<&Step> {
        self.made
            .get(&id)
            .filter(|made| round.blocks.contains(&made.block))
            .map(|made| made.step)
    }

    fn loaded_from(&self, id: u32, round: &Round) -> Option<u32> {
        match self.made_in(id, round)? {
            Step {
                op: op::LOAD,
                operands,
            } => operands.get(2).copied(),
            _ => None,
        }
    }

    fn moved_on(&self, id: u32, round: &Round) -> Option<(u32, i64)> {
        let made = self.made_in(id, round)?;
        let [_, _, first, second] = made.operands.as_slice() else {
            return None;
        };
        let by = |id: &u32| {
            self.kinds
                .number(*id)
                .map(|word| i64::from(word.cast_signed()))
        };

        match made.op {
            op::INT_ADD => self
                .loaded_from(*first, round)
                .zip(by(second))
                .or_else(|| self.loaded_from(*second, round).zip(by(first))),

            op::INT_SUBTRACT => self
                .loaded_from(*first, round)
                .zip(by(second).map(|by| -by)),

            _ => None,
        }
    }

    fn is_gone_through_once_a_turn(&self, block: usize, round: &Round) -> bool {
        let comes_round_within = self.blocks[block].goes_to.iter().any(|to| {
            *to != round.header && reached_from(self.blocks, *to, round.header).contains(&block)
        });

        self.rules.rules_over(block, round.goes_on_at) && !comes_round_within
    }

    fn held_before(&self, held_in: u32, round: &Round) -> Option<u32> {
        let mut at = round.header;

        for _ in 0..MOST_BLOCKS_LOOKED_THROUGH {
            let mut outside = self.come_from[at]
                .iter()
                .filter(|from| !round.blocks.contains(from));

            let (Some(from), None) = (outside.next(), outside.next()) else {
                return None;
            };
            let last = self.blocks[*from]
                .steps
                .iter()
                .rev()
                .find(|step| step.op == op::STORE && step.operands[0] == held_in);

            if let Some(step) = last {
                return self.kinds.number(step.operands[1]);
            }

            at = *from;
        }

        None
    }

    fn turning(&self, id: u32, round: &Round) -> Option<Turning> {
        let held_in = self
            .loaded_from(id, round)
            .or_else(|| self.moved_on(id, round).map(|(held_in, _)| held_in))?;
        let mut stored = self
            .stored
            .get(&held_in)?
            .iter()
            .filter(|stored| round.blocks.contains(&stored.block));

        let (Some(stored), None) = (stored.next(), stored.next()) else {
            return None;
        };
        let (moved_on_from, by) = self.moved_on(stored.what, round)?;
        let is_told_by = stored.what == id || self.loaded_from(id, round).is_some();

        let turns = moved_on_from == held_in
            && is_told_by
            && by != 0
            && by.abs() <= LONGEST_STEP
            && self.is_gone_through_once_a_turn(stored.block, round);

        turns
            .then(|| self.held_before(held_in, round))
            .flatten()
            .map(|begins| Turning { begins, by })
    }

    fn goes_while(&self, block: &Block<'_>, round: &Round) -> Option<i64> {
        let [asked, yes, no, ..] = block
            .steps
            .last()
            .filter(|ends| ends.op == op::BRANCH_IF)?
            .operands
            .as_slice()
        else {
            return None;
        };
        let made = self.made_in(*asked, round)?;
        let held = While::of(made.op)?;
        let [_, _, one, other] = made.operands.as_slice() else {
            return None;
        };

        let leaves = |label: &u32| {
            self.numbered.get(label).is_some_and(|at| {
                *at == round.leaves_to
                    || !reached_from(self.blocks, *at, round.leaves_to)
                        .iter()
                        .any(|met| *met == round.goes_on_at || *met == round.header)
            })
        };
        let (held, turning, bound) = match self.turning(*one, round) {
            Some(turning) => (held, turning, other),
            None => (held.turned_about(), self.turning(*other, round)?, one),
        };

        let held = match (leaves(yes), leaves(no)) {
            (false, true) => held,
            (true, false) => held.otherwise(),
            _ => return None,
        };
        let begins = held.read(turning.begins);

        let bound = self.bound(*bound, held)?;
        let by = turning.by;

        let (last, left) = match held.goes {
            Goes::Below(too) if by > 0 => {
                let last = bound - i64::from(!too);

                (last, last - begins)
            }

            Goes::Above(too) if by < 0 => {
                let last = bound + i64::from(!too);

                (last, begins - last)
            }

            _ => return None,
        };
        let is_never_past_what_is_held = held.holds(last + by) && held.holds(begins + by);

        is_never_past_what_is_held.then(|| left.max(0) / by.abs() + 1 + TESTED_AFTER_IT_ENDED)
    }

    pub fn most(&self, round: &Round) -> Option<u64> {
        if round.blocks.len() > MOST_BLOCKS_LOOKED_THROUGH {
            return None;
        }

        round
            .blocks
            .iter()
            .filter(|block| self.rules.rules_over(**block, round.goes_on_at))
            .map(|block| &self.blocks[*block])
            .filter(|block| {
                block
                    .steps
                    .last()
                    .is_some_and(|ends| ends.op == op::BRANCH_IF)
            })
            .take(MOST_TESTS_LOOKED_AT)
            .filter_map(|block| self.goes_while(block, round))
            .min()
            .and_then(|turns| u64::try_from(turns).ok())
    }
}
