use std::{collections::BTreeSet, ops::Range};

use crate::{
    defined::{Defined, Defines, defined_in},
    token::{Token, tokens_in},
    used::{Used, used_in},
};

pub const THIS: &str = "this";

#[derive(Debug, Default)]
pub struct Outline {
    pub defined: Vec<Defined>,
    pub uses: Vec<Used>,
    of_what_they_are_called_on: BTreeSet<usize>,
}

pub fn taken_by(defined: &[Defined], function: &Defined) -> Vec<String> {
    let Defines::Function { body, .. } = &function.what else {
        return Vec::new();
    };

    defined
        .iter()
        .filter(|one| {
            one.what == Defines::Variable
                && one.span.start >= function.span.end
                && one.span.end <= body.start
        })
        .map(|one| one.name.clone())
        .collect()
}

pub fn of_what_they_are_called_on(
    text: &str,
    tokens: &[Token],
    defined: &[Defined],
) -> BTreeSet<usize> {
    let this: Vec<usize> = tokens
        .iter()
        .filter(|token| text[token.span.clone()] == *THIS)
        .map(|token| token.span.start)
        .collect();
    let is_said_within = |body: &Range<usize>| {
        this.get(this.partition_point(|at| *at < body.start))
            .is_some_and(|at| *at < body.end)
    };

    defined
        .iter()
        .filter(|function| {
            matches!(&function.what, Defines::Function { body, .. } if is_said_within(body))
        })
        .map(|function| function.span.start)
        .collect()
}

pub fn function_of<'a>(defined: &'a [Defined], name: &str, takes: usize) -> Option<&'a Defined> {
    let named = |one: &&Defined| one.name == name && one.what != Defines::Variable;
    let takes_as_many =
        |one: &&Defined| matches!(one.what, Defines::Function { takes: held, .. } if held == takes);

    defined
        .iter()
        .filter(named)
        .find(takes_as_many)
        .or_else(|| defined.iter().find(named))
}

impl Outline {
    pub fn of(text: &str) -> Self {
        let defined = defined_in(text);

        Self {
            of_what_they_are_called_on: of_what_they_are_called_on(
                text,
                &tokens_in(text),
                &defined,
            ),
            defined,
            uses: used_in(text),
        }
    }

    pub fn is_of_what_it_is_called_on(&self, function: &Defined) -> bool {
        self.of_what_they_are_called_on
            .contains(&function.span.start)
    }

    pub fn functions(&self) -> impl Iterator<Item = &Defined> {
        self.defined
            .iter()
            .filter(|defined| defined.what != Defines::Variable)
    }
}
