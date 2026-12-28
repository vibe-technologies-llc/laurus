use std::fmt;

use rhai::EvalAltResult;

use crate::{hook::Hook, own_tools::Misdescribed, tongue::LEAVES_THE_SCRIPT_ON};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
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
        source: Box<EvalAltResult>,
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
    #[error("{file}: screen is to be two whole numbers of pixels from {least} to {most}")]
    NoSuchScreen { file: String, least: i64, most: i64 },
    #[error("{file}: longest is seconds of the game above 0 and at most {most}")]
    NoSuchLongest { file: String, most: u64 },
    #[error("{file}{at} calls before_each, which only the test runs, before each of its cases")]
    CallsBeforeEach { file: String, at: Where },
    #[error("{file}: a line takes no file in, and {taken} is one")]
    TakesAFileOnALine { file: String, taken: String },
    #[error("{file}{at} is no tool")]
    NoTool {
        file: String,
        at: Where,
        source: Box<Misdescribed>,
    },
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

pub fn parse_at(source: &rhai::ParseError, text: &str) -> Where {
    let at = source.position();
    let mut at = Where::from(at);

    if matches!(source.err_type(), rhai::ParseErrorType::VariableExpected)
        && let Some(line) = text.lines().nth(at.line.saturating_sub(1))
    {
        let from = at.column.saturating_sub(1);

        at.column = line
            .chars()
            .enumerate()
            .find(|(column, character)| *column >= from && !character.is_whitespace())
            .map_or(at.column, |(column, _)| column + 1);
    }

    at
}

impl From<Where> for rhai::Position {
    fn from(at: Where) -> Self {
        match (u16::try_from(at.line), u16::try_from(at.column)) {
            (Ok(line), Ok(column)) if line > 0 => Self::new(line, column),
            _ => Self::NONE,
        }
    }
}

pub fn takes(hook: Hook) -> String {
    hook.shapes()
        .into_iter()
        .map(|shape| match shape {
            [] => "nothing".to_owned(),
            takes => takes
                .iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(" and "),
        })
        .collect::<Vec<_>>()
        .join(", or ")
}

fn within(hook: Option<Hook>) -> String {
    hook.map_or_else(String::new, |hook| format!(" in {}", hook.name()))
}

pub fn words_of(error: &EvalAltResult) -> String {
    match error {
        EvalAltResult::ErrorInFunctionCall(_, _, within, _) => words_of(within),

        EvalAltResult::ErrorRuntime(thrown, _) | EvalAltResult::ErrorTerminated(thrown, _)
            if !thrown.is_unit() =>
        {
            thrown.to_string()
        }

        error => {
            let said = error.to_string();
            let place = format!(" ({})", error.position());

            said.strip_suffix(&place).unwrap_or(&said).to_owned()
        }
    }
}

impl Error {
    pub fn words(&self) -> String {
        match self {
            Self::NotAScript { source, .. } => source.err_type().to_string(),
            Self::WentWrong { source, .. } => words_of(source),
            Self::NoTool { source, .. } => source.to_string(),
            Self::KeepsTooMuch { most, .. } => format!("what it keeps is past {most} bytes"),

            Self::TakesAFileOnALine { taken, .. } => {
                format!("a line takes no file in, and {taken} is one")
            }

            error => error.to_string(),
        }
    }

    pub fn leaves_the_script_on(&self) -> bool {
        matches!(self, Self::WentWrong { source, .. } if matches!(
            source.unwrap_inner(),
            EvalAltResult::ErrorRuntime(thrown, _) if thrown.tag() == LEAVES_THE_SCRIPT_ON
        ))
    }

    pub const fn file(&self) -> &str {
        match self {
            Self::NotAScript { file, .. }
            | Self::WentWrong { file, .. }
            | Self::AnotherShape { file, .. }
            | Self::TakesWhatIsNotThere { file, .. }
            | Self::TakesTooMany { file, .. }
            | Self::KeepsTooMuch { file, .. }
            | Self::NoSuchScreen { file, .. }
            | Self::NoSuchLongest { file, .. }
            | Self::CallsBeforeEach { file, .. }
            | Self::TakesAFileOnALine { file, .. }
            | Self::NoTool { file, .. } => file.as_str(),
        }
    }

    pub const fn hook(&self) -> Option<Hook> {
        match self {
            Self::WentWrong { hook, .. } => *hook,
            Self::AnotherShape { hook, .. } => Some(*hook),
            Self::NotAScript { .. }
            | Self::TakesWhatIsNotThere { .. }
            | Self::TakesTooMany { .. }
            | Self::KeepsTooMuch { .. }
            | Self::NoSuchScreen { .. }
            | Self::NoSuchLongest { .. }
            | Self::CallsBeforeEach { .. }
            | Self::TakesAFileOnALine { .. }
            | Self::NoTool { .. } => None,
        }
    }

    pub fn at(&self) -> Where {
        match self {
            Self::NotAScript { at, .. }
            | Self::WentWrong { at, .. }
            | Self::CallsBeforeEach { at, .. }
            | Self::NoTool { at, .. } => *at,

            Self::AnotherShape { .. }
            | Self::TakesWhatIsNotThere { .. }
            | Self::TakesTooMany { .. }
            | Self::KeepsTooMuch { .. }
            | Self::NoSuchScreen { .. }
            | Self::NoSuchLongest { .. }
            | Self::TakesAFileOnALine { .. } => Where::default(),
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
