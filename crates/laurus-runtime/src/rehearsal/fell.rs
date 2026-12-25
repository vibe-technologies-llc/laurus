use std::fmt::{self, Display, Formatter};

use laurus_script::{Claimed, Missed, Where};

use crate::error::Error;

#[derive(Debug)]
pub enum Fell {
    NotRead {
        error: Error,
    },
    NotBegun {
        error: Error,
    },
    Missed(Missed),
    OfAScript {
        error: laurus_script::Error,
        line: String,
        seconds: f64,
    },
    OfTheGame {
        error: Error,
        seconds: f64,
    },
    OfAJoiner {
        number: usize,
        fell: Box<Fell>,
    },
    BeforeTheCase {
        fell: Box<Fell>,
    },
}

fn with_its_causes(formatter: &mut Formatter<'_>, error: &dyn std::error::Error) -> fmt::Result {
    write!(formatter, "{error}")?;

    let mut cause = error.source();

    while let Some(because) = cause {
        write!(formatter, "\n  because {because}")?;
        cause = because.source();
    }

    Ok(())
}

impl Fell {
    pub fn seconds(&self) -> Option<f64> {
        match self {
            Self::NotRead { .. } | Self::NotBegun { .. } => None,
            Self::Missed(missed) => Some(missed.seconds),
            Self::OfAScript { seconds, .. } | Self::OfTheGame { seconds, .. } => Some(*seconds),
            Self::OfAJoiner { fell, .. } | Self::BeforeTheCase { fell } => fell.seconds(),
        }
    }

    pub fn stands_at(&self) -> Option<(&str, Where)> {
        match self {
            Self::NotRead {
                error: Error::Script { source },
            } => Some((source.file(), source.at())),

            Self::NotRead { .. } | Self::NotBegun { .. } | Self::OfTheGame { .. } => None,
            Self::Missed(missed) => Some((missed.file.as_str(), missed.at)),
            Self::OfAScript { error, .. } => Some((error.file(), error.at())),
            Self::OfAJoiner { fell, .. } | Self::BeforeTheCase { fell } => fell.stands_at(),
        }
    }
}

fn claimed(formatter: &mut Formatter<'_>, claimed: &Claimed) -> fmt::Result {
    match claimed {
        Claimed::NotSo => formatter.write_str("what is claimed is not so"),

        Claimed::Another { found, wanted } => {
            write!(formatter, "found  {found}\nwanted {wanted}")
        }

        Claimed::TooFar {
            found,
            wanted,
            within,
        } => write!(
            formatter,
            "found  {found}\nwanted {wanted}, within {within}"
        ),

        Claimed::NeverSo { waited } => {
            write!(formatter, "it was not so in {waited:.2} seconds")
        }
    }
}

impl Display for Fell {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Self::OfAJoiner { number, fell } = self {
            return write!(
                formatter,
                "in the game of who joined as number {number}:\n{fell}"
            );
        }

        if let Self::BeforeTheCase { fell } = self {
            return write!(formatter, "before the case, in before_each:\n{fell}");
        }

        if let Some((file, at)) = self.stands_at() {
            write!(formatter, "{file}{at}")?;

            if let Some(seconds) = self.seconds() {
                write!(formatter, ", {seconds:.2} seconds in")?;
            }

            writeln!(formatter)?;
        }

        match self {
            Self::OfAJoiner { fell, .. } | Self::BeforeTheCase { fell } => fell.fmt(formatter),

            Self::NotRead {
                error: Error::Script { source },
            } => formatter.write_str(&source.words()),

            Self::NotRead { error } | Self::NotBegun { error } => with_its_causes(formatter, error),

            Self::Missed(missed) => {
                writeln!(formatter, "{}", missed.line)?;
                claimed(formatter, &missed.claimed)
            }

            Self::OfAScript { error, line, .. } => {
                if !line.is_empty() {
                    writeln!(formatter, "{line}")?;
                }

                formatter.write_str(&error.words())
            }

            Self::OfTheGame { error, seconds } => {
                writeln!(formatter, "the game went wrong {seconds:.2} seconds in")?;
                with_its_causes(formatter, error)
            }
        }
    }
}
