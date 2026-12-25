use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines {
    pub first: u32,
    pub last: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    Loops,
    ReturnsEarly,
    Jumps,
    IsNotUnderstood,
    Calls(String),
    Compares,
    DividesByWhatMayBeNothing,
    TakesARemainder,
    Swizzles,
    MakesTwoNumbers,
    ChangesWithinAnExpression,
    WritesWhatItIsGiven,
    ShadowsAName,
    IsOfAKindNoWireCarries(String),
    RaisesWhatMayBeBelowNothing,
    TakesTheRootOfWhatMayBeBelowNothing,
    ChoosesWhereAWayMayBreak,
    MixesByMoreThanOneShare,
    Works(&'static str),
    HasMacros,
    MakesTooManyNodes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub file: String,
    pub lines: Lines,
    pub why: Why,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub told_as_nodes: usize,
    pub kept: Vec<Kept>,
    pub renamed: Vec<(String, String)>,
    pub comments: Vec<Kept>,
    pub never_called: Vec<(String, Lines)>,
    pub never_run: Vec<(String, Lines)>,
    pub is_one_piece: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotUntold {
    IsTooLong,
    IsNotClosed { line: u32 },
    HasAStrangeLetter { line: u32 },
    StopsAt { line: u32 },
    GoesTooDeep { line: u32 },
    HasNoSurface,
    HasAPropertyNoNodeSays { line: u32 },
    ReadsAPictureInLines { line: u32 },
    IsTooMuch,
}

impl fmt::Display for NotUntold {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IsTooLong => formatter.write_str("it is too long to be read"),

            Self::IsNotClosed { line } => {
                write!(formatter, "what begins at line {line} is never closed")
            }

            Self::HasAStrangeLetter { line } => {
                write!(formatter, "line {line} has a letter that is no Slang")
            }

            Self::StopsAt { line } => {
                write!(
                    formatter,
                    "it cannot be read past what begins at line {line}"
                )
            }

            Self::GoesTooDeep { line } => {
                write!(formatter, "line {line} lies too deep within itself")
            }

            Self::HasNoSurface => formatter.write_str("it has no surfaceAt that nodes could end"),

            Self::HasAPropertyNoNodeSays { line } => {
                write!(formatter, "no node says the property at line {line}")
            }

            Self::ReadsAPictureInLines { line } => write!(
                formatter,
                "line {line} reads a picture in a way no node says, and lines of code are given no pictures"
            ),

            Self::IsTooMuch => {
                formatter.write_str("it is too much to stand on a canvas, even as one node of code")
            }
        }
    }
}

impl std::error::Error for NotUntold {}

impl fmt::Display for Why {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Loops => formatter.write_str("it goes round in a loop"),
            Self::ReturnsEarly => formatter.write_str("it returns before the end"),
            Self::Jumps => formatter.write_str("it breaks off or goes on"),
            Self::IsNotUnderstood => formatter.write_str("it is written in a way not read here"),
            Self::Calls(name) => write!(formatter, "no node says {name}"),
            Self::Compares => formatter.write_str("no node compares"),

            Self::DividesByWhatMayBeNothing => {
                formatter.write_str("it divides by what may be nothing")
            }

            Self::TakesARemainder => formatter.write_str("no node takes that remainder"),
            Self::Swizzles => formatter.write_str("no node takes those parts together"),
            Self::MakesTwoNumbers => formatter.write_str("no node puts two numbers together"),

            Self::ChangesWithinAnExpression => {
                formatter.write_str("it changes something while working something else out")
            }

            Self::WritesWhatItIsGiven => formatter.write_str("it writes what it is given"),

            Self::ShadowsAName => {
                formatter.write_str("it gives a name within that already stands outside")
            }

            Self::IsOfAKindNoWireCarries(kind) => write!(formatter, "no wire carries {kind}"),

            Self::RaisesWhatMayBeBelowNothing => {
                formatter.write_str("it raises what may be below nothing to a power")
            }

            Self::TakesTheRootOfWhatMayBeBelowNothing => {
                formatter.write_str("it takes the root of what may be below nothing")
            }

            Self::ChoosesWhereAWayMayBreak => {
                formatter.write_str("one of the ways it chooses between may not be worked out")
            }

            Self::MixesByMoreThanOneShare => {
                formatter.write_str("it mixes each part by its own share")
            }

            Self::Works(what) => write!(formatter, "no node does {what}"),
            Self::HasMacros => formatter.write_str("it is written with macros"),

            Self::MakesTooManyNodes => {
                formatter.write_str("it would be more nodes than a canvas holds")
            }
        }
    }
}

impl fmt::Display for Lines {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.last {
            write!(formatter, "line {}", self.first)
        } else {
            write!(formatter, "lines {} to {}", self.first, self.last)
        }
    }
}

impl fmt::Display for Kept {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}, {}: {}", self.file, self.lines, self.why)
    }
}

impl Report {
    pub fn said(&self) -> String {
        if self.is_one_piece {
            let why = self
                .kept
                .first()
                .map_or_else(String::new, |kept| format!(": {}", kept.why));

            return format!("Nothing of it could be told apart, so it is one node of code{why}");
        }

        let mut said = format!("{} of its statements became nodes", self.told_as_nodes);

        if !self.kept.is_empty() {
            let kept: Vec<String> = self.kept.iter().map(Kept::to_string).collect();

            said = format!("{said}; kept as code: {}", kept.join("; "));
        }

        for (was, is) in &self.renamed {
            said = format!("{said}; {was} is now called {is}");
        }

        for comment in &self.comments {
            said = format!(
                "{said}; the comment in {}, {}, is not on the canvas",
                comment.file, comment.lines
            );
        }

        for (file, lines) in &self.never_run {
            said = format!("{said}; {file}, {lines}, never runs and is not on the canvas");
        }

        for (name, lines) in &self.never_called {
            said = format!("{said}; {name}, {lines}, is never called and is not on the canvas");
        }

        said
    }
}
