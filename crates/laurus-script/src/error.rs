use std::fmt;

use crate::hook::Hook;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Where {
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{file}{at} cannot be read as a script")]
    NotAScript {
        file: String,
        at: Where,
        source: Box<rhai::ParseError>,
    },
    #[error("{file}{at} went wrong{}", within(*hook))]
    WentWrong {
        file: String,
        hook: Option<Hook>,
        at: Where,
        source: Box<rhai::EvalAltResult>,
    },
    #[error("{file}: {} takes {} and is written to take {written}", hook.name(), takes(*hook))]
    AnotherShape {
        file: String,
        hook: Hook,
        written: usize,
    },
    #[error("{file} uses {taken}, which is not there or makes no sense")]
    TakesWhatIsNotThere { file: String, taken: String },
    #[error("{file} uses more than {most} files, one through another")]
    TakesTooMany { file: String, most: usize },
    #[error("{file}: what it keeps is past {most} bytes")]
    KeepsTooMuch { file: String, most: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Where {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            return Ok(());
        }

        write!(formatter, ":{}:{}", self.line, self.column)
    }
}

impl From<rhai::Position> for Where {
    fn from(position: rhai::Position) -> Self {
        Self {
            line: position.line().unwrap_or_default(),
            column: position.position().unwrap_or_default(),
        }
    }
}

pub fn takes(hook: Hook) -> String {
    match hook.takes() {
        [] => "nothing".to_owned(),
        takes => takes
            .iter()
            .map(|(name, _)| *name)
            .collect::<Vec<_>>()
            .join(" and "),
    }
}

fn within(hook: Option<Hook>) -> String {
    hook.map_or_else(String::new, |hook| format!(" in {}", hook.name()))
}

impl Error {
    pub fn at(&self) -> Where {
        match self {
            Self::NotAScript { at, .. } | Self::WentWrong { at, .. } => *at,
            Self::AnotherShape { .. }
            | Self::TakesWhatIsNotThere { .. }
            | Self::TakesTooMany { .. }
            | Self::KeepsTooMuch { .. } => Where::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128);
    }
}
