use std::collections::{BTreeMap, BTreeSet};

use super::{
    Code, EXTENDED_SET, Refused, Result, Seam, Step,
    bounded::MOST_A_CALL_GOES_THROUGH,
    grammar::{Is, op, operand, result_of},
    words::{Instruction, all_of, bound_of, header_with, put, text_in},
};

const NOTHING_SAID_OF_INLINING: u32 = 0;
const FUNCTION_CONTROL_AT: usize = 2;
const IN_A_FUNCTION: u32 = 7;
const WORD_BITS: u32 = 32;
const UNSIGNED: u32 = 0;

struct Engine<'a> {
    all: Vec<Instruction<'a>>,
    named: BTreeMap<String, u32>,
    known: BTreeMap<(u32, Vec<u32>), u32>,
    extended: Option<u32>,
    first_function: usize,
    next: u32,
}

struct Hook {
    begins: usize,
    ends: usize,
    parameters: Vec<Parameter>,
    gives: u32,
}

#[derive(Clone, Copy)]
struct Parameter {
    id: u32,
    kind: u32,
}

const fn may_be_said_once_only(op: u32) -> bool {
    !matches!(
        op,
        op::TYPE_ARRAY | op::TYPE_STRUCT | op::COMPOSITE | op::UNDEFINED
    )
}

fn key_of(step: &Step) -> (u32, Vec<u32>) {
    let said = step
        .operands
        .iter()
        .enumerate()
        .filter(|(at, _)| operand(step.op, *at) != Is::Result)
        .map(|(_, word)| *word)
        .collect();

    (step.op, said)
}

impl<'a> Engine<'a> {
    fn read(words: &'a [u32]) -> Result<Self> {
        let next = bound_of(words).ok_or(Refused::NotSpirv)?;
        let all = all_of(words).ok_or(Refused::NotSpirv)?;
        let first_function = all
            .iter()
            .position(|one| one.op == op::FUNCTION)
            .ok_or(Refused::NotSpirv)?;

        let mut engine = Self {
            all,
            named: BTreeMap::new(),
            known: BTreeMap::new(),
            extended: None,
            first_function,
            next,
        };

        for at in 0..first_function {
            let one = engine.all[at];

            match (one.op, one.operands) {
                (op::NAME, [id, name @ ..]) => {
                    if let Some((name, _)) = text_in(name) {
                        engine.named.insert(name, *id);
                    }
                }

                (op::EXTENDED_SET, [id, name @ ..]) => {
                    if text_in(name).is_some_and(|(name, _)| name == EXTENDED_SET) {
                        engine.extended = Some(*id);
                    }
                }

                (op::TYPE_VOID..=op::LAST_OF_THE_TYPES | op::TRUE..=op::NULL, _) => {
                    let step = Step {
                        op: one.op,
                        operands: one.operands.to_vec(),
                    };

                    if may_be_said_once_only(one.op)
                        && let Some(id) = step.result()
                    {
                        engine.known.entry(key_of(&step)).or_insert(id);
                    }
                }

                _ => {}
            }
        }

        Ok(engine)
    }

    fn fresh(&mut self) -> u32 {
        self.next += 1;

        self.next - 1
    }

    fn declared(&mut self, op: u32, said: impl Fn(u32) -> Vec<u32>, into: &mut Vec<u32>) -> u32 {
        let id = self.fresh();
        let step = Step {
            op,
            operands: said(id),
        };
        let key = key_of(&step);

        if let Some(had) = self.known.get(&key) {
            return *had;
        }

        step.words(into);
        self.known.insert(key, id);

        id
    }

    fn pointed_at(&self, kind: u32) -> Option<u32> {
        self.all[..self.first_function]
            .iter()
            .find_map(|one| match (one.op, one.operands) {
                (op::TYPE_POINTER, [id, _, to]) if *id == kind => Some(*to),
                _ => None,
            })
    }

    fn called(&self, name: &'static str) -> Result<u32> {
        self.named
            .get(name)
            .copied()
            .ok_or(Refused::NoSuchFunction { name })
    }

    fn hook(&self, name: &'static str) -> Result<Hook> {
        let id = self.called(name)?;
        let gone = Refused::NoSuchFunction { name };

        let begins = self
            .all
            .iter()
            .position(|one| one.op == op::FUNCTION && one.operands.get(1) == Some(&id))
            .ok_or_else(|| gone.clone())?;
        let ends = self.all[begins..]
            .iter()
            .position(|one| one.op == op::FUNCTION_END)
            .ok_or(gone)?
            + begins;

        let parameters = self.all[begins..ends]
            .iter()
            .filter(|one| one.op == op::PARAMETER)
            .map(|one| Parameter {
                id: one.operands[1],
                kind: one.operands[0],
            })
            .collect();

        Ok(Hook {
            begins,
            ends,
            parameters,
            gives: self.all[begins].operands[0],
        })
    }
}

fn taken_in(
    engine: &mut Engine<'_>,
    seam: &Seam,
    code: &Code,
    extended: u32,
    declared: &mut Vec<u32>,
    functions: &mut Vec<u32>,
) -> Result<u32> {
    let mut to: BTreeMap<u32, u32> = BTreeMap::new();

    if let Some(own) = code.extended {
        to.insert(own, extended);
    }

    for (own, at) in &code.asks {
        to.insert(*own, engine.called(seam.asks[*at].name)?);
    }

    for step in &code.declared {
        let Some(own) = step.result() else {
            continue;
        };
        let fresh = engine.fresh();

        let renumbered = step.renumbered(|id| {
            if id == own {
                fresh
            } else {
                to.get(&id).copied().unwrap_or(id)
            }
        });
        let known = may_be_said_once_only(step.op).then(|| key_of(&renumbered));

        match known.as_ref().and_then(|key| engine.known.get(key)) {
            Some(had) => {
                to.insert(own, *had);
            }

            None => {
                renumbered.words(declared);
                to.insert(own, fresh);

                if let Some(key) = known {
                    engine.known.insert(key, fresh);
                }
            }
        }
    }

    for function in &code.functions {
        to.insert(function.id, engine.fresh());
    }

    for function in &code.functions {
        for own in function.steps[1..].iter().filter_map(Step::result) {
            to.insert(own, engine.fresh());
        }
    }

    for step in code.functions.iter().flat_map(|function| &function.steps) {
        let mut renumbered = step.renumbered(|id| to.get(&id).copied().unwrap_or(id));

        if step.op == op::FUNCTION {
            renumbered.operands[FUNCTION_CONTROL_AT] = NOTHING_SAID_OF_INLINING;
        }

        renumbered.words(functions);
    }

    Ok(to[&code.works])
}

struct Works {
    id: u32,
    is_counted: bool,
}

fn works_by(
    engine: &mut Engine<'_>,
    hook: &Hook,
    works: &Works,
    declared: &mut Vec<u32>,
    into: &mut Vec<u32>,
) {
    let mut head = engine.all[hook.begins].operands.to_vec();

    head[FUNCTION_CONTROL_AT] = NOTHING_SAID_OF_INLINING;
    put(into, op::FUNCTION, &head);

    for parameter in &hook.parameters {
        put(into, op::PARAMETER, &[parameter.kind, parameter.id]);
    }

    let [begun, called] = [engine.fresh(), engine.fresh()];
    let mut handed = vec![hook.gives, called, works.id];

    handed.extend(hook.parameters.iter().map(|parameter| parameter.id));
    put(into, op::LABEL, &[begun]);

    if works.is_counted {
        works_while_it_may(engine, hook, handed, declared, into);
    } else {
        put(into, op::CALL, &handed);
    }

    put(into, op::RETURN, &[]);
    put(into, op::FUNCTION_END, &[]);
}

fn works_while_it_may(
    engine: &mut Engine<'_>,
    hook: &Hook,
    mut handed: Vec<u32>,
    declared: &mut Vec<u32>,
    into: &mut Vec<u32>,
) {
    let flag = engine.declared(op::TYPE_BOOL, |id| vec![id], declared);
    let word = engine.declared(op::TYPE_INT, |id| vec![id, WORD_BITS, UNSIGNED], declared);
    let points = engine.declared(
        op::TYPE_POINTER,
        |id| vec![id, IN_A_FUNCTION, word],
        declared,
    );
    let most = engine.declared(
        op::CONSTANT,
        |id| vec![word, id, MOST_A_CALL_GOES_THROUGH],
        declared,
    );
    let none = engine.declared(op::CONSTANT, |id| vec![word, id, 0], declared);
    let [left, had, is_spent, spent, done] = [
        engine.fresh(),
        engine.fresh(),
        engine.fresh(),
        engine.fresh(),
        engine.fresh(),
    ];

    put(into, op::VARIABLE, &[points, left, IN_A_FUNCTION, most]);

    let given: Vec<(Parameter, u32)> = hook
        .parameters
        .iter()
        .filter_map(|parameter| {
            let held = engine.pointed_at(parameter.kind)?;
            let id = engine.fresh();

            put(into, op::LOAD, &[held, id, parameter.id]);

            Some((*parameter, id))
        })
        .collect();

    handed.push(left);
    put(into, op::CALL, &handed);
    put(into, op::LOAD, &[word, had, left]);
    put(into, op::INT_EQUAL, &[flag, is_spent, had, none]);
    put(into, op::SELECTION_MERGE, &[done, 0]);
    put(into, op::BRANCH_IF, &[is_spent, spent, done]);
    put(into, op::LABEL, &[spent]);

    for (parameter, id) in given {
        put(into, op::STORE, &[parameter.id, id]);
    }

    put(into, op::BRANCH, &[done]);
    put(into, op::LABEL, &[done]);
}

pub fn joined(words: &[u32], hook: &'static str, seam: &Seam, code: &Code) -> Result<Vec<u32>> {
    let mut engine = Engine::read(words)?;

    let hook = engine.hook(hook)?;

    if hook.parameters.len() != seam.works.takes.len() {
        return Err(Refused::TakesSomethingElse {
            name: seam.works.name,
        });
    }

    let extended = engine.extended.ok_or(Refused::NotSpirv)?;
    let mut declared = Vec::new();
    let mut functions = Vec::new();
    let mut called = Vec::new();

    let works = taken_in(
        &mut engine,
        seam,
        code,
        extended,
        &mut declared,
        &mut functions,
    )?;

    works_by(
        &mut engine,
        &hook,
        &Works {
            id: works,
            is_counted: code.is_counted,
        },
        &mut declared,
        &mut called,
    );

    let gone: BTreeSet<u32> = engine.all[hook.begins..hook.ends]
        .iter()
        .filter(|one| !matches!(one.op, op::FUNCTION | op::PARAMETER))
        .filter_map(|one| result_of(one.op, one.operands))
        .collect();
    let inlined_as_it_likes: BTreeSet<u32> = seam
        .asks
        .iter()
        .map(|asked| engine.called(asked.name))
        .collect::<Result<_>>()?;
    let mut written = header_with(words, engine.next);

    for (at, one) in engine.all.iter().enumerate() {
        if at == engine.first_function {
            written.extend_from_slice(&declared);
        }

        if at == hook.begins {
            written.extend_from_slice(&called);
        }

        let is_told_of_what_is_gone = op::TELLS_OF_AN_ID.contains(&one.op)
            && one.operands.first().is_some_and(|id| gone.contains(id));

        if (hook.begins..=hook.ends).contains(&at) || is_told_of_what_is_gone {
            continue;
        }

        if one.op == op::FUNCTION && inlined_as_it_likes.contains(&one.operands[1]) {
            let mut head = one.operands.to_vec();

            head[FUNCTION_CONTROL_AT] = NOTHING_SAID_OF_INLINING;
            put(&mut written, one.op, &head);
        } else {
            put(&mut written, one.op, one.operands);
        }
    }

    written.extend_from_slice(&functions);

    Ok(written)
}
