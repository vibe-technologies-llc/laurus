mod bounded;
mod flow;
#[cfg(test)]
mod fuzzed;
mod grammar;
mod joined;
mod kinds;
#[cfg(test)]
mod tests;
mod words;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

pub use self::joined::{joined, joined_among};
use self::{
    bounded::{Weighed, bounded},
    flow::holds_together,
    grammar::{Is, named_by, op, operand, result_of},
    kinds::{Given, Kinds, Said},
    words::{all_of, bound_of, put, text_in},
};

const MOST_WORDS: usize = 1 << 18;
const MOST_WORDS_ONCE_WRITTEN_OUT: usize = 1 << 19;
const MOST_WORDS_HELD_AT_ONCE: usize = 1 << 16;
const DEEPEST_CALLS: usize = 64;
const DEEPEST_DECLARATIONS: usize = 32;
const EXTENDED_SET: &str = "GLSL.std.450";

pub type Result<T> = std::result::Result<T, Refused>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passed {
    Nothing,
    Unsigned(u32),
    Float(u32),
    ChangedFloat(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Signature {
    pub name: &'static str,
    pub gives: Passed,
    pub takes: &'static [Passed],
}

#[derive(Clone, Copy, Debug)]
pub struct Seam {
    pub works: Signature,
    pub asks: &'static [Signature],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaches {
    Resource,
    Kept,
    Screen,
}

impl fmt::Display for Reaches {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Resource => {
                "a buffer, a texture or a sampler of its own, and all a material is given is what its place, its \
                 properties and its pictures say"
            }

            Self::Kept => "a static variable that is changed, and nothing is kept from one place to the next",

            Self::Screen => {
                "how a value changes over the screen, which a ray knows nothing of: how wide a place is seen is in its Spot"
            }
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("it is not SPIR-V, or was cut short")]
    NotSpirv,
    #[error("it is {words} words long, and at most {most} are taken")]
    TooLong { words: usize, most: usize },
    #[error("it has no function called {name}")]
    NoSuchFunction { name: &'static str },
    #[error("the function {name} takes or gives something else than it is asked for")]
    TakesSomethingElse { name: &'static str },
    #[error("it reaches for {what}")]
    ReachesFor { what: Reaches },
    #[error("it reckons with numbers of {bits} bits, and only those of 32 are taken")]
    NumbersOf { bits: u32 },
    #[error("it does what no material may, instruction {op}")]
    NotAllowed { op: u32 },
    #[error("instruction {op} is given what it does not take")]
    MakesNoSense { op: u32 },
    #[error("a function of it calls itself, or they call one another too deep")]
    CallsItself,
    #[error("written out with every function where it is called it is longer than {most} words")]
    TooMuchWrittenOut { most: usize },
    #[error("one call of it goes through more than {most} even with no loop taken twice")]
    WeighsTooMuch { most: u32 },
    #[error("its variables hold more than {most} words at once")]
    HoldsTooMuch { most: usize },
    #[error("its branches do not hold together")]
    BranchesAstray,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    op: u32,
    operands: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Function {
    id: u32,
    steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    declared: Vec<Step>,
    functions: Vec<Function>,
    works: u32,
    asks: BTreeMap<u32, usize>,
    extended: Option<u32>,
    is_counted: bool,
}

struct Module {
    names: BTreeMap<u32, String>,
    declared: Vec<Step>,
    declared_at: BTreeMap<u32, usize>,
    functions: BTreeMap<u32, Function>,
    extended: Option<u32>,
}

impl Step {
    fn words(&self, into: &mut Vec<u32>) {
        put(into, self.op, &self.operands);
    }

    fn result(&self) -> Option<u32> {
        result_of(self.op, &self.operands)
    }

    fn renumbered(&self, to: impl Fn(u32) -> u32) -> Self {
        Self {
            op: self.op,
            operands: self
                .operands
                .iter()
                .enumerate()
                .map(|(at, word)| match operand(self.op, at) {
                    Is::Literal => *word,
                    Is::Type | Is::Result | Is::Id => to(*word),
                })
                .collect(),
        }
    }
}

impl Function {
    fn calls(&self) -> impl Iterator<Item = u32> {
        self.steps
            .iter()
            .filter(|step| step.op == op::CALL)
            .filter_map(|step| step.operands.get(2).copied())
    }

    fn words(&self) -> usize {
        self.steps.iter().map(|step| step.operands.len() + 1).sum()
    }
}

impl Module {
    fn read(words: &[u32]) -> Result<Self> {
        if words.len() > MOST_WORDS {
            return Err(Refused::TooLong {
                words: words.len(),
                most: MOST_WORDS,
            });
        }

        bound_of(words).ok_or(Refused::NotSpirv)?;

        let all = all_of(words).ok_or(Refused::NotSpirv)?;
        let mut module = Self {
            names: BTreeMap::new(),
            declared: Vec::new(),
            declared_at: BTreeMap::new(),
            functions: BTreeMap::new(),
            extended: None,
        };
        let mut open: Option<Function> = None;

        for one in all {
            let step = Step {
                op: one.op,
                operands: one.operands.to_vec(),
            };

            match (&mut open, one.op) {
                (_, op::LINE | op::NO_LINE) => {}

                (None, op::NAME) => {
                    let named = one.operands.split_first();

                    if let Some((id, name)) = named
                        && let Some((name, _)) = text_in(name)
                    {
                        module.names.insert(*id, name);
                    }
                }

                (None, op::EXTENDED_SET) => {
                    let named = one.operands.split_first();

                    if let Some((id, name)) = named
                        && text_in(name).is_some_and(|(name, _)| name == EXTENDED_SET)
                    {
                        module.extended = Some(*id);
                    }
                }

                (None, op::FUNCTION) => {
                    let id = step.result().ok_or(Refused::NotSpirv)?;

                    open = Some(Function {
                        id,
                        steps: vec![step],
                    });
                }

                (Some(function), op::FUNCTION_END) => {
                    function.steps.push(step);

                    if let Some(function) = open.take() {
                        module.functions.insert(function.id, function);
                    }
                }

                (Some(function), _) => function.steps.push(step),

                (None, _) => module.declares(step),
            }
        }

        if open.is_some() {
            return Err(Refused::NotSpirv);
        }

        Ok(module)
    }

    fn declares(&mut self, step: Step) {
        let is_one = (op::TYPE_VOID..=op::LAST_OF_THE_TYPES).contains(&step.op)
            || (op::TRUE..op::FUNCTION).contains(&step.op)
            || matches!(step.op, op::UNDEFINED | op::VARIABLE);

        if let Some(id) = step.result().filter(|_| is_one) {
            self.declared_at.insert(id, self.declared.len());
            self.declared.push(step);
        }
    }

    fn called(&self, signature: &Signature) -> Result<&Function> {
        let gone = Refused::NoSuchFunction {
            name: signature.name,
        };

        self.names
            .iter()
            .filter(|(_, name)| *name == signature.name)
            .find_map(|(id, _)| self.functions.get(id))
            .ok_or(gone)
    }

    fn maybe_called(&self, signature: &Signature) -> Option<&Function> {
        self.called(signature).ok()
    }

    fn takes_in(&self, id: u32, deep: usize, reached: &mut BTreeSet<usize>) -> Result<()> {
        let Some(at) = self.declared_at.get(&id) else {
            return Ok(());
        };

        if deep == DEEPEST_DECLARATIONS {
            return Err(Refused::NotSpirv);
        }

        if !reached.insert(*at) {
            return Ok(());
        }

        let step = &self.declared[*at];

        for other in named_by(step.op, &step.operands) {
            self.takes_in(other, deep + 1, reached)?;
        }

        Ok(())
    }

    fn written_out(
        &self,
        id: u32,
        asks: &BTreeMap<u32, usize>,
        weighed: &impl Fn(&Function) -> usize,
        deep: usize,
        known: &mut BTreeMap<u32, usize>,
    ) -> Result<usize> {
        if asks.contains_key(&id) {
            return Ok(0);
        }

        if let Some(words) = known.get(&id) {
            return Ok(*words);
        }

        let function = self
            .functions
            .get(&id)
            .ok_or(Refused::MakesNoSense { op: op::CALL })?;

        if deep == DEEPEST_CALLS {
            return Err(Refused::CallsItself);
        }

        let mut words = weighed(function);

        for other in function.calls() {
            words =
                words.saturating_add(self.written_out(other, asks, weighed, deep + 1, known)?);
        }

        known.insert(id, words);

        Ok(words)
    }
}

impl Code {
    pub fn read(words: &[u32], seam: &Seam) -> Result<Self> {
        let module = Module::read(words)?;
        let works = module.called(&seam.works)?.id;
        let asks: BTreeMap<u32, usize> = seam
            .asks
            .iter()
            .enumerate()
            .filter_map(|(at, asked)| Some((module.maybe_called(asked)?.id, at)))
            .collect();

        let mut written = BTreeMap::new();

        if module.written_out(works, &asks, &Function::words, 0, &mut written)?
            > MOST_WORDS_ONCE_WRITTEN_OUT
        {
            return Err(Refused::TooMuchWrittenOut {
                most: MOST_WORDS_ONCE_WRITTEN_OUT,
            });
        }

        let functions: Vec<&Function> = written.keys().map(|id| &module.functions[id]).collect();
        let asked = asks.keys().map(|id| &module.functions[id].steps[0]);

        let mut reached = BTreeSet::new();

        for step in functions
            .iter()
            .flat_map(|function| &function.steps)
            .chain(asked)
        {
            for id in named_by(step.op, &step.operands) {
                module.takes_in(id, 0, &mut reached)?;
            }
        }

        let declared: Vec<Step> = reached
            .into_iter()
            .map(|at| module.declared[at].clone())
            .collect();
        let kinds = Kinds::of(&declared)?;

        let says = |id: u32| -> Result<Said> {
            let function = module
                .functions
                .get(&id)
                .ok_or(Refused::MakesNoSense { op: op::CALL })?;

            kinds.said_by(&function.steps[0])
        };

        if !kinds.fits(&says(works)?, &seam.works) {
            return Err(Refused::TakesSomethingElse {
                name: seam.works.name,
            });
        }

        for (id, at) in &asks {
            if !kinds.fits(&says(*id)?, &seam.asks[*at]) {
                return Err(Refused::TakesSomethingElse {
                    name: seam.asks[*at].name,
                });
            }
        }

        let held = |function: &Function| kinds.held_by(&function.steps);

        if module.written_out(works, &asks, &held, 0, &mut BTreeMap::new())?
            > MOST_WORDS_HELD_AT_ONCE
        {
            return Err(Refused::HoldsTooMuch {
                most: MOST_WORDS_HELD_AT_ONCE,
            });
        }

        let mut met = BTreeSet::new();
        let steps = functions.iter().flat_map(|function| &function.steps);
        let given = declared.iter().chain(steps).filter_map(Step::result);

        for id in module.extended.into_iter().chain(given) {
            if !met.insert(id) || asks.contains_key(&id) {
                return Err(Refused::NotSpirv);
            }
        }

        let mut given_anywhere = Given::new();

        for function in &functions {
            let given = kinds.given_in(&function.steps, module.extended, &says)?;

            holds_together(&function.steps, &given)?;
            given_anywhere.extend(given);
        }

        let functions: Vec<Function> = functions.into_iter().cloned().collect();
        let first_free = met
            .last()
            .into_iter()
            .chain(asks.keys())
            .max()
            .and_then(|last| last.checked_add(1))
            .ok_or(Refused::NotSpirv)?;
        let weighed = Weighed {
            kinds: &kinds,
            given: &given_anywhere,
            asks: &asks,
        };

        let bounded = bounded(&functions, works, first_free, &weighed)?;
        let is_counted = !bounded.declared.is_empty();

        Ok(Self {
            functions: bounded.functions,
            declared: [declared, bounded.declared].concat(),
            works,
            asks,
            extended: module.extended,
            is_counted,
        })
    }

    pub fn words(&self) -> usize {
        self.functions.iter().map(Function::words).sum()
    }

    pub fn asks_for(&self, seam: &Seam, name: &str) -> bool {
        self.functions.iter().any(|function| {
            function.calls().any(|called| {
                self.asks
                    .get(&called)
                    .is_some_and(|at| seam.asks[*at].name == name)
            })
        })
    }
}
