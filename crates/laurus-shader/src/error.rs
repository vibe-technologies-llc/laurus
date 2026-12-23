use std::{fmt, io, path::PathBuf, time::Duration};

use crate::{desk::Message, property::Unheld};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(
        "slangc, the Slang compiler, is not installed: install the shader-slang package, or a release from \
         shader-slang.org, and put slangc on PATH"
    )]
    CompilerMissing,
    #[error("slangc could not be started")]
    Spawn {
        #[source]
        source: io::Error,
    },
    #[error("{} does not compile", program.display())]
    DoesNotCompile { program: PathBuf, code: Option<i32> },
    #[error("{op} {} failed", path.display())]
    Io {
        op: Op,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the reflection of {} could not be read", path.display())]
    Reflection {
        path: PathBuf,
        #[source]
        source: Box<serde_json::Error>,
    },
    #[error("{} is not SPIR-V", path.display())]
    NotSpirv { path: PathBuf },
    #[error("{} is not named as a Rust module is: lower case, digits and underscores, starting with a letter", path.display())]
    ProgramName { path: PathBuf },
    #[error("two programs lay the struct {name} out differently")]
    StructDiffers { name: String },
    #[error("{strukt}.{field} has no mirror in Rust: {why}")]
    FieldNotMirrored {
        strukt: String,
        field: String,
        why: Unmirrored,
    },
    #[error("the parameter {name} of {program} is of no kind a descriptor is made for")]
    ParameterNotUnderstood { program: String, name: String },
    #[error(
        "the entry point {name} of {program} runs at a stage laurus does not know, execution model {model}"
    )]
    StageNotKnown {
        program: String,
        name: String,
        model: u32,
    },
    #[error("slangc did not end in {} seconds and was stopped", after.as_secs())]
    CompiledTooLong { after: Duration },
    #[error("{} is not there", file.display())]
    NoSuchSource { file: PathBuf },
    #[error("{} is no text, or too long a one", file.display())]
    NotAText { file: PathBuf },
    #[error("more than {most} files are brought in")]
    TooManySources { most: usize },
    #[error("{}:{line}: {named} is not there to be brought in", file.display())]
    BringsInWhatIsNotThere {
        file: PathBuf,
        line: u32,
        named: String,
    },
    #[error("{}:{line}: {named} lies outside the project", file.display())]
    BringsInWhatIsOutside {
        file: PathBuf,
        line: u32,
        named: String,
    },
    #[error(
        "{}:{line}: what is brought in is said by its own name in quotes or after import, and by no macro",
        file.display()
    )]
    BringsInWhatIsNotSaid { file: PathBuf, line: u32 },
    #[error(
        "{} works out no surface: it needs Surface surfaceAt(Place place, Properties my)",
        file.display()
    )]
    WorksOutNoSurface { file: PathBuf },
    #[error("{} declares no struct Properties, which may be an empty one", file.display())]
    DeclaresNoProperties { file: PathBuf },
    #[error("{} does not compile", file.display())]
    DoesNotWorkOut {
        file: PathBuf,
        messages: Vec<Message>,
    },
    #[error("{}: the property {name} cannot be: {why}", file.display())]
    PropertyNotHeld {
        file: PathBuf,
        name: String,
        why: Unheld,
    },
    #[error("{} declares more than {most} properties", file.display())]
    TooManyProperties { file: PathBuf, most: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Listing,
    Reading,
    Writing,
}

impl fmt::Display for Op {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Listing => "listing",
            Self::Reading => "reading",
            Self::Writing => "writing",
        })
    }
}

impl Op {
    pub(crate) fn failed_on(self, path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Error {
        let path = path.into();

        move |source| Error::Io {
            op: self,
            path,
            source,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmirrored {
    ScalarWithoutARustType,
    SizeDiffersFromRust,
    PlacedBeforeWhereRustWouldPutIt,
    PlacedOffItsAlignment,
    ArrayWithGapsBetweenElements,
    ArrayWithoutABound,
    NotPlainData,
}

impl fmt::Display for Unmirrored {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ScalarWithoutARustType => "its scalar type has no Rust counterpart",
            Self::SizeDiffersFromRust => "its size is not the size Rust gives the same type",

            Self::PlacedBeforeWhereRustWouldPutIt => {
                "it is placed before the end of the field ahead of it"
            }

            Self::PlacedOffItsAlignment => "it is placed off the alignment Rust needs for it",
            Self::ArrayWithGapsBetweenElements => "its elements are spaced wider than their size",
            Self::ArrayWithoutABound => "it is an array of no fixed length",
            Self::NotPlainData => "it is not plain data",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }
}
