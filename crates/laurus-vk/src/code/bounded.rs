mod turns;

use std::collections::BTreeMap;

use self::turns::{Round, Turns, reached_from};
use super::{
    Function, Refused, Result, Step,
    flow::{Block, Rules, blocks_of},
    grammar::op,
    kinds::{Given, Kinds},
};

pub const MOST_A_CALL_GOES_THROUGH: u32 = 1 << 20;
const AN_ASK_WEIGHS: usize = 64;
const COUNTING_WEIGHS: u64 = 32;
const MOST_OF_A_LOOP_THAT_ENDS: u64 = MOST_A_CALL_GOES_THROUGH as u64 / 4;
const A_MATRIX_WEIGHS: usize = 64;
const A_FUNCTION_OF_THE_SET_WEIGHS: usize = 32;
const A_DIVISION_WEIGHS: usize = 32;
const A_PLACE_FOUND_BY_A_NUMBER_WEIGHS: usize = 256;
const A_WORD_OF_AN_ARRAY_WEIGHS: usize = 64;
const IN_A_FUNCTION: u32 = 7;
const WORD_BITS: u32 = 32;
const UNSIGNED: u32 = 0;
const NOTHING_SAID: u32 = 0;

pub struct Bounded {
    pub declared: Vec<Step>,
    pub functions: Vec<Function>,
}

pub struct Weighed<'a> {
    pub kinds: &'a Kinds,
    pub given: &'a Given,
    pub asks: &'a BTreeMap<u32, usize>,
}

impl Weighed<'_> {
    fn step(&self, step: &Step) -> usize {
        let held = match (step.op, step.operands.as_slice()) {
            (op::STORE, [_, what]) => self
                .given
                .get(what)
                .copied()
                .or_else(|| self.kinds.kind_of(*what)),

            (op::LABEL, _) => None,
            _ => step.result().map(|_| step.operands[0]),
        };

        let beyond_its_words = match step.op {
            op::CALL if self.asks.contains_key(&step.operands[2]) => AN_ASK_WEIGHS,
            op::TRANSPOSE | op::MATRIX_BY_SCALAR..=op::MATRIX_BY_MATRIX => A_MATRIX_WEIGHS,
            op::EXTENDED => A_FUNCTION_OF_THE_SET_WEIGHS,
            op::UNSIGNED_DIVIDE..=op::FLOAT_MODULO => A_DIVISION_WEIGHS,

            op::ACCESS | op::ACCESS_IN_BOUNDS => step.operands[3..]
                .iter()
                .filter(|id| self.kinds.number(**id).is_none())
                .count()
                .saturating_mul(A_PLACE_FOUND_BY_A_NUMBER_WEIGHS),

            _ => 0,
        };

        let held = held.map_or(0, |kind| {
            let words = self.kinds.weight_of(kind);

            if self.kinds.holds_an_array(kind) {
                words.saturating_mul(A_WORD_OF_AN_ARRAY_WEIGHS)
            } else {
                words
            }
        });

        held.saturating_add(step.operands.len() + 1 + beyond_its_words)
    }
}

struct Counter {
    flag: u32,
    word: u32,
    points_at_a_word: u32,
    none: u32,
}

struct Bounding<'a> {
    weighed: &'a Weighed<'a>,
    measured: Measured,
    counter: Counter,
    declared: Vec<Step>,
    next: u32,
}

struct Turn {
    leaves_to: u32,
    goes_on_at: u32,
    weighs: u32,
}

const fn step(op: u32, operands: Vec<u32>) -> Step {
    Step { op, operands }
}

fn heads_a_loop(block: &Block<'_>) -> Option<(u32, u32)> {
    match block.steps {
        [
            ..,
            Step {
                op: op::LOOP_MERGE,
                operands,
            },
            _,
        ] => match operands.as_slice() {
            [leaves_to, goes_on_at, ..] => Some((*leaves_to, *goes_on_at)),
            _ => None,
        },

        _ => None,
    }
}

fn labels_of(numbered: &BTreeMap<u32, usize>) -> Vec<u32> {
    let mut labels = vec![0; numbered.len()];

    for (label, at) in numbered {
        labels[*at] = *label;
    }

    labels
}

type Counted = BTreeMap<u32, u32>;

#[derive(Default)]
struct Measured {
    weighs: BTreeMap<u32, u64>,
    counted: BTreeMap<u32, Counted>,
}

impl Measured {
    fn is_counted(&self, function: u32) -> bool {
        self.counted.contains_key(&function)
    }

    fn block(&self, block: &Block<'_>, weighed: &Weighed<'_>) -> u64 {
        block
            .steps
            .iter()
            .map(|step| {
                let called = step
                    .operands
                    .get(2)
                    .filter(|_| step.op == op::CALL)
                    .and_then(|id| self.weighs.get(id));

                (weighed.step(step) as u64).saturating_add(called.copied().unwrap_or(0))
            })
            .fold(1, u64::saturating_add)
    }

    fn takes_in(
        &mut self,
        function: &Function,
        weighed: &Weighed<'_>,
        leaves_those_that_end: bool,
    ) -> Result<()> {
        let (blocks, numbered) = blocks_of(&function.steps)?;
        let labels = labels_of(&numbered);
        let rules = Rules::of(&blocks);

        let turns = Turns::of(weighed.kinds, &blocks, &numbered, &rules);
        let mut weights: Vec<u64> = blocks
            .iter()
            .map(|block| self.block(block, weighed))
            .collect();
        let mut rounds: Vec<Round> = blocks
            .iter()
            .enumerate()
            .filter_map(|(header, block)| {
                let (leaves_to, goes_on_at) = heads_a_loop(block)?;
                let leaves_to = numbered[&leaves_to];

                Some(Round {
                    header,
                    leaves_to,
                    goes_on_at: numbered[&goes_on_at],
                    blocks: reached_from(&blocks, header, leaves_to),
                })
            })
            .collect();
        let mut counted = Counted::new();

        rounds.sort_by_key(|round| round.blocks.len());

        for round in &rounds {
            let a_turn = round
                .blocks
                .iter()
                .map(|block| weights[*block])
                .fold(COUNTING_WEIGHS, u64::saturating_add);
            let ends_after = turns
                .most(round)
                .filter(|_| leaves_those_that_end)
                .filter(|turns| a_turn.saturating_mul(*turns) <= MOST_OF_A_LOOP_THAT_ENDS);

            match ends_after {
                Some(turns) => {
                    for block in &round.blocks {
                        weights[*block] = weights[*block].saturating_mul(turns);
                    }
                }

                None => {
                    counted.insert(
                        labels[round.header],
                        u32::try_from(a_turn).unwrap_or(u32::MAX),
                    );
                }
            }
        }

        let calls_one_counted = function.calls().any(|id| self.is_counted(id));

        if calls_one_counted || !counted.is_empty() {
            self.counted.insert(function.id, counted);
        }

        self.weighs.insert(
            function.id,
            weights.into_iter().fold(0, u64::saturating_add),
        );

        Ok(())
    }

    fn of(
        functions: &[Function],
        works: u32,
        weighed: &Weighed<'_>,
        leaves_those_that_end: bool,
    ) -> Result<Self> {
        let mut measured = Self::default();
        let mut left: Vec<&Function> = functions.iter().collect();

        while !left.is_empty() {
            let (ready, waiting): (Vec<_>, Vec<_>) = left.iter().partition(|function| {
                function
                    .calls()
                    .all(|id| weighed.asks.contains_key(&id) || measured.weighs.contains_key(&id))
            });

            if ready.is_empty() {
                return Err(Refused::CallsItself);
            }

            for function in ready {
                measured.takes_in(function, weighed, leaves_those_that_end)?;
            }

            left = waiting;
        }

        if measured.weighs[&works] > u64::from(MOST_A_CALL_GOES_THROUGH) {
            return Err(Refused::WeighsTooMuch {
                most: MOST_A_CALL_GOES_THROUGH,
            });
        }

        Ok(measured)
    }
}

impl Bounding<'_> {
    fn fresh(&mut self) -> Result<u32> {
        let id = self.next;

        self.next = id.checked_add(1).ok_or(Refused::NotSpirv)?;

        Ok(id)
    }

    fn holds(&mut self, kind: u32, op: u32, said: &[u32]) -> Result<u32> {
        let id = self.fresh()?;

        self.declared.push(step(op, [&[kind, id], said].concat()));

        Ok(id)
    }

    fn opened(&mut self, function: &Function, left: u32) -> Result<Vec<Step>> {
        let kind = self.weighed.kinds.said_by(&function.steps[0])?;
        let mut taken = vec![self.fresh()?, kind.gives];

        taken.extend(&kind.takes);
        taken.push(self.counter.points_at_a_word);

        let as_said = taken[0];
        let mut opened = function.steps[0].clone();

        self.declared.push(step(op::TYPE_FUNCTION, taken));
        opened.operands[3] = as_said;

        Ok([opened]
            .into_iter()
            .chain(
                function
                    .steps
                    .iter()
                    .filter(|step| step.op == op::PARAMETER)
                    .cloned(),
            )
            .chain([step(
                op::PARAMETER,
                vec![self.counter.points_at_a_word, left],
            )])
            .collect())
    }

    fn counts(
        &mut self,
        turn: &Turn,
        gone_on_from: u32,
        left: u32,
        gives_up: &[Step],
        ends: &Step,
        into: &mut Vec<Step>,
    ) -> Result<()> {
        let Counter {
            flag, word, none, ..
        } = self.counter;
        let weighs = self.holds(word, op::CONSTANT, &[turn.weighs])?;
        let [asks, spent, had, is_spent, has] = [
            self.fresh()?,
            self.fresh()?,
            self.fresh()?,
            self.fresh()?,
            self.fresh()?,
        ];

        into.extend([
            step(op::BRANCH, vec![asks]),
            step(op::LABEL, vec![asks]),
            step(op::LOAD, vec![word, had, left]),
            step(op::UNSIGNED_LESS, vec![flag, is_spent, had, weighs]),
            step(op::SELECTION_MERGE, vec![gone_on_from, NOTHING_SAID]),
            step(op::BRANCH_IF, vec![is_spent, spent, gone_on_from]),
            step(op::LABEL, vec![spent]),
            step(op::STORE, vec![left, none]),
        ]);
        into.extend_from_slice(gives_up);
        into.extend([
            step(op::LABEL, vec![gone_on_from]),
            step(op::INT_SUBTRACT, vec![word, has, had, weighs]),
            step(op::STORE, vec![left, has]),
        ]);

        let parts_within_the_loop = match (ends.op, ends.operands.as_slice()) {
            (op::BRANCH_IF, [_, one, other, ..]) => {
                let leaves = [turn.leaves_to, turn.goes_on_at];

                one != other && !leaves.contains(one) && !leaves.contains(other)
            }

            _ => false,
        };

        if parts_within_the_loop {
            let never = self.fresh()?;

            into.extend([
                step(op::SELECTION_MERGE, vec![never, NOTHING_SAID]),
                ends.clone(),
                step(op::LABEL, vec![never]),
                step(op::UNREACHABLE, Vec::new()),
            ]);
        } else {
            into.push(ends.clone());
        }

        Ok(())
    }

    fn bounded(&mut self, function: &Function) -> Result<Function> {
        let Some(counted) = self.measured.counted.get(&function.id).cloned() else {
            return Ok(function.clone());
        };

        let (blocks, numbered) = blocks_of(&function.steps)?;
        let left = self.fresh()?;
        let gives = function.steps[0].operands[0];

        let labels = labels_of(&numbered);
        let mut gone_on_from = BTreeMap::new();

        for label in counted.keys() {
            gone_on_from.insert(*label, self.fresh()?);
        }

        let gives_up = if self.weighed.kinds.is_nothing(gives) {
            vec![step(op::RETURN, Vec::new())]
        } else {
            let none = self.holds(gives, op::NULL, &[])?;

            vec![step(op::RETURN_VALUE, vec![none])]
        };
        let mut steps = self.opened(function, left)?;

        for (at, block) in blocks.iter().enumerate() {
            steps.push(step(op::LABEL, vec![labels[at]]));

            let body = block.steps.len() - 1;

            for one in &block.steps[..body] {
                let mut one = one.clone();

                match one.op {
                    op::PHI => {
                        for from in one.operands[2..].iter_mut().skip(1).step_by(2) {
                            *from = gone_on_from.get(from).copied().unwrap_or(*from);
                        }
                    }

                    op::CALL if self.measured.is_counted(one.operands[2]) => {
                        one.operands.push(left);
                    }

                    _ => {}
                }

                steps.push(one);
            }

            let ends = &block.steps[body];

            match heads_a_loop(block).zip(counted.get(&labels[at])) {
                Some(((leaves_to, goes_on_at), weighs)) => {
                    let turn = Turn {
                        leaves_to,
                        goes_on_at,
                        weighs: *weighs,
                    };

                    self.counts(
                        &turn,
                        gone_on_from[&labels[at]],
                        left,
                        &gives_up,
                        ends,
                        &mut steps,
                    )?;
                }

                None => steps.push(ends.clone()),
            }
        }

        steps.push(step(op::FUNCTION_END, Vec::new()));

        Ok(Function {
            id: function.id,
            steps,
        })
    }
}

pub fn bounded(
    functions: &[Function],
    works: u32,
    first_free: u32,
    weighed: &Weighed<'_>,
) -> Result<Bounded> {
    let measured = Measured::of(functions, works, weighed, true)
        .or_else(|_| Measured::of(functions, works, weighed, false))?;

    if measured.counted.is_empty() {
        return Ok(Bounded {
            declared: Vec::new(),
            functions: functions.to_vec(),
        });
    }

    let last = first_free.checked_add(4).ok_or(Refused::NotSpirv)?;
    let [flag, word, points_at_a_word, none] =
        [first_free, first_free + 1, first_free + 2, first_free + 3];

    let mut bounding = Bounding {
        weighed,
        measured,
        counter: Counter {
            flag,
            word,
            points_at_a_word,
            none,
        },
        declared: vec![
            step(op::TYPE_BOOL, vec![flag]),
            step(op::TYPE_INT, vec![word, WORD_BITS, UNSIGNED]),
            step(
                op::TYPE_POINTER,
                vec![points_at_a_word, IN_A_FUNCTION, word],
            ),
            step(op::CONSTANT, vec![word, none, 0]),
        ],
        next: last,
    };

    let functions = functions
        .iter()
        .map(|function| bounding.bounded(function))
        .collect::<Result<_>>()?;

    Ok(Bounded {
        declared: bounding.declared,
        functions,
    })
}
