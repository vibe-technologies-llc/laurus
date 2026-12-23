use std::collections::BTreeMap;

use super::{
    AS_THE_HOOK_IS_CALLED, Code, FLOAT, FLOATS, FOUND, FREE, GIVEN, HALF, HOOK, IN_A_FUNCTION,
    INTO, INTO_FLOATS, Module, Passed, Refused, SEAM, SET, Said, Seam, Signature, UNSIGNED, WORD,
    WORD_AS, going_round, joined,
};
use crate::code::{
    Step,
    bounded::MOST_A_CALL_GOES_THROUGH,
    grammar::op,
    joined_among,
    words::{all_of, text_in},
};

const AS_IT_WAS: [f32; 3] = [7.0, 8.0, 9.0];
const MOST_STEPS: usize = 40_000_000;
const FLAG: u32 = 300;
const NONE: u32 = 301;
const ONE: u32 = 302;
const TIMES: u32 = 303;
const LABELS: u32 = 400;
const LEAST_OF_TWO: u32 = 38;
const BEGINS: u32 = 310;
const BY: u32 = 311;
const LIMIT: u32 = 312;
const INTO_A_NUMBER: u32 = 313;
const OUTER: u32 = 500;
const INNER: u32 = 520;
const HELD_IN: u32 = 100;
const MOVED: u32 = 200;
const ELSEWHERE: u32 = 800;
const MOST_STEPS_OF_A_LOOP_THAT_ENDS: usize = MOST_A_CALL_GOES_THROUGH as usize / 4;
const EDGES: [u32; 9] = [
    0,
    1,
    5,
    200,
    0x7fff_ffff,
    0x8000_0000,
    0x8000_0003,
    0xffff_ff00,
    0xffff_ffff,
];
const STEPS: [u32; 7] = [0, 1, 7, 0x7fff_ffff, 0x8000_0000, 0xffff_fffd, 0xffff_ffff];

type Value = Vec<u32>;

struct Ran {
    steps: usize,
    found: [f32; 3],
}

struct Machine {
    functions: BTreeMap<u32, Vec<Step>>,
    fixed: BTreeMap<u32, Value>,
    memory: Vec<Value>,
    steps: usize,
}

impl Machine {
    fn loaded(words: &[u32]) -> (Self, u32) {
        let mut machine = Self {
            functions: BTreeMap::new(),
            fixed: BTreeMap::new(),
            memory: Vec::new(),
            steps: 0,
        };
        let mut hook = 0;
        let mut open: Option<(u32, Vec<Step>)> = None;

        for one in all_of(words).expect("SPIR-V") {
            let step = Step {
                op: one.op,
                operands: one.operands.to_vec(),
            };

            match (one.op, one.operands) {
                (op::NAME, [id, name @ ..]) => {
                    if text_in(name).is_some_and(|(name, _)| name == HOOK) {
                        hook = *id;
                    }
                }

                (op::CONSTANT, [_, id, value]) => {
                    machine.fixed.insert(*id, vec![*value]);
                }

                (op::NULL, [_, id]) => {
                    machine.fixed.insert(*id, vec![0]);
                }

                (op::FUNCTION, [_, id, ..]) => open = Some((*id, vec![step])),

                (op::FUNCTION_END, _) => {
                    machine.functions.extend(open.take());
                }

                _ => {
                    if let Some((_, steps)) = &mut open {
                        steps.push(step);
                    }
                }
            }
        }

        (machine, hook)
    }

    fn called(&mut self, function: u32, given: &[Value]) -> Value {
        let steps = self.functions[&function].clone();
        let labels: BTreeMap<u32, usize> = steps
            .iter()
            .enumerate()
            .filter(|(_, step)| step.op == op::LABEL)
            .map(|(at, step)| (step.operands[0], at))
            .collect();
        let mut held = self.fixed.clone();

        for (step, value) in steps
            .iter()
            .filter(|step| step.op == op::PARAMETER)
            .zip(given)
        {
            held.insert(step.operands[1], value.clone());
        }

        let mut at = labels.values().copied().min().expect("a block");

        let mut now = steps[at].operands[0];

        loop {
            at += 1;
            self.steps += 1;

            assert!(self.steps < MOST_STEPS, "it goes on without an end");

            let step = &steps[at];
            let said = step.operands.as_slice();
            let of = |id: u32| held[&id][0];
            let real = |id: u32| f32::from_bits(of(id));

            let goes_to = match step.op {
                op::BRANCH => Some(said[0]),
                op::BRANCH_IF => Some(if of(said[0]) != 0 { said[1] } else { said[2] }),
                op::RETURN => return Vec::new(),
                op::RETURN_VALUE => return held[&said[0]].clone(),
                op::UNREACHABLE => panic!("what is never reached was"),
                _ => None,
            };

            if let Some(label) = goes_to {
                let from = now;

                now = label;
                at = labels[&label];

                let met: Vec<(u32, Value)> = steps[at + 1..]
                    .iter()
                    .take_while(|step| step.op == op::PHI)
                    .map(|step| {
                        let (pairs, _) = step.operands[2..].as_chunks::<2>();
                        let [id, _] = pairs
                            .iter()
                            .find(|[_, label]| *label == from)
                            .expect("a value from where it came");

                        (step.operands[1], held[id].clone())
                    })
                    .collect();

                at += met.len();
                held.extend(met);

                continue;
            }

            let made = match step.op {
                op::SELECTION_MERGE | op::LOOP_MERGE => continue,

                op::STORE => {
                    let [into, what] = [of(said[0]), said[1]];

                    self.memory[into as usize] = held[&what].clone();

                    continue;
                }

                op::VARIABLE => {
                    self.memory
                        .push(said.get(3).map_or(vec![0; 3], |id| held[id].clone()));

                    vec![self.memory.len() as u32 - 1]
                }

                op::LOAD => self.memory[of(said[2]) as usize].clone(),

                op::CALL => {
                    let given: Vec<Value> = said[3..].iter().map(|id| held[id].clone()).collect();

                    self.called(said[2], &given)
                }

                op::INT_ADD => vec![of(said[2]).wrapping_add(of(said[3]))],
                op::INT_SUBTRACT => vec![of(said[2]).wrapping_sub(of(said[3]))],
                op::INT_EQUAL => vec![u32::from(of(said[2]) == of(said[3]))],

                op::UNSIGNED_MORE..=op::SIGNED_AT_MOST => {
                    let [one, other] = [of(said[2]), of(said[3])];

                    let [one, other] = if step.op % 2 == 1 {
                        [one, other].map(|word| i64::from(word.cast_signed()))
                    } else {
                        [one, other].map(i64::from)
                    };

                    vec![u32::from(match (step.op - op::UNSIGNED_MORE) / 2 {
                        0 => one > other,
                        1 => one >= other,
                        2 => one < other,
                        _ => one <= other,
                    })]
                }

                op::EXTENDED if said[3] == LEAST_OF_TWO => {
                    vec![of(said[4]).min(of(said[5]))]
                }

                op::UNSIGNED_TO_FLOAT => vec![(of(said[2]) as f32).to_bits()],
                op::EXTENDED => vec![real(said[4]).sqrt().to_bits()],
                op::CONSTRUCT => said[2..].iter().map(|id| of(*id)).collect(),
                op => panic!("instruction {op} is not run here"),
            };

            held.insert(said[1], made);
        }
    }
}

fn ran(module: &Module, given: u32) -> Ran {
    let code = module.read().expect("code to take");
    let engine = Module::of_the_engine().written();

    let whole = joined(&engine, HOOK, &SEAM, &code).expect("code that joins");

    Code::read(&whole, &AS_THE_HOOK_IS_CALLED).expect("a whole again");

    let (mut machine, hook) = Machine::loaded(&whole);

    machine.memory.push(AS_IT_WAS.map(f32::to_bits).to_vec());
    machine.called(hook, &[vec![given], vec![0]]);

    let found = [0, 1, 2].map(|at| f32::from_bits(machine.memory[0][at]));

    Ran {
        steps: machine.steps,
        found,
    }
}

#[test]
fn of_several_codes_the_one_whose_number_is_asked_for_works_and_none_for_another() {
    let codes = [
        Module::of_a_material(),
        calling_from_a_loop(20),
        without_an_end(),
    ]
    .map(|module| module.read().expect("code to take"));
    let numbered: Vec<(u32, &Code)> = [3, 8, 11].into_iter().zip(&codes).collect();
    let engine = Module::choosing_among_several().written();
    let hook = Seam {
        works: Signature {
            name: HOOK,
            takes: &[
                Passed::Unsigned(1),
                Passed::Unsigned(1),
                Passed::ChangedFloat(3),
            ],
            ..SEAM.works
        },
        ..SEAM
    };

    let whole = joined_among(&engine, HOOK, &SEAM, &numbered).expect("codes that join");
    let nobody = joined_among(&engine, HOOK, &SEAM, &[]).expect("a hook with none");
    let found_by = |words: &[u32], number: u32| {
        let (mut machine, hook) = Machine::loaded(words);

        machine.memory.push(AS_IT_WAS.map(f32::to_bits).to_vec());
        machine.called(hook, &[vec![number], vec![4], vec![0]]);

        [0, 1, 2].map(|at| f32::from_bits(machine.memory[0][at]))
    };

    for joined in [&whole, &nobody] {
        Code::read(joined, &hook).expect("a whole again");
    }

    assert_eq!(found_by(&whole, 3), ran(&Module::of_a_material(), 4).found);
    assert_eq!(found_by(&whole, 8), ran(&calling_from_a_loop(20), 4).found);
    assert_ne!(found_by(&whole, 3), found_by(&whole, 8));
    assert_eq!(found_by(&whole, 11), AS_IT_WAS);
    assert_eq!(found_by(&whole, 4), AS_IT_WAS);
    assert_eq!(found_by(&nobody, 3), AS_IT_WAS);
}

fn with_numbers(times: u32) -> Module {
    Module::of_a_material()
        .declaring((op::TYPE_BOOL, vec![FLAG]))
        .declaring((op::CONSTANT, vec![UNSIGNED, NONE, 0]))
        .declaring((op::CONSTANT, vec![UNSIGNED, ONE, 1]))
        .declaring((op::CONSTANT, vec![UNSIGNED, TIMES, times]))
}

fn gives_as_floats(id: u32) -> Said {
    vec![
        (op::UNSIGNED_TO_FLOAT, vec![FLOAT, FREE + 90, id]),
        (op::CONSTRUCT, vec![FLOATS, FOUND, FREE + 90, HALF, HALF]),
        (op::STORE, vec![INTO, FOUND]),
        (op::RETURN, vec![]),
    ]
}

fn a_loop(at: u32, comes_from: u32, turned: Said, adds: u32) -> (Said, u32) {
    let [round, within, again, out, turn, sum, next, more, is_done] =
        [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|one| at + one);

    let steps = [
        (op::BRANCH, vec![round]),
        (op::LABEL, vec![round]),
        (op::PHI, vec![UNSIGNED, turn, NONE, comes_from, next, again]),
        (op::PHI, vec![UNSIGNED, sum, NONE, comes_from, more, again]),
        (op::INT_EQUAL, vec![FLAG, is_done, turn, TIMES]),
        (op::LOOP_MERGE, vec![out, again, 0]),
        (op::BRANCH_IF, vec![is_done, out, within]),
        (op::LABEL, vec![within]),
    ]
    .into_iter()
    .chain(turned)
    .chain([
        (op::INT_ADD, vec![UNSIGNED, more, sum, adds]),
        (op::BRANCH, vec![again]),
        (op::LABEL, vec![again]),
        (op::INT_ADD, vec![UNSIGNED, next, turn, ONE]),
        (op::BRANCH, vec![round]),
        (op::LABEL, vec![out]),
    ])
    .collect();

    (steps, sum)
}

pub fn without_an_end() -> Module {
    let [round, within, again, out] = [0, 1, 2, 3].map(|one| LABELS + one);

    with_numbers(0).doing([
        (op::BRANCH, vec![round]),
        (op::LABEL, vec![round]),
        (op::LOOP_MERGE, vec![out, again, 0]),
        (op::BRANCH, vec![within]),
        (op::LABEL, vec![within]),
        (op::BRANCH, vec![again]),
        (op::LABEL, vec![again]),
        (op::BRANCH, vec![round]),
        (op::LABEL, vec![out]),
    ])
}

fn a_function_that_loops(id: u32) -> Said {
    let (steps, sum) = a_loop(LABELS + 200, id + 2, Vec::new(), id + 1);

    [
        (op::FUNCTION, vec![UNSIGNED, id, 0, WORD_AS]),
        (op::PARAMETER, vec![UNSIGNED, id + 1]),
        (op::LABEL, vec![id + 2]),
    ]
    .into_iter()
    .chain(steps)
    .chain([(op::RETURN_VALUE, vec![sum]), (op::FUNCTION_END, vec![])])
    .collect()
}

pub fn calling_from_a_loop(times: u32) -> Module {
    let called = 900;
    let asked = LABELS + 50;

    let (steps, sum) = a_loop(
        LABELS,
        13,
        vec![(op::CALL, vec![UNSIGNED, asked, called, ONE])],
        asked,
    );

    with_numbers(times)
        .doing_only(steps.into_iter().chain(gives_as_floats(sum)))
        .beside(a_function_that_loops(called))
}

#[test]
fn a_loop_that_ends_gives_what_it_gave() {
    for times in [0, 1, 5, 4000] {
        let (steps, sum) = a_loop(LABELS, 13, Vec::new(), GIVEN);

        let module = with_numbers(times).doing_only(steps.into_iter().chain(gives_as_floats(sum)));

        assert_eq!(ran(&module, 3).found, [(times * 3) as f32, 0.5, 0.5]);
    }
}

#[test]
fn a_loop_without_an_end_is_left_and_what_was_there_stands() {
    let ran = ran(&without_an_end(), 3);

    assert_eq!(ran.found, AS_IT_WAS);
    assert!(ran.steps > 100_000);
    assert!(ran.steps < MOST_A_CALL_GOES_THROUGH as usize);
}

#[test]
fn a_loop_in_what_a_loop_calls_counts_against_the_same_budget() {
    let few = ran(&calling_from_a_loop(20), 0);
    let too_many = ran(&calling_from_a_loop(1_000_000), 0);

    assert_eq!(few.found, [400.0, 0.5, 0.5]);
    assert_eq!(too_many.found, AS_IT_WAS);
    assert!(too_many.steps < MOST_A_CALL_GOES_THROUGH as usize);
}

#[test]
fn a_loop_within_a_loop_counts_against_the_same_budget() {
    let within = |times| {
        let (inner, had) = a_loop(LABELS + 100, LABELS + 1, Vec::new(), ONE);

        let (steps, sum) = a_loop(LABELS, 13, inner, had);

        with_numbers(times).doing_only(steps.into_iter().chain(gives_as_floats(sum)))
    };

    assert_eq!(ran(&within(30), 0).found, [900.0, 0.5, 0.5]);
    assert_eq!(ran(&within(1_000_000), 0).found, AS_IT_WAS);
}

#[test]
fn a_loop_left_from_within_and_split_in_two_goes_as_it_went() {
    let [
        round,
        one,
        other,
        both,
        again,
        out,
        is_first,
        turn,
        next,
        is_done,
    ] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map(|step| LABELS + step);

    let split = with_numbers(6).doing_only(
        [
            (op::BRANCH, vec![round]),
            (op::LABEL, vec![round]),
            (op::PHI, vec![UNSIGNED, turn, NONE, 13, next, again]),
            (op::INT_EQUAL, vec![FLAG, is_first, turn, NONE]),
            (op::LOOP_MERGE, vec![out, again, 0]),
            (op::BRANCH_IF, vec![is_first, one, other]),
            (op::LABEL, vec![one]),
            (op::BRANCH, vec![again]),
            (op::LABEL, vec![other]),
            (op::INT_EQUAL, vec![FLAG, is_done, turn, TIMES]),
            (op::BRANCH_IF, vec![is_done, out, again]),
            (op::LABEL, vec![again]),
            (op::INT_ADD, vec![UNSIGNED, next, turn, ONE]),
            (op::BRANCH, vec![round]),
            (op::LABEL, vec![out]),
            (op::PHI, vec![UNSIGNED, both, turn, other]),
        ]
        .into_iter()
        .chain(gives_as_floats(both)),
    );

    assert_eq!(ran(&split, 0).found, [6.0, 0.5, 0.5]);
}

#[test]
fn a_turn_weighs_what_it_goes_through_and_a_question_far_more() {
    let turns_of = |turned: Said| {
        let (steps, sum) = a_loop(LABELS, 13, turned, ONE);

        let module =
            with_numbers(1_000_000).doing_only(steps.into_iter().chain(gives_as_floats(sum)));
        let ran = ran(&module, 0);

        assert_eq!(ran.found, AS_IT_WAS);

        ran.steps
    };
    let asks = (op::CALL, vec![UNSIGNED, LABELS + 60, WORD, GIVEN]);

    assert!(turns_of(vec![asks]) < turns_of(Vec::new()));
}

pub struct Turned {
    begins: u32,
    by: u32,
    limit: u32,
    while_it_is: u32,
    leaves_where_it_holds: bool,
    tests_the_next: bool,
}

impl Turned {
    pub const EIGHT_TIMES: Self = Self {
        begins: 0,
        by: 1,
        limit: 8,
        while_it_is: op::UNSIGNED_LESS,
        leaves_where_it_holds: false,
        tests_the_next: false,
    };

    fn around(&self, at: u32, limit: u32, moves_on: Said, within: Said) -> Said {
        let [round, test, goes_on, again, out, turn, holds] =
            [0, 1, 2, 3, 4, 5, 6].map(|one| at + one);

        let (before, after) = if self.tests_the_next {
            (moves_on, within)
        } else {
            (Vec::new(), [within, moves_on].concat())
        };
        let [yes, no] = if self.leaves_where_it_holds {
            [out, goes_on]
        } else {
            [goes_on, out]
        };

        [
            vec![
                (op::STORE, vec![HELD_IN + at, BEGINS]),
                (op::BRANCH, vec![round]),
                (op::LABEL, vec![round]),
                (op::LOOP_MERGE, vec![out, again, 0]),
                (op::BRANCH, vec![test]),
                (op::LABEL, vec![test]),
            ],
            before,
            vec![
                (op::LOAD, vec![UNSIGNED, turn, HELD_IN + at]),
                (self.while_it_is, vec![FLAG, holds, turn, limit]),
                (op::SELECTION_MERGE, vec![goes_on, 0]),
                (op::BRANCH_IF, vec![holds, yes, no]),
                (op::LABEL, vec![goes_on]),
            ],
            after,
            vec![
                (op::BRANCH, vec![again]),
                (op::LABEL, vec![again]),
                (op::BRANCH, vec![round]),
                (op::LABEL, vec![out]),
            ],
        ]
        .concat()
    }

    fn holding(&self, turns: Said) -> Module {
        with_numbers(0)
            .declaring((op::CONSTANT, vec![UNSIGNED, BEGINS, self.begins]))
            .declaring((op::CONSTANT, vec![UNSIGNED, BY, self.by]))
            .declaring((op::CONSTANT, vec![UNSIGNED, LIMIT, self.limit]))
            .declaring((
                op::TYPE_POINTER,
                vec![INTO_A_NUMBER, IN_A_FUNCTION, UNSIGNED],
            ))
            .doing(turns)
            .doing([OUTER, INNER].map(|at| {
                (
                    op::VARIABLE,
                    vec![INTO_A_NUMBER, HELD_IN + at, IN_A_FUNCTION],
                )
            }))
    }

    pub fn module(&self) -> Module {
        self.holding(self.around(OUTER, LIMIT, moves_on(OUTER), Vec::new()))
    }
}

fn moves_on(at: u32) -> Said {
    let [had, has] = [MOVED + at, MOVED + at + 1];

    vec![
        (op::LOAD, vec![UNSIGNED, had, HELD_IN + at]),
        (op::INT_ADD, vec![UNSIGNED, has, had, BY]),
        (op::STORE, vec![HELD_IN + at, has]),
    ]
}

#[test]
fn a_loop_that_is_left_uncounted_ends_whatever_it_begins_steps_and_stops_at() {
    let mut left_alone = 0;
    let mut tried = 0;

    for begins in EDGES {
        for by in STEPS {
            for limit in EDGES {
                for while_it_is in op::UNSIGNED_MORE..=op::SIGNED_AT_MOST {
                    for how in 0..4 {
                        let turned = Turned {
                            begins,
                            by,
                            limit,
                            while_it_is,
                            leaves_where_it_holds: how & 1 != 0,
                            tests_the_next: how & 2 != 0,
                        };
                        let module = turned.module();

                        tried += 1;

                        if !module.read().expect("code to take").is_counted {
                            left_alone += 1;

                            assert!(ran(&module, 0).steps < MOST_STEPS_OF_A_LOOP_THAT_ENDS);
                        }
                    }
                }
            }
        }
    }

    assert!(left_alone > tried / 10, "{left_alone} of {tried}");
}

#[test]
fn a_loop_that_says_when_it_ends_is_left_as_it_was_written() {
    let counts = |begins, by, limit, while_it_is| {
        Turned {
            begins,
            by,
            limit,
            while_it_is,
            ..Turned::EIGHT_TIMES
        }
        .module()
        .read()
        .expect("code to take")
        .is_counted
    };
    let minus = |number: u32| number.wrapping_neg();

    for (begins, by, limit, while_it_is) in [
        (0, 1, 64, op::UNSIGNED_LESS),
        (minus(1), 1, 1, op::SIGNED_AT_MOST),
        (10, minus(1), 0, op::UNSIGNED_MORE),
        (0, 2, 5000, op::UNSIGNED_LESS),
    ] {
        assert!(!counts(begins, by, limit, while_it_is));
    }

    for (begins, by, limit, while_it_is) in [
        (0, 1, 1_000_000_000, op::UNSIGNED_LESS),
        (0, 0, 64, op::UNSIGNED_LESS),
        (0, minus(1), 64, op::UNSIGNED_LESS),
        (0, 1, u32::MAX, op::UNSIGNED_AT_MOST),
    ] {
        assert!(counts(begins, by, limit, while_it_is));
    }
}

#[test]
fn a_loop_up_to_the_least_of_a_number_and_what_is_given_is_left_as_it_was_written() {
    let least = ELSEWHERE;
    let up_to = |number: u32| {
        let turned = Turned::EIGHT_TIMES;
        let found = (
            op::EXTENDED,
            vec![UNSIGNED, least, SET, LEAST_OF_TWO, GIVEN, number],
        );
        let turns = turned.around(OUTER, least, moves_on(OUTER), Vec::new());

        turned.holding([vec![found], turns].concat())
    };

    assert!(!up_to(LIMIT).read().expect("code to take").is_counted);
    assert!(up_to(GIVEN).read().expect("code to take").is_counted);
    assert!(ran(&up_to(LIMIT), 1_000_000).steps < 200);
}

#[test]
fn loops_that_end_and_come_to_too_much_together_are_counted() {
    let nested = |outer: u32| {
        let turned = Turned {
            limit: outer,
            ..Turned::EIGHT_TIMES
        };
        let inner = turned.around(INNER, LIMIT, moves_on(INNER), Vec::new());

        turned.holding(turned.around(OUTER, LIMIT, moves_on(OUTER), inner))
    };

    assert!(!nested(20).read().expect("code to take").is_counted);
    assert!(nested(4000).read().expect("code to take").is_counted);
    assert_eq!(ran(&nested(4000), 0).found, AS_IT_WAS);
}

#[test]
fn a_loop_whose_number_may_not_move_on_as_it_says_is_counted() {
    let within = |moves_on: Said| Turned::EIGHT_TIMES.around(OUTER, LIMIT, moves_on, Vec::new());
    let [then, join, holds] = [0, 1, 2].map(|one| ELSEWHERE + one);

    let begins_again = [
        moves_on(OUTER),
        vec![(op::STORE, vec![HELD_IN + OUTER, NONE])],
    ]
    .concat();
    let only_at_times = [
        vec![
            (op::INT_EQUAL, vec![FLAG, holds, GIVEN, NONE]),
            (op::SELECTION_MERGE, vec![join, 0]),
            (op::BRANCH_IF, vec![holds, then, join]),
            (op::LABEL, vec![then]),
        ],
        moves_on(OUTER),
        vec![(op::BRANCH, vec![join]), (op::LABEL, vec![join])],
    ]
    .concat();
    let many_times_a_turn = Turned::EIGHT_TIMES.around(INNER, GIVEN, moves_on(OUTER), Vec::new());
    let by_another = vec![(
        op::CALL,
        vec![UNSIGNED, ELSEWHERE, ELSEWHERE + 1, HELD_IN + OUTER],
    )];

    for moves_on in [begins_again, only_at_times, many_times_a_turn] {
        let module = Turned::EIGHT_TIMES.holding(within(moves_on));

        assert!(module.read().expect("code to take").counts_every_loop());
    }

    let handed_on = Turned::EIGHT_TIMES
        .holding(within([by_another, moves_on(OUTER)].concat()))
        .declaring((
            op::TYPE_FUNCTION,
            vec![ELSEWHERE + 2, UNSIGNED, INTO_A_NUMBER],
        ))
        .beside([
            (
                op::FUNCTION,
                vec![UNSIGNED, ELSEWHERE + 1, 0, ELSEWHERE + 2],
            ),
            (op::PARAMETER, vec![INTO_A_NUMBER, ELSEWHERE + 3]),
            (op::LABEL, vec![ELSEWHERE + 4]),
            (op::STORE, vec![ELSEWHERE + 3, NONE]),
            (op::RETURN_VALUE, vec![NONE]),
            (op::FUNCTION_END, vec![]),
        ]);

    assert!(handed_on.read().expect("code to take").counts_every_loop());
}

#[test]
fn code_without_a_loop_is_joined_as_it_was_written() {
    let code = Module::of_a_material().read().expect("code to take");

    assert!(!code.is_counted);
    assert_eq!(
        code.functions[0].steps.len(),
        Module::of_a_material().works.len() + 5
    );
}

#[test]
fn every_loop_is_counted_as_it_is_taken_again() {
    for module in [going_round(), without_an_end(), calling_from_a_loop(3)] {
        let code = module.read().expect("code to take");

        assert!(code.is_counted);
        assert!(code.counts_every_loop());
    }
}

#[test]
fn a_function_that_gives_a_pointer_and_a_branch_that_merges_nothing_are_refused() {
    let pointer = Module::of_a_material()
        .declaring((op::TYPE_FUNCTION, vec![FREE, INTO_FLOATS]))
        .beside(vec![
            (op::FUNCTION, vec![INTO_FLOATS, FREE + 1, 0, FREE]),
            (op::LABEL, vec![FREE + 2]),
            (op::UNREACHABLE, vec![]),
            (op::FUNCTION_END, vec![]),
        ])
        .doing([(op::CALL, vec![INTO_FLOATS, FREE + 3, FREE + 1])]);
    let merging_nothing = Module::of_a_material().doing_only([
        (op::SELECTION_MERGE, vec![FREE + 1, 0]),
        (op::BRANCH, vec![FREE + 1]),
        (op::LABEL, vec![FREE + 1]),
        (op::RETURN, vec![]),
    ]);

    assert_eq!(
        pointer.read(),
        Err(Refused::NotAllowed {
            op: op::TYPE_FUNCTION
        })
    );
    assert_eq!(merging_nothing.read(), Err(Refused::BranchesAstray));
}
