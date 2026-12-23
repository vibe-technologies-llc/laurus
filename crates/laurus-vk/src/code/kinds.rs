use std::collections::{BTreeMap, BTreeSet};

use super::{
    Passed, Reaches, Refused, Result, Signature, Step,
    grammar::{op, result_of},
};

const IN_A_FUNCTION: u32 = 7;
const PRIVATE: u32 = 6;
const BITS_TAKEN: u32 = 32;
const MOST_OF_AN_ARRAY: u32 = 1 << 12;
const MOST_FIELDS: usize = 256;
const LARGEST_KIND_HELD: usize = 1 << 14;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Nothing,
    Flag,
    Int { is_signed: bool },
    Float,
    Vector { of: u32, count: u32 },
    Matrix { column: u32, count: u32 },
    Array { of: u32, length: u32 },
    Struct(Vec<u32>),
    Pointer { to: u32 },
    Function(Said),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub gives: u32,
    pub takes: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Flag,
    Int,
    Float,
}

#[derive(Default)]
pub struct Kinds {
    kinds: BTreeMap<u32, Kind>,
    values: BTreeMap<u32, u32>,
    numbers: BTreeMap<u32, u32>,
    weights: BTreeMap<u32, usize>,
    of_arrays: BTreeSet<u32>,
}

pub type Given = BTreeMap<u32, u32>;

const fn wrong(op: u32) -> Refused {
    Refused::MakesNoSense { op }
}

const fn is_a_constant(op: u32) -> bool {
    matches!(
        op,
        op::TRUE | op::FALSE | op::CONSTANT | op::COMPOSITE | op::NULL | op::UNDEFINED
    )
}

impl Kinds {
    pub fn of(declared: &[Step]) -> Result<Self> {
        let mut kinds = Self::default();

        for step in declared {
            if is_a_constant(step.op) {
                kinds.holds_a_constant(step)?;
            } else {
                kinds.holds_a_kind(step)?;
            }
        }

        Ok(kinds)
    }

    fn holds_a_kind(&mut self, step: &Step) -> Result<()> {
        let odd = || wrong(step.op);

        let (id, said) = step.operands.split_first().ok_or_else(odd)?;
        let known = |id: &u32| self.weights.get(id).copied().ok_or_else(odd);

        let (kind, weight) = match (step.op, said) {
            (op::TYPE_VOID, []) => (Kind::Nothing, 0),
            (op::TYPE_BOOL, []) => (Kind::Flag, 1),
            (op::TYPE_INT, [BITS_TAKEN, signed]) => (
                Kind::Int {
                    is_signed: *signed != 0,
                },
                1,
            ),
            (op::TYPE_FLOAT, [BITS_TAKEN]) => (Kind::Float, 1),

            (op::TYPE_INT | op::TYPE_FLOAT, [bits, ..]) => {
                return Err(Refused::NumbersOf { bits: *bits });
            }

            (op::TYPE_VECTOR, [of, count @ 2..=4]) if self.scalar(*of).is_some() => (
                Kind::Vector {
                    of: *of,
                    count: *count,
                },
                *count as usize,
            ),

            (op::TYPE_MATRIX, [column, count @ 2..=4])
                if matches!(self.across(*column), Some((Of::Float, 2..=4))) =>
            {
                (
                    Kind::Matrix {
                        column: *column,
                        count: *count,
                    },
                    known(column)? * *count as usize,
                )
            }

            (op::TYPE_ARRAY, [of, length]) => {
                let length = *self
                    .numbers
                    .get(length)
                    .filter(|length| (1..=MOST_OF_AN_ARRAY).contains(*length))
                    .ok_or_else(odd)?;

                (
                    Kind::Array { of: *of, length },
                    known(of)?.saturating_mul(length as usize),
                )
            }

            (op::TYPE_STRUCT, fields) if fields.len() <= MOST_FIELDS => {
                let mut weight = 0_usize;

                for field in fields {
                    weight = weight.saturating_add(known(field)?);
                }

                (Kind::Struct(fields.to_vec()), weight)
            }

            (op::TYPE_POINTER, [IN_A_FUNCTION, to]) if known(to)? > 0 => {
                (Kind::Pointer { to: *to }, 0)
            }

            (op::TYPE_POINTER | op::VARIABLE, [_, PRIVATE, ..] | [PRIVATE, ..]) => {
                return Err(Refused::ReachesFor {
                    what: Reaches::Kept,
                });
            }

            (op::TYPE_FUNCTION, [gives, takes @ ..])
                if known(gives)? > 0 || self.is_nothing(*gives) =>
            {
                for taken in takes {
                    known(taken)?;
                }

                (
                    Kind::Function(Said {
                        gives: *gives,
                        takes: takes.to_vec(),
                    }),
                    0,
                )
            }

            (op::TYPE_POINTER | op::VARIABLE | 25..=31, _) => {
                return Err(Refused::ReachesFor {
                    what: Reaches::Resource,
                });
            }

            (op, _) => return Err(Refused::NotAllowed { op }),
        };

        if weight > LARGEST_KIND_HELD || self.kinds.contains_key(id) {
            return Err(odd());
        }

        let is_of_an_array = match &kind {
            Kind::Array { .. } => true,
            Kind::Struct(fields) => fields.iter().any(|field| self.holds_an_array(*field)),
            _ => false,
        };

        if is_of_an_array {
            self.of_arrays.insert(*id);
        }

        self.kinds.insert(*id, kind);
        self.weights.insert(*id, weight);

        Ok(())
    }

    fn holds_a_constant(&mut self, step: &Step) -> Result<()> {
        let odd = || wrong(step.op);

        let [kind, id, said @ ..] = step.operands.as_slice() else {
            return Err(odd());
        };

        let fits = match step.op {
            op::TRUE | op::FALSE => self.scalar(*kind) == Some(Of::Flag) && said.is_empty(),

            op::CONSTANT => {
                matches!(self.scalar(*kind), Some(Of::Int | Of::Float)) && said.len() == 1
            }

            op::NULL | op::UNDEFINED => {
                said.is_empty() && self.weights.get(kind).is_some_and(|weight| *weight > 0)
            }

            _ => {
                let parts = self.parts_of(*kind).ok_or_else(odd)?;

                parts.len() == said.len()
                    && parts
                        .iter()
                        .zip(said)
                        .all(|(part, id)| self.values.get(id) == Some(part))
            }
        };

        if !fits || self.values.contains_key(id) {
            return Err(odd());
        }

        if step.op == op::CONSTANT && self.scalar(*kind) == Some(Of::Int) {
            self.numbers.insert(*id, said[0]);
        }

        self.values.insert(*id, *kind);

        Ok(())
    }

    pub fn kind_of(&self, id: u32) -> Option<u32> {
        self.values.get(&id).copied()
    }

    pub fn weight_of(&self, kind: u32) -> usize {
        self.weights.get(&kind).copied().unwrap_or(0)
    }

    pub fn number(&self, id: u32) -> Option<u32> {
        self.numbers.get(&id).copied()
    }

    pub fn holds_an_array(&self, kind: u32) -> bool {
        self.of_arrays.contains(&kind)
    }

    pub fn is_nothing(&self, kind: u32) -> bool {
        self.kinds.get(&kind) == Some(&Kind::Nothing)
    }

    fn scalar(&self, kind: u32) -> Option<Of> {
        match self.kinds.get(&kind)? {
            Kind::Flag => Some(Of::Flag),
            Kind::Int { .. } => Some(Of::Int),
            Kind::Float => Some(Of::Float),
            _ => None,
        }
    }

    fn across(&self, kind: u32) -> Option<(Of, u32)> {
        match self.kinds.get(&kind)? {
            Kind::Vector { of, count } => Some((self.scalar(*of)?, *count)),
            _ => Some((self.scalar(kind)?, 1)),
        }
    }

    fn matrix(&self, kind: u32) -> Option<(u32, u32)> {
        match self.kinds.get(&kind)? {
            Kind::Matrix { column, count } => Some((self.across(*column)?.1, *count)),
            _ => None,
        }
    }

    fn pointed_at(&self, kind: u32) -> Option<u32> {
        match self.kinds.get(&kind)? {
            Kind::Pointer { to } => Some(*to),
            _ => None,
        }
    }

    fn parts_of(&self, kind: u32) -> Option<Vec<u32>> {
        match self.kinds.get(&kind)? {
            Kind::Vector { of, count } => Some(vec![*of; *count as usize]),
            Kind::Matrix { column, count } => Some(vec![*column; *count as usize]),
            Kind::Array { of, length } => Some(vec![*of; *length as usize]),
            Kind::Struct(fields) => Some(fields.clone()),
            _ => None,
        }
    }

    fn part_of(&self, kind: u32, at: u32) -> Option<u32> {
        match self.kinds.get(&kind)? {
            Kind::Vector { of, count } => (at < *count).then_some(*of),
            Kind::Matrix { column, count } => (at < *count).then_some(*column),
            Kind::Array { of, length } => (at < *length).then_some(*of),
            Kind::Struct(fields) => fields.get(at as usize).copied(),
            _ => None,
        }
    }

    fn part_by_a_value(&self, kind: u32, id: u32) -> Option<u32> {
        match self.kinds.get(&kind)? {
            Kind::Struct(_) => self.part_of(kind, *self.numbers.get(&id)?),
            Kind::Vector { of, .. } | Kind::Array { of, .. } => Some(*of),
            Kind::Matrix { column, .. } => Some(*column),
            _ => None,
        }
        .filter(|_| {
            self.numbers
                .get(&id)
                .is_none_or(|at| self.part_of(kind, *at).is_some())
        })
    }

    pub fn held_by(&self, steps: &[Step]) -> usize {
        steps
            .iter()
            .filter(|step| step.op == op::VARIABLE)
            .filter_map(|step| self.pointed_at(*step.operands.first()?))
            .filter_map(|kind| self.weights.get(&kind))
            .sum()
    }

    pub fn said_by(&self, opened: &Step) -> Result<Said> {
        let [gives, _, _, function] = opened.operands.as_slice() else {
            return Err(wrong(op::FUNCTION));
        };

        match self.kinds.get(function) {
            Some(Kind::Function(said)) if said.gives == *gives => Ok(said.clone()),
            _ => Err(wrong(op::FUNCTION)),
        }
    }

    pub fn fits(&self, said: &Said, signature: &Signature) -> bool {
        self.is_passed(said.gives, signature.gives)
            && said.takes.len() == signature.takes.len()
            && said
                .takes
                .iter()
                .zip(signature.takes)
                .all(|(kind, passed)| self.is_passed(*kind, *passed))
    }

    fn is_passed(&self, kind: u32, passed: Passed) -> bool {
        match passed {
            Passed::Nothing => self.is_nothing(kind),

            Passed::Unsigned(count) => {
                self.across(kind) == Some((Of::Int, count)) && !self.is_signed(kind)
            }

            Passed::Float(count) => self.across(kind) == Some((Of::Float, count)),

            Passed::ChangedFloat(count) => {
                self.pointed_at(kind).and_then(|to| self.across(to)) == Some((Of::Float, count))
            }
        }
    }

    fn is_signed(&self, kind: u32) -> bool {
        match self.kinds.get(&kind) {
            Some(Kind::Vector { of, .. }) => self.is_signed(*of),
            Some(Kind::Int { is_signed }) => *is_signed,
            _ => false,
        }
    }

    pub fn given_in(
        &self,
        steps: &[Step],
        extended: Option<u32>,
        says: &impl Fn(u32) -> Result<Said>,
    ) -> Result<Given> {
        let said = self.said_by(&steps[0])?;
        let mut given = Given::new();

        for step in &steps[1..] {
            let kind = match step.op {
                op::PARAMETER | op::VARIABLE | op::PHI | op::CALL => step.operands.first().copied(),
                op => result_of(op, &step.operands).and_then(|_| step.operands.first().copied()),
            };

            if let Some(kind) = kind.filter(|_| step.op != op::LABEL)
                && let Some(id) = step.result()
                && (given.insert(id, kind).is_some() || self.values.contains_key(&id))
            {
                return Err(wrong(step.op));
            }
        }

        let parameters: Vec<u32> = steps
            .iter()
            .filter(|step| step.op == op::PARAMETER)
            .filter_map(|step| step.operands.first().copied())
            .collect();

        if parameters != said.takes {
            return Err(wrong(op::PARAMETER));
        }

        let reckoning = Reckoning {
            kinds: self,
            given: &given,
            gives: said.gives,
            extended,
        };

        for step in &steps[1..] {
            if !reckoning.fits(step, says)? {
                return Err(wrong(step.op));
            }
        }

        Ok(given)
    }
}

struct Reckoning<'a> {
    kinds: &'a Kinds,
    given: &'a Given,
    gives: u32,
    extended: Option<u32>,
}

impl Reckoning<'_> {
    fn kind(&self, id: u32) -> Option<u32> {
        self.given
            .get(&id)
            .or_else(|| self.kinds.values.get(&id))
            .copied()
    }

    fn across(&self, id: u32) -> Option<(Of, u32)> {
        self.kinds.across(self.kind(id)?)
    }

    fn all_are(&self, ids: &[u32], wanted: (Of, u32)) -> bool {
        ids.iter().all(|id| self.across(*id) == Some(wanted))
    }

    fn fits(&self, step: &Step, says: &impl Fn(u32) -> Result<Said>) -> Result<bool> {
        let operands = step.operands.as_slice();

        if step.op == op::CALL {
            return self.calls(operands, says);
        }

        if (op::DERIVATIVE..=op::LAST_OF_THE_DERIVATIVES).contains(&step.op) {
            return Err(Refused::ReachesFor {
                what: Reaches::Screen,
            });
        }

        let fits = match (step.op, operands) {
            (op::PARAMETER, [kind, _]) => self.kinds.kinds.contains_key(kind),

            (op::LABEL, [_]) | (op::FUNCTION_END | op::RETURN | op::UNREACHABLE, []) => {
                step.op != op::RETURN || self.kinds.kinds.get(&self.gives) == Some(&Kind::Nothing)
            }

            (op::VARIABLE, [kind, _, IN_A_FUNCTION, first @ ..]) => {
                let held = self.kinds.pointed_at(*kind);

                held.is_some()
                    && match first {
                        [] => true,
                        [first] => self.kinds.values.get(first).copied() == held,
                        _ => false,
                    }
            }

            (op::LOAD, [kind, _, from]) => {
                self.kind(*from)
                    .and_then(|kind| self.kinds.pointed_at(kind))
                    == Some(*kind)
            }

            (op::STORE, [into, what]) => {
                let held = self
                    .kind(*into)
                    .and_then(|kind| self.kinds.pointed_at(kind));

                held.is_some() && held == self.kind(*what)
            }

            (op::ACCESS | op::ACCESS_IN_BOUNDS, [kind, _, from, path @ ..]) => {
                self.leads_to(*kind, *from, path)
            }

            (op::SELECTION_MERGE, [_, _]) | (op::LOOP_MERGE, [_, _, _]) | (op::BRANCH, [_]) => true,

            (op::BRANCH_IF, [asked, _, _] | [asked, _, _, _, _]) => {
                self.across(*asked) == Some((Of::Flag, 1))
            }

            (op::SWITCH, [asked, _, cases @ ..]) => {
                self.across(*asked) == Some((Of::Int, 1)) && cases.len().is_multiple_of(2)
            }

            (op::RETURN_VALUE, [what]) => self.kind(*what) == Some(self.gives),

            (op::PHI, [kind, _, from @ ..]) => {
                let (pairs, rest) = from.as_chunks::<2>();

                !pairs.is_empty()
                    && rest.is_empty()
                    && self.kinds.pointed_at(*kind).is_none()
                    && pairs.iter().all(|[id, _]| self.kind(*id) == Some(*kind))
            }

            (op::EXTENDED, [kind, _, set, number, taken @ ..]) => {
                Some(*set) == self.extended && self.extends(*kind, *number, taken)
            }

            (_, [kind, _, taken @ ..]) => return self.reckons(step.op, *kind, taken),
            _ => false,
        };

        Ok(fits)
    }

    fn calls(&self, operands: &[u32], says: &impl Fn(u32) -> Result<Said>) -> Result<bool> {
        let [kind, _, function, taken @ ..] = operands else {
            return Ok(false);
        };
        let said = says(*function)?;

        Ok(said.gives == *kind
            && said.takes.len() == taken.len()
            && said
                .takes
                .iter()
                .zip(taken)
                .all(|(kind, id)| self.kind(*id) == Some(*kind)))
    }

    fn leads_to(&self, kind: u32, from: u32, path: &[u32]) -> bool {
        let mut at = self.kind(from).and_then(|kind| self.kinds.pointed_at(kind));

        for id in path {
            if self.across(*id) != Some((Of::Int, 1)) {
                return false;
            }

            at = at.and_then(|kind| self.kinds.part_by_a_value(kind, *id));
        }

        at.is_some() && at == self.kinds.pointed_at(kind)
    }

    fn reckons(&self, op: u32, kind: u32, taken: &[u32]) -> Result<bool> {
        let result = self.kinds.across(kind);
        let count = result.map_or(0, |(_, count)| count);
        let is = |of: Of| result.is_some_and(|(found, _)| found == of);
        let all = |ids: &[u32], of: Of| self.all_are(ids, (of, count));

        let fits = match (op, taken) {
            (op::UNDEFINED, []) => self
                .kinds
                .weights
                .get(&kind)
                .is_some_and(|weight| *weight > 0),
            (op::COPY, [from]) => self.kind(*from) == Some(kind),

            (op::FLOAT_TO_UNSIGNED | op::FLOAT_TO_SIGNED, [_]) => {
                is(Of::Int) && all(taken, Of::Float)
            }

            (op::SIGNED_TO_FLOAT | op::UNSIGNED_TO_FLOAT, [_]) => {
                is(Of::Float) && all(taken, Of::Int)
            }

            (op::BITCAST, [_]) => {
                !is(Of::Flag) && count > 0 && (all(taken, Of::Int) || all(taken, Of::Float))
            }

            (op::FLOAT_NEGATE, [_])
            | (
                op::FLOAT_ADD
                | op::FLOAT_SUBTRACT
                | op::FLOAT_MULTIPLY
                | op::FLOAT_DIVIDE
                | op::FLOAT_REMAINDER
                | op::FLOAT_MODULO,
                [_, _],
            ) => is(Of::Float) && all(taken, Of::Float),

            (op::INT_NEGATE | op::BITS_NOT | op::BITS_REVERSED | op::BITS_COUNTED, [_])
            | (
                op::INT_ADD
                | op::INT_SUBTRACT
                | op::INT_MULTIPLY
                | op::UNSIGNED_DIVIDE
                | op::SIGNED_DIVIDE
                | op::UNSIGNED_MODULO..=op::SIGNED_MODULO
                | op::SHIFT_RIGHT..=op::BITS_AND,
                [_, _],
            ) => is(Of::Int) && all(taken, Of::Int),

            (op::VECTOR_BY_SCALAR, [vector, by]) => {
                is(Of::Float)
                    && self.kind(*vector) == Some(kind)
                    && self.across(*by) == Some((Of::Float, 1))
            }

            (
                op::MATRIX_BY_SCALAR
                | op::VECTOR_BY_MATRIX
                | op::MATRIX_BY_VECTOR
                | op::MATRIX_BY_MATRIX
                | op::TRANSPOSE,
                _,
            ) => self.reckons_with_a_matrix(op, kind, taken),

            (op::DOT, [one, _]) => {
                result == Some((Of::Float, 1))
                    && self
                        .across(*one)
                        .is_some_and(|across| across.0 == Of::Float && self.all_are(taken, across))
            }

            (op::ANY | op::ALL, [one]) => {
                result == Some((Of::Flag, 1)) && matches!(self.across(*one), Some((Of::Flag, 2..)))
            }

            (op::IS_NAN | op::IS_INFINITE, [_]) => is(Of::Flag) && all(taken, Of::Float),

            (op::LOGICAL_EQUAL..=op::LOGICAL_AND, [_, _]) | (op::LOGICAL_NOT, [_]) => {
                is(Of::Flag) && all(taken, Of::Flag)
            }

            (op::SELECT, [asked, one, other]) => {
                let is_asked = match self.across(*asked) {
                    Some((Of::Flag, 1)) => true,
                    Some((Of::Flag, wide)) => wide == count,
                    _ => false,
                };

                is_asked
                    && self.kinds.pointed_at(kind).is_none()
                    && [one, other]
                        .into_iter()
                        .all(|id| self.kind(*id) == Some(kind))
            }

            (op::INT_EQUAL..=op::SIGNED_AT_MOST, [_, _]) => is(Of::Flag) && all(taken, Of::Int),

            (op::FLOAT_EQUAL..=op::FLOAT_UNORDERED_AT_LEAST, [_, _]) => {
                is(Of::Flag) && all(taken, Of::Float)
            }

            (
                op::EXTRACT_AT
                | op::INSERT_AT
                | op::SHUFFLE
                | op::CONSTRUCT
                | op::EXTRACT
                | op::INSERT,
                _,
            ) => self.puts_together(op, kind, taken),

            _ => return Err(Refused::NotAllowed { op }),
        };

        Ok(fits)
    }

    fn reckons_with_a_matrix(&self, op: u32, kind: u32, taken: &[u32]) -> bool {
        let matrix = |id: u32| self.kind(id).and_then(|kind| self.kinds.matrix(kind));
        let floats = |id: u32| match self.across(id) {
            Some((Of::Float, count)) => Some(count),
            _ => None,
        };

        let into = self.kinds.matrix(kind);
        let across = self
            .kinds
            .across(kind)
            .filter(|(of, _)| *of == Of::Float)
            .map(|(_, count)| count);

        match (op, taken) {
            (op::TRANSPOSE, [one]) => {
                matrix(*one).is_some_and(|(rows, columns)| into == Some((columns, rows)))
            }

            (op::MATRIX_BY_SCALAR, [one, by]) => {
                into.is_some() && self.kind(*one) == Some(kind) && floats(*by) == Some(1)
            }

            (op::VECTOR_BY_MATRIX, [one, by]) => matrix(*by).is_some_and(|(rows, columns)| {
                floats(*one) == Some(rows) && across == Some(columns)
            }),

            (op::MATRIX_BY_VECTOR, [one, by]) => matrix(*one).is_some_and(|(rows, columns)| {
                floats(*by) == Some(columns) && across == Some(rows)
            }),

            (op::MATRIX_BY_MATRIX, [one, by]) => {
                matrix(*one)
                    .zip(matrix(*by))
                    .is_some_and(|((rows, inner), (held, columns))| {
                        inner == held && into == Some((rows, columns))
                    })
            }

            _ => false,
        }
    }

    fn puts_together(&self, op: u32, kind: u32, taken: &[u32]) -> bool {
        let within = |from: u32, path: &[u32]| {
            path.iter()
                .try_fold(self.kind(from)?, |kind, at| self.kinds.part_of(kind, *at))
        };

        match (op, taken) {
            (op::EXTRACT_AT, [from, at]) => {
                self.across(*at) == Some((Of::Int, 1))
                    && self.across(*from).is_some_and(|(_, count)| count > 1)
                    && within(*from, &[0]) == Some(kind)
            }

            (op::INSERT_AT, [from, what, at]) => {
                self.across(*at) == Some((Of::Int, 1))
                    && self.across(*from).is_some_and(|(_, count)| count > 1)
                    && self.kind(*from) == Some(kind)
                    && within(*from, &[0]) == self.kind(*what)
            }

            (op::EXTRACT, [from, path @ ..]) => {
                !path.is_empty() && within(*from, path) == Some(kind)
            }

            (op::INSERT, [what, from, path @ ..]) => {
                !path.is_empty()
                    && self.kind(*from) == Some(kind)
                    && within(*from, path).is_some_and(|held| self.kind(*what) == Some(held))
            }

            (op::SHUFFLE, [one, other, at @ ..]) => {
                let (Some(one), Some(other), Some((of, count))) = (
                    self.across(*one),
                    self.across(*other),
                    self.kinds.across(kind),
                ) else {
                    return false;
                };

                one.0 == of
                    && other.0 == of
                    && count as usize == at.len()
                    && one.1 > 1
                    && other.1 > 1
                    && at.iter().all(|at| *at < one.1 + other.1)
            }

            (op::CONSTRUCT, parts) => match self.kinds.across(kind) {
                Some((of, count @ 2..)) => {
                    let given: Option<Vec<_>> = parts.iter().map(|id| self.across(*id)).collect();

                    given.is_some_and(|given| {
                        given.iter().all(|(found, _)| *found == of)
                            && given.iter().map(|(_, count)| *count).sum::<u32>() == count
                    })
                }

                _ => self.kinds.parts_of(kind).is_some_and(|held| {
                    held.len() == parts.len()
                        && held
                            .iter()
                            .zip(parts)
                            .all(|(held, id)| self.kind(*id) == Some(*held))
                }),
            },

            _ => false,
        }
    }

    fn extends(&self, kind: u32, number: u32, taken: &[u32]) -> bool {
        let Some((of, count)) = self.kinds.across(kind) else {
            return false;
        };
        let alike = |of: Of| self.all_are(taken, (of, count));
        let vector_of = |ids: &[u32]| {
            ids.first()
                .and_then(|id| self.across(*id))
                .is_some_and(|across| across.0 == Of::Float && self.all_are(ids, across))
        };

        match (number, taken.len()) {
            (1..=4 | 6 | 8..=24 | 27..=32, 1) => of == Of::Float && alike(Of::Float),
            (25 | 26 | 28 | 37 | 40 | 48 | 79 | 80, 2) => of == Of::Float && alike(Of::Float),
            (43 | 46 | 49 | 50 | 81, 3) => of == Of::Float && alike(Of::Float),

            (5 | 7 | 73..=75, 1) | (38 | 39 | 41 | 42, 2) | (44 | 45, 3) => {
                of == Of::Int && alike(Of::Int)
            }

            (66, 1) | (67, 2) => of == Of::Float && count == 1 && vector_of(taken),
            (68, 2) => of == Of::Float && count == 3 && alike(Of::Float),
            (69, 1) | (71, 2) | (70, 3) => of == Of::Float && alike(Of::Float),

            (72, 3) => {
                of == Of::Float
                    && self.all_are(&taken[..2], (Of::Float, count))
                    && self.across(taken[2]) == Some((Of::Float, 1))
            }

            _ => false,
        }
    }
}
