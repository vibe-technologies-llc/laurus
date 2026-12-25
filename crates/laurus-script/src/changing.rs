use std::fmt;

use rhai::Dynamic;

use crate::{shown::LONGEST_SHOWN, tongue::LONGEST_TEXT};

#[derive(Clone, Debug, PartialEq)]
pub enum Simple {
    Whole(i64),
    Number(f64),
    Flag(bool),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settable {
    Whole,
    Number,
    Flag,
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    NotAWholeNumber,
    NotANumber,
    NotFinite,
    NotAFlag,
    TooLong { most: usize },
}

impl fmt::Display for Unfit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAWholeNumber => write!(formatter, "Not a whole number"),
            Self::NotANumber => write!(formatter, "Not a number"),
            Self::NotFinite => write!(formatter, "Not a finite number"),
            Self::NotAFlag => write!(formatter, "Neither true nor false"),
            Self::TooLong { most } => write!(formatter, "Longer than {most} bytes"),
        }
    }
}

impl Settable {
    pub(crate) fn of(held: &Dynamic) -> Option<Self> {
        if held.as_float().is_ok() {
            return Some(Self::Number);
        }

        if held.as_int().is_ok() {
            return Some(Self::Whole);
        }

        if held.as_bool().is_ok() {
            return Some(Self::Flag);
        }

        let text = held.as_immutable_string_ref().ok()?;
        let is_shown_whole = text.chars().count() <= LONGEST_SHOWN && !text.contains(['\n', '\r']);

        is_shown_whole.then(|| Self::Text(text.to_string()))
    }

    pub fn reads(&self, typed: &str) -> Result<Simple, Unfit> {
        match self {
            Self::Whole => typed
                .trim()
                .parse()
                .map(Simple::Whole)
                .map_err(|_| Unfit::NotAWholeNumber),

            Self::Number => {
                let number: f64 = typed.trim().parse().map_err(|_| Unfit::NotANumber)?;

                if number.is_finite() {
                    Ok(Simple::Number(number))
                } else {
                    Err(Unfit::NotFinite)
                }
            }

            Self::Flag => typed
                .trim()
                .parse()
                .map(Simple::Flag)
                .map_err(|_| Unfit::NotAFlag),

            Self::Text(_) if typed.len() > LONGEST_TEXT => {
                Err(Unfit::TooLong { most: LONGEST_TEXT })
            }

            Self::Text(_) => Ok(Simple::Text(typed.to_owned())),
        }
    }
}

impl Simple {
    fn is_of_the_kind_of(&self, held: &Dynamic) -> bool {
        match self {
            Self::Whole(_) => held.as_int().is_ok(),
            Self::Number(number) => number.is_finite() && held.as_float().is_ok(),
            Self::Flag(_) => held.as_bool().is_ok(),

            Self::Text(text) => {
                text.len() <= LONGEST_TEXT && held.as_immutable_string_ref().is_ok()
            }
        }
    }

    fn as_held(&self) -> Dynamic {
        match self {
            Self::Whole(whole) => Dynamic::from_int(*whole),
            Self::Number(number) => Dynamic::from_float(*number),
            Self::Flag(flag) => Dynamic::from_bool(*flag),
            Self::Text(text) => Dynamic::from(text.clone()),
        }
    }

    pub(crate) fn is_put_into(&self, held: &mut Dynamic) {
        if !self.is_of_the_kind_of(held) {
            return;
        }

        if let Some(mut within) = held.write_lock::<Dynamic>() {
            *within = self.as_held();
        }
    }
}
