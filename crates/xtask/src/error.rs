use std::{fmt, io, path::PathBuf};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no task named; `cargo xtask help` lists them")]
    NoTask,
    #[error("`{word}` is not a task; `cargo xtask help` lists them")]
    UnknownTask { word: String },
    #[error("`{word}` follows a task already named; xtask runs one at a time")]
    SecondTask { word: String },
    #[error("`{flag}` is not a flag xtask reads")]
    UnknownFlag { flag: String },
    #[error("`{flag}` does not apply to `{task}`")]
    NotForTask {
        flag: &'static str,
        task: &'static str,
    },
    #[error("{tool} is not installed; {}", .tool.remedy())]
    ToolMissing { tool: Tool },
    #[error("could not start `{program}`")]
    Spawn {
        program: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("cargo could not say where the workspace is (exit code {code:?})")]
    NoWorkspace { code: Option<i32> },
    #[error("could not keep a step's output at {path}")]
    Log {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{count} of {of} steps failed")]
    Failed { count: usize, of: usize },
    #[error("could not read {path}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("`{command}` failed (exit code {code:?})")]
    Git {
        command: &'static str,
        code: Option<i32>,
    },
    #[error("the branch has no upstream and the remote names no default branch to compare against")]
    NoBase,
    #[error("`cargo metadata` failed (exit code {code:?})")]
    Metadata { code: Option<i32> },
    #[error("`cargo metadata` did not answer in JSON")]
    MetadataNotJson {
        #[source]
        source: serde_json::Error,
    },
    #[error("`cargo metadata` answered without {field}")]
    MetadataShape { field: &'static str },
    #[error("`--days` takes a whole number of days, not `{word}`")]
    NotADay { word: String },
    #[error("`--for` takes a number of inputs or a time as 30s, 10m or 1h, not `{word}`")]
    NotABudget { word: String },
    #[error("`--seed` takes a whole number, not `{word}`")]
    NotASeed { word: String },
    #[error("`--play` gives an input to one target, and none is named")]
    NothingToPlayTo,
    #[error("`{flag}` takes a value")]
    NoValue { flag: &'static str },
    #[error("{path} is not inside the target folder of a worktree; nothing there is removed")]
    OutsideATarget { path: PathBuf },
    #[error("could not remove {path}")]
    Remove {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("Cargo.lock is not TOML")]
    LockNotToml {
        #[source]
        source: Box<toml::de::Error>,
    },
    #[error("Cargo.lock is of version {version:?}, which xtask does not read")]
    LockVersion { version: Option<i64> },
    #[error("Cargo.lock has a package without {field}")]
    LockShape { field: &'static str },
    #[error("Cargo.lock lists the dependency `{word}`, which is no package of it")]
    LockDependencyUnresolved { word: String },
    #[error("Cargo.lock lists the dependency `{word}`, which fits more than one package of it")]
    LockDependencyAmbiguous { word: String },
    #[error("{path} is not a manifest cargo would read")]
    Manifest {
        path: PathBuf,
        #[source]
        source: Box<toml::de::Error>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tool {
    Formatter,
    Audit,
    Nextest,
}

impl Tool {
    pub const fn remedy(self) -> &'static str {
        match self {
            Self::Formatter => "put rust-formatter on PATH",
            Self::Audit => "run `cargo install cargo-audit --locked`",
            Self::Nextest => "run `cargo install cargo-nextest --locked`",
        }
    }
}

impl fmt::Display for Tool {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Formatter => "rust-formatter",
            Self::Audit => "cargo-audit",
            Self::Nextest => "cargo-nextest",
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
