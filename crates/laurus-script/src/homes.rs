use std::{collections::BTreeMap, sync::Arc};

use rhai::EvalAltResult;

use crate::{
    defined::{Defines, defined_in},
    error::Where,
    fault::{span_of, where_in},
    hook::Hook,
    running::Written,
    token::{Sort, tokens_in},
};

const OPENS: [&str; 4] = ["(", "[", "{", "${"];
const CLOSES: [&str; 3] = [")", "]", "}"];

#[derive(Clone, Default)]
pub struct Homes {
    texts: BTreeMap<String, Arc<str>>,
    functions: BTreeMap<String, BTreeMap<usize, String>>,
}

fn given_where(text: &str, at: Where, function: &str) -> Option<usize> {
    let from_there = &text[span_of(text, at).start..];
    let tokens: Vec<(Sort, &str)> = tokens_in(from_there)
        .into_iter()
        .filter(|token| token.sort != Sort::Remark)
        .map(|token| (token.sort, &from_there[token.span.clone()]))
        .collect();

    let [(_, called), (Sort::Punctuation, "("), given @ ..] = tokens.as_slice() else {
        return None;
    };

    if *called != function {
        return None;
    }

    let mut deep = 0_usize;
    let mut count = 0;
    let mut is_begun = false;

    for (sort, said) in given {
        let is_a_mark = *sort == Sort::Punctuation;

        if deep == 0 && is_a_mark && *said == ")" {
            return Some(count);
        }

        if deep == 0 && is_a_mark && *said == "," {
            is_begun = false;
            continue;
        }

        count += usize::from(!is_begun);
        is_begun = true;

        if is_a_mark && OPENS.contains(said) {
            deep += 1;
        } else if is_a_mark && CLOSES.contains(said) {
            deep = deep.saturating_sub(1);
        }
    }

    None
}

fn holds(text: &str, function: &str, takes: usize, at: Where) -> bool {
    let place = span_of(text, at).start;
    let has_a_word_there = where_in(text, place) == at;

    has_a_word_there
        && defined_in(text).iter().any(|defined| {
            defined.name == function
                && matches!(
                    &defined.what,
                    Defines::Function { takes: written, body }
                        if *written == takes && body.contains(&place)
                )
        })
}

impl Homes {
    pub fn takes_in(&mut self, file: &str, written: &Written) {
        self.texts.insert(file.to_owned(), written.text.clone());

        for function in written.tree.iter_functions() {
            if Hook::named(function.name).is_none() {
                self.functions
                    .entry(function.name.to_owned())
                    .or_default()
                    .insert(function.params.len(), file.to_owned());
            }
        }
    }

    fn of_the_called<'a>(
        &'a self,
        (caller, called_at): (&str, Where),
        (function, went_wrong_at): (&str, Where),
    ) -> Option<&'a str> {
        let homes = self.functions.get(function)?;
        let text_of = |file: &str| self.texts.get(file).map(AsRef::as_ref);
        let given = text_of(caller).and_then(|text| given_where(text, called_at, function));

        given
            .and_then(|given| homes.get(&given))
            .or_else(|| {
                homes
                    .iter()
                    .find(|(takes, home)| {
                        text_of(home)
                            .is_some_and(|text| holds(text, function, **takes, went_wrong_at))
                    })
                    .map(|(_, home)| home)
            })
            .or_else(|| homes.values().next())
            .map(String::as_str)
    }

    pub fn innermost<'a>(&'a self, file: &'a str, error: &EvalAltResult) -> (&'a str, Where) {
        let at = error.position().into();

        let EvalAltResult::ErrorInFunctionCall(function, _, within, _) = error else {
            return (file, at);
        };
        let went_wrong_at = Where::from(within.position());

        if went_wrong_at == Where::default() {
            return (file, at);
        }

        let home = self
            .of_the_called((file, at), (function, went_wrong_at))
            .unwrap_or(file);

        self.innermost(home, within)
    }
}
