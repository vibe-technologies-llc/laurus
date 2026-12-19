use xtask::{Error, Result};

use crate::run::Output;

pub const USAGE: &str = "\
cargo xtask <task> [flags]

tasks:
  fmt [--check]             rust-formatter over the workspace
  audit                     cargo audit over Cargo.lock against the advisory database
  lint                      cargo clippy over the workspace and every target, -D warnings
  test [-- <nextest args>]  cargo nextest run over the workspace
  check                     fmt --check, audit, lint and test: the gate before a push
  help                      this

flags:
  --keep-going              run every step though one fails
  -v, --verbose             stream each step's output instead of keeping it under target/xtask/
";

const CHECK: &str = "--check";
const PASSED_ON: &str = "--";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Format,
    Audit,
    Lint,
    Test,
    Check,
    Help,
}

impl Task {
    const ALL: [Self; 6] = [
        Self::Format,
        Self::Audit,
        Self::Lint,
        Self::Test,
        Self::Check,
        Self::Help,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Format => "fmt",
            Self::Audit => "audit",
            Self::Lint => "lint",
            Self::Test => "test",
            Self::Check => "check",
            Self::Help => "help",
        }
    }

    fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|task| task.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub task: Task,
    pub check: bool,
    pub keep_going: bool,
    pub output: Output,
    pub passed_on: Vec<String>,
}

pub fn parsed(words: impl IntoIterator<Item = String>) -> Result<Asked> {
    let mut words = words.into_iter();

    let mut task = None;
    let mut check = false;
    let mut keep_going = false;
    let mut verbose = false;
    let mut help = false;
    let mut passed_on = None;

    while let Some(word) = words.next() {
        match word.as_str() {
            PASSED_ON => passed_on = Some(words.by_ref().collect::<Vec<_>>()),
            CHECK => check = true,
            "--keep-going" => keep_going = true,
            "-v" | "--verbose" => verbose = true,
            "-h" | "--help" => help = true,
            flag if flag.starts_with('-') => return Err(Error::UnknownFlag { flag: word }),
            name => match (task, Task::named(name)) {
                (None, Some(named)) => task = Some(named),
                (None, None) => return Err(Error::UnknownTask { word }),
                (Some(_), _) => return Err(Error::SecondTask { word }),
            },
        }
    }

    let task = match (help, task) {
        (true, _) => Task::Help,
        (false, Some(task)) => task,
        (false, None) => return Err(Error::NoTask),
    };

    if check && !matches!(task, Task::Format | Task::Help) {
        return Err(Error::NotForTask {
            flag: CHECK,
            task: task.word(),
        });
    }

    if passed_on.is_some() && !matches!(task, Task::Test | Task::Help) {
        return Err(Error::NotForTask {
            flag: PASSED_ON,
            task: task.word(),
        });
    }

    Ok(Asked {
        task,
        check,
        keep_going,
        output: if verbose {
            Output::Streamed
        } else {
            Output::Kept
        },
        passed_on: passed_on.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use xtask::Error;

    use super::{Asked, Task, parsed};
    use crate::run::Output;

    fn asked(words: &[&str]) -> Result<Asked, Error> {
        parsed(words.iter().map(|word| (*word).to_owned()))
    }

    #[test]
    fn a_bare_task_runs_whole_and_quiet() {
        let check = asked(&["check"]).expect("a task");

        assert_eq!(
            check,
            Asked {
                task: Task::Check,
                check: false,
                keep_going: false,
                output: Output::Kept,
                passed_on: Vec::new(),
            }
        );
    }

    #[test]
    fn every_task_is_named_by_its_word() {
        for task in Task::ALL {
            assert_eq!(asked(&[task.word()]).expect("a task").task, task);
        }
    }

    #[test]
    fn flags_are_read_on_either_side_of_the_task() {
        let before = asked(&["-v", "--keep-going", "lint"]).expect("a task");
        let after = asked(&["lint", "--verbose", "--keep-going"]).expect("a task");

        assert_eq!(before, after);
        assert_eq!(before.output, Output::Streamed);
        assert!(before.keep_going);
    }

    #[test]
    fn what_follows_two_dashes_goes_to_nextest_untouched() {
        let test = asked(&["test", "--", "-p", "xtask", "--no-capture"]).expect("a task");

        assert_eq!(test.passed_on, ["-p", "xtask", "--no-capture"]);
    }

    #[test]
    fn asking_for_help_outranks_everything_beside_it() {
        assert_eq!(asked(&["--help"]).expect("help").task, Task::Help);
        assert_eq!(asked(&["lint", "-h"]).expect("help").task, Task::Help);
        assert_eq!(asked(&["help"]).expect("help").task, Task::Help);
    }

    #[test]
    fn nothing_named_is_refused() {
        assert!(matches!(asked(&[]), Err(Error::NoTask)));
        assert!(matches!(asked(&["-v"]), Err(Error::NoTask)));
    }

    #[test]
    fn a_word_that_is_no_task_is_refused_by_name() {
        assert!(matches!(
            asked(&["chek"]),
            Err(Error::UnknownTask { word }) if word == "chek"
        ));
        assert!(matches!(
            asked(&["lint", "test"]),
            Err(Error::SecondTask { word }) if word == "test"
        ));
        assert!(matches!(
            asked(&["lint", "--fix"]),
            Err(Error::UnknownFlag { flag }) if flag == "--fix"
        ));
    }

    #[test]
    fn a_flag_is_refused_on_a_task_it_does_not_change() {
        assert!(matches!(
            asked(&["lint", "--check"]),
            Err(Error::NotForTask {
                flag: "--check",
                task: "lint"
            })
        ));
        assert!(matches!(
            asked(&["check", "--", "-p", "xtask"]),
            Err(Error::NotForTask {
                flag: "--",
                task: "check"
            })
        ));
        assert!(asked(&["fmt", "--check"]).expect("a task").check);
    }
}
