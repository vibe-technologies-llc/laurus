use std::path::{self, PathBuf};

use xtask::{Error, Result};

use crate::run::Output;

pub const USAGE: &str = "\
cargo xtask <task> [flags]

tasks:
  fmt [--check]             rust-formatter over the workspace
  audit                     cargo audit over Cargo.lock against the advisory database
  lint                      cargo clippy over the workspace and every target, -D warnings
  test [-- <nextest args>]  cargo nextest run over the workspace; fuzz takes them too
  check                     fmt --check, audit, lint and test: the gate before a push
  ship                      laurus and laurus-editor built to be handed on, for x86-64-v3, in target/ship
  fuzz [name]               broken input for every decoder, or for the targets a name is in
  sweep                     how large the target folders of the worktrees are, and what is stale
  help                      this

flags:
  --changed                 lint, test and check: the tests only of the crates a change reaches,
                            and of those that depend on them, against the upstream branch; audit
                            only where a manifest or Cargo.lock changed; formatting stays whole
  --for <time>              fuzz: how long each target runs, as 30s, 10m or 1h, or the number
                            of inputs it is given (default 1m)
  --seed <n>                fuzz: where the dice begin, to run again what a run printed
  --play <file>             fuzz: give the one target named an input that was left behind
  --remove                  sweep: remove what is stale; without it sweep only lists
  --days <n>                sweep: stale is superseded or not touched for n days (default 3)
  --keep-going              run every step though one fails
  -v, --verbose             stream each step's output instead of keeping it under target/xtask/
";

const CHECK: &str = "--check";
const PASSED_ON: &str = "--";
const CHANGED: &str = "--changed";
const REMOVE: &str = "--remove";
const DAYS: &str = "--days";
const FOR: &str = "--for";
const SEED: &str = "--seed";
const PLAY: &str = "--play";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Format,
    Audit,
    Lint,
    Test,
    Check,
    Fuzz,
    Sweep,
    Ship,
    Help,
}

impl Task {
    const ALL: [Self; 9] = [
        Self::Format,
        Self::Audit,
        Self::Lint,
        Self::Test,
        Self::Check,
        Self::Fuzz,
        Self::Sweep,
        Self::Ship,
        Self::Help,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Format => "fmt",
            Self::Audit => "audit",
            Self::Lint => "lint",
            Self::Test => "test",
            Self::Check => "check",
            Self::Fuzz => "fuzz",
            Self::Sweep => "sweep",
            Self::Ship => "ship",
            Self::Help => "help",
        }
    }

    fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|task| task.word() == word)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fuzzing {
    pub name: Option<String>,
    pub budget: Option<String>,
    pub seed: Option<u64>,
    pub play: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub task: Task,
    pub check: bool,
    pub changed: bool,
    pub remove: bool,
    pub days: Option<u64>,
    pub fuzzing: Fuzzing,
    pub keep_going: bool,
    pub output: Output,
    pub passed_on: Vec<String>,
}

pub fn parsed(words: impl IntoIterator<Item = String>) -> Result<Asked> {
    let mut words = words.into_iter();

    let mut task = None;
    let mut check = false;
    let mut changed = false;
    let mut remove = false;
    let mut days = None;
    let mut fuzzing = Fuzzing::default();
    let mut keep_going = false;
    let mut verbose = false;
    let mut help = false;
    let mut passed_on = None;

    while let Some(word) = words.next() {
        match word.as_str() {
            PASSED_ON => passed_on = Some(words.by_ref().collect::<Vec<_>>()),
            CHECK => check = true,
            CHANGED => changed = true,
            REMOVE => remove = true,
            DAYS => days = Some(days_of(words.next())?),
            FOR => fuzzing.budget = Some(budget_of(words.next())?),
            SEED => fuzzing.seed = Some(seed_of(words.next())?),
            PLAY => fuzzing.play = Some(file_of(words.next())?),
            "--keep-going" => keep_going = true,
            "-v" | "--verbose" => verbose = true,
            "-h" | "--help" => help = true,
            flag if flag.starts_with('-') => return Err(Error::UnknownFlag { flag: word }),
            name => match (task, Task::named(name)) {
                (Some(Task::Fuzz), _) if fuzzing.name.is_none() => fuzzing.name = Some(word),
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

    if changed && !matches!(task, Task::Lint | Task::Test | Task::Check | Task::Help) {
        return Err(Error::NotForTask {
            flag: CHANGED,
            task: task.word(),
        });
    }

    if remove && !matches!(task, Task::Sweep | Task::Help) {
        return Err(Error::NotForTask {
            flag: REMOVE,
            task: task.word(),
        });
    }

    if days.is_some() && !matches!(task, Task::Sweep | Task::Help) {
        return Err(Error::NotForTask {
            flag: DAYS,
            task: task.word(),
        });
    }

    for (flag, is_given) in [
        (FOR, fuzzing.budget.is_some()),
        (SEED, fuzzing.seed.is_some()),
        (PLAY, fuzzing.play.is_some()),
    ] {
        if is_given && !matches!(task, Task::Fuzz | Task::Help) {
            return Err(Error::NotForTask {
                flag,
                task: task.word(),
            });
        }
    }

    if fuzzing.play.is_some() && fuzzing.name.is_none() {
        return Err(Error::NothingToPlayTo);
    }

    if passed_on.is_some() && !matches!(task, Task::Test | Task::Fuzz | Task::Help) {
        return Err(Error::NotForTask {
            flag: PASSED_ON,
            task: task.word(),
        });
    }

    Ok(Asked {
        task,
        check,
        changed,
        remove,
        days,
        fuzzing,
        keep_going,
        output: if verbose || task == Task::Fuzz {
            Output::Streamed
        } else {
            Output::Kept
        },
        passed_on: passed_on.unwrap_or_default(),
    })
}

fn days_of(word: Option<String>) -> Result<u64> {
    let word = word.ok_or(Error::NoValue { flag: DAYS })?;

    word.parse().map_err(|_| Error::NotADay { word })
}

fn budget_of(word: Option<String>) -> Result<String> {
    let word = word.ok_or(Error::NoValue { flag: FOR })?;
    let digits = word.strip_suffix(['s', 'm', 'h']).unwrap_or(&word);

    if digits.parse::<u32>().is_ok() {
        Ok(word)
    } else {
        Err(Error::NotABudget { word })
    }
}

fn seed_of(word: Option<String>) -> Result<u64> {
    let word = word.ok_or(Error::NoValue { flag: SEED })?;

    word.parse().map_err(|_| Error::NotASeed { word })
}

fn file_of(word: Option<String>) -> Result<PathBuf> {
    let file = PathBuf::from(word.ok_or(Error::NoValue { flag: PLAY })?);

    path::absolute(&file).map_err(|source| Error::Read { path: file, source })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use xtask::Error;

    use super::{Asked, Fuzzing, Task, parsed};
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
                changed: false,
                remove: false,
                days: None,
                fuzzing: Fuzzing::default(),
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

    #[test]
    fn changed_narrows_lint_test_and_check_and_nothing_else() {
        for task in ["lint", "test", "check"] {
            assert!(
                asked(&[task, "--changed"]).expect("a task").changed,
                "{task}"
            );
        }

        for task in ["fmt", "audit", "sweep"] {
            assert!(
                matches!(
                    asked(&[task, "--changed"]),
                    Err(Error::NotForTask {
                        flag: "--changed",
                        ..
                    })
                ),
                "{task}"
            );
        }
    }

    #[test]
    fn sweep_takes_remove_and_days_and_no_other_task_does() {
        let sweep = asked(&["sweep", "--remove", "--days", "5"]).expect("a task");

        assert!(sweep.remove);
        assert_eq!(sweep.days, Some(5));
        assert!(!asked(&["sweep"]).expect("a task").remove);
        assert_eq!(asked(&["sweep"]).expect("a task").days, None);

        assert!(matches!(
            asked(&["check", "--remove"]),
            Err(Error::NotForTask {
                flag: "--remove",
                task: "check"
            })
        ));
        assert!(matches!(
            asked(&["lint", "--days", "2"]),
            Err(Error::NotForTask {
                flag: "--days",
                task: "lint"
            })
        ));
    }

    #[test]
    fn days_wants_a_whole_number_after_it() {
        assert!(matches!(
            asked(&["sweep", "--days"]),
            Err(Error::NoValue { flag: "--days" })
        ));
        assert!(matches!(
            asked(&["sweep", "--days", "soon"]),
            Err(Error::NotADay { word }) if word == "soon"
        ));
        assert!(matches!(
            asked(&["sweep", "--days", "-1"]),
            Err(Error::NotADay { word }) if word == "-1"
        ));
        assert_eq!(
            asked(&["sweep", "--days", "0"]).expect("a task").days,
            Some(0)
        );
    }

    #[test]
    fn fuzz_takes_a_name_a_budget_a_seed_and_what_is_passed_on() {
        let words = [
            "fuzz",
            "packs",
            "--for",
            "10m",
            "--seed",
            "7",
            "--",
            "-p",
            "laurus-asset",
        ];
        let fuzz = asked(&words).expect("a task");

        assert_eq!(
            fuzz.fuzzing,
            Fuzzing {
                name: Some("packs".to_owned()),
                budget: Some("10m".to_owned()),
                seed: Some(7),
                play: None,
            }
        );
        assert_eq!(fuzz.passed_on, ["-p", "laurus-asset"]);
        assert_eq!(fuzz.output, Output::Streamed);
        assert_eq!(
            asked(&["fuzz"]).expect("a task").fuzzing,
            Fuzzing::default()
        );
        assert!(matches!(
            asked(&["fuzz", "packs", "models"]),
            Err(Error::SecondTask { word }) if word == "models"
        ));
        assert!(matches!(
            asked(&["test", "--for", "10m"]),
            Err(Error::NotForTask {
                flag: "--for",
                task: "test"
            })
        ));
    }

    #[test]
    fn a_budget_is_a_number_of_inputs_or_a_time_and_a_seed_a_whole_number() {
        for sound in ["5000", "30s", "10m", "1h"] {
            assert!(asked(&["fuzz", "--for", sound]).is_ok(), "{sound}");
        }

        for word in ["soon", "", "m", "10d", "-1", "1.5h"] {
            assert!(
                matches!(
                    asked(&["fuzz", "--for", word]),
                    Err(Error::NotABudget { .. })
                ),
                "{word}"
            );
        }

        assert!(matches!(
            asked(&["fuzz", "--for"]),
            Err(Error::NoValue { flag: "--for" })
        ));
        assert!(matches!(
            asked(&["fuzz", "--seed", "x"]),
            Err(Error::NotASeed { word }) if word == "x"
        ));
    }

    #[test]
    fn an_input_is_played_to_a_target_that_is_named() {
        let fuzz = asked(&["fuzz", "packs", "--play", "left/behind"]).expect("a task");
        let play = fuzz.fuzzing.play.expect("a file");

        assert!(play.is_absolute());
        assert!(play.ends_with(Path::new("left/behind")));
        assert!(matches!(
            asked(&["fuzz", "--play", "left/behind"]),
            Err(Error::NothingToPlayTo)
        ));
    }
}
