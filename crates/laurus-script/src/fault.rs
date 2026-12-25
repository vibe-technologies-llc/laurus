use std::{fmt, ops::Range, sync::Arc};

use rhai::ParseErrorType;

use crate::{
    defined::{Defines, defined_in},
    error::{Where, takes},
    hook::Hook,
    token::tokens_in,
    tongue::{Taken, engine},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Unread(Box<ParseErrorType>);

#[derive(Clone, Debug, PartialEq)]
pub enum Wrong {
    DoesNotRead(Unread),
    AnotherShape { hook: Hook, written: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub span: Range<usize>,
    pub at: Where,
    pub wrong: Wrong,
}

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl fmt::Display for Wrong {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DoesNotRead(unread) => unread.fmt(formatter),

            Self::AnotherShape { hook, written } => write!(
                formatter,
                "{} takes {} and is written to take {written}",
                hook.name(),
                takes(*hook)
            ),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}: {}",
            self.at.line, self.at.column, self.wrong
        )
    }
}

pub fn where_in(source: &str, offset: usize) -> Where {
    let before = &source[..offset.min(source.len())];
    let line_begins = before.rfind('\n').map_or(0, |newline| newline + 1);

    Where {
        line: before.matches('\n').count() + 1,
        column: before[line_begins..].chars().count() + 1,
    }
}

fn offset_of(source: &str, Where { line, column }: Where) -> usize {
    if line == 0 || column == 0 {
        return source.len();
    }

    let mut lines = source.split_inclusive('\n');

    let begins: usize = lines
        .by_ref()
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    let within = lines.next().unwrap_or_default();

    begins
        + within
            .char_indices()
            .nth(column.saturating_sub(1))
            .map_or(within.trim_end_matches('\n').len(), |(at, _)| at)
}

fn span_at(source: &str, offset: usize) -> Range<usize> {
    let tokens = tokens_in(source);

    if let Some(token) = tokens.iter().find(|token| token.span.contains(&offset)) {
        return token.span.clone();
    }

    let on = source[offset..]
        .chars()
        .next()
        .filter(|letter| !letter.is_whitespace());

    match on {
        Some(letter) => offset..offset + letter.len_utf8(),

        None => tokens
            .iter()
            .rfind(|token| token.span.end <= offset)
            .map_or(offset..offset, |token| token.span.clone()),
    }
}

pub fn span_of(source: &str, at: Where) -> Range<usize> {
    span_at(source, offset_of(source, at).min(source.len()))
}

pub fn faults_of(source: &str) -> Vec<Fault> {
    let engine = engine(&Arc::default(), &Taken::default(), []);

    if let Err(error) = engine.compile(source) {
        let offset = offset_of(source, error.1.into()).min(source.len());

        return vec![Fault {
            span: span_at(source, offset),
            at: where_in(source, offset),
            wrong: Wrong::DoesNotRead(Unread(error.0)),
        }];
    }

    defined_in(source)
        .into_iter()
        .filter_map(|defined| {
            let Defines::Function { takes, .. } = defined.what else {
                return None;
            };
            let hook = Hook::named(&defined.name).filter(|hook| !hook.is_written_to_take(takes))?;

            Some(Fault {
                at: where_in(source, defined.span.start),
                span: defined.span,
                wrong: Wrong::AnotherShape {
                    hook,
                    written: takes,
                },
            })
        })
        .collect()
}
