use std::{collections::BTreeSet, ffi::OsString, path::PathBuf};

use xtask::{
    Tool,
    changes::{Reach, Scope},
};

use crate::grammar::{Asked, Fuzzing, Task};

const CHECKS: &str = "xtask";
const FUZZED_FOR_UNLESS_SAID: &str = "1m";
const PROCESSOR_SHIPPED_FOR: &str = "x86-64-v3";
const BUILT_TO_BE_SHIPPED_IN: &str = "target/ship";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: &'static str,
    pub program: Program,
    pub args: Vec<String>,
    pub given: Vec<(&'static str, OsString)>,
    pub needs: Option<Tool>,
    pub summary: Summary,
}

impl Step {
    fn new(
        name: &'static str,
        program: Program,
        args: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            name,
            program,
            args: args.into_iter().map(Into::into).collect(),
            given: Vec::new(),
            needs: None,
            summary: Summary::Nothing,
        }
    }

    const fn needing(mut self, tool: Tool) -> Self {
        self.needs = Some(tool);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Program {
    Cargo,
    Formatter,
}

impl Program {
    pub const fn path(self) -> &'static str {
        match self {
            Self::Cargo => "cargo",
            Self::Formatter => "rust-formatter",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Summary {
    Nothing,
    Nextest,
}

pub fn of(asked: &Asked, reach: &Reach) -> Vec<Step> {
    match asked.task {
        Task::Help | Task::Sweep => Vec::new(),
        Task::Format => vec![format(asked.check)],
        Task::Audit => vec![audit()],
        Task::Ship => vec![ship()],
        Task::Lint => lint(&reach.scope).into_iter().collect(),
        Task::Test => test(&reach.scope, &asked.passed_on).into_iter().collect(),
        Task::Fuzz => vec![fuzz(&asked.fuzzing, &asked.passed_on)],
        Task::Check => [
            Some(format(true)),
            reach.audit.then(audit),
            lint(&reach.scope),
            test(&reach.scope, &[]),
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

fn format(check: bool) -> Step {
    let (name, args): (_, &[&str]) = if check {
        ("format check", &["--check"])
    } else {
        ("format", &[])
    };

    Step::new(name, Program::Formatter, args.iter().copied()).needing(Tool::Formatter)
}

fn audit() -> Step {
    Step::new("advisories", Program::Cargo, ["audit"]).needing(Tool::Audit)
}

fn ship() -> Step {
    let mut step = Step::new(
        "ship",
        Program::Cargo,
        [
            "build",
            "--release",
            "-p",
            "laurus",
            "-p",
            "laurus-editor",
            "--target-dir",
            BUILT_TO_BE_SHIPPED_IN,
        ],
    );

    step.given.push((
        "RUSTFLAGS",
        format!("-C target-cpu={PROCESSOR_SHIPPED_FOR}").into(),
    ));

    step
}

fn is_the_checks_alone(names: &BTreeSet<String>) -> bool {
    names.iter().eq([CHECKS])
}

fn built_for(scope: &Scope) -> Option<Vec<String>> {
    let words: &[&str] = match scope {
        Scope::Nothing => return None,
        Scope::Crates(names) if is_the_checks_alone(names) => &["-p", CHECKS],
        Scope::Crates(_) | Scope::Everything => &["--workspace"],
    };

    Some(words.iter().copied().map(str::to_owned).collect())
}

fn only_of(names: &BTreeSet<String>) -> [String; 2] {
    let packages: Vec<String> = names
        .iter()
        .map(|name| format!("package(={name})"))
        .collect();

    [
        "-E".to_owned(),
        format!("default() & ({})", packages.join(" | ")),
    ]
}

fn lint(scope: &Scope) -> Option<Step> {
    let mut step = Step::new("clippy", Program::Cargo, ["clippy"]);

    step.args.extend(built_for(scope)?);
    step.args
        .extend(["--all-targets", "--", "-D", "warnings"].map(str::to_owned));

    Some(step)
}

fn test(scope: &Scope, passed_on: &[String]) -> Option<Step> {
    let mut step = Step::new("nextest", Program::Cargo, ["nextest", "run"]).needing(Tool::Nextest);

    match scope {
        Scope::Everything if !passed_on.is_empty() => {}
        _ => step.args.extend(built_for(scope)?),
    }

    if let Scope::Crates(names) = scope
        && !is_the_checks_alone(names)
    {
        step.args.extend(only_of(names));
    }

    step.args.extend(passed_on.iter().cloned());
    step.summary = Summary::Nextest;

    Some(step)
}

fn fuzz(fuzzing: &Fuzzing, passed_on: &[String]) -> Step {
    let mut step = Step::new(
        "fuzzing",
        Program::Cargo,
        ["nextest", "run", "--profile", "fuzz"],
    )
    .needing(Tool::Nextest);

    if passed_on.is_empty() {
        step.args.push("--workspace".to_owned());
    }

    let budget = fuzzing.budget.as_deref().unwrap_or(FUZZED_FOR_UNLESS_SAID);
    let seed = fuzzing.seed.map(|seed| seed.to_string().into());
    let play = fuzzing.play.clone().map(PathBuf::into_os_string);

    step.args.extend(fuzzing.name.clone());
    step.args.extend(passed_on.iter().cloned());
    step.given.push(("LAURUS_FUZZ", budget.into()));
    step.given
        .extend(seed.map(|seed| ("LAURUS_FUZZ_SEED", seed)));
    step.given
        .extend(play.map(|play| ("LAURUS_FUZZ_INPUT", play)));

    step
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, path::PathBuf};

    use xtask::{
        Tool,
        changes::{Reach, Scope},
    };

    use super::{PROCESSOR_SHIPPED_FOR, Program, of};
    use crate::{
        grammar::{Asked, Fuzzing, Task},
        run::Output,
    };

    fn asked(task: Task) -> Asked {
        Asked {
            task,
            check: false,
            changed: false,
            remove: false,
            days: None,
            fuzzing: Fuzzing::default(),
            keep_going: false,
            output: Output::Kept,
            passed_on: Vec::new(),
        }
    }

    fn lines(asked: &Asked) -> Vec<String> {
        lines_reaching(asked, &Reach::whole())
    }

    fn lines_reaching(asked: &Asked, reach: &Reach) -> Vec<String> {
        of(asked, reach)
            .iter()
            .map(|step| format!("{} {}", step.program.path(), step.args.join(" ")))
            .collect()
    }

    #[test]
    fn the_gate_formats_audits_lints_and_tests_in_that_order() {
        assert_eq!(
            lines(&asked(Task::Check)),
            [
                "rust-formatter --check",
                "cargo audit",
                "cargo clippy --workspace --all-targets -- -D warnings",
                "cargo nextest run --workspace",
            ]
        );
    }

    #[test]
    fn the_gate_never_writes_what_it_checks() {
        let written = of(&asked(Task::Check), &Reach::whole())
            .into_iter()
            .filter(|step| step.program == Program::Formatter)
            .any(|step| step.args.is_empty());

        assert!(!written);
    }

    #[test]
    fn a_format_without_check_rewrites() {
        assert_eq!(lines(&asked(Task::Format)), ["rust-formatter "]);
    }

    #[test]
    fn a_test_given_its_own_words_runs_only_those() {
        let narrowed = Asked {
            passed_on: vec!["-p".to_owned(), "xtask".to_owned()],
            ..asked(Task::Test)
        };

        assert_eq!(lines(&narrowed), ["cargo nextest run -p xtask"]);
    }

    #[test]
    fn fuzzing_runs_the_targets_alone_for_as_long_as_was_asked() {
        let whole = of(&asked(Task::Fuzz), &Reach::whole());
        let narrowed = Asked {
            fuzzing: Fuzzing {
                name: Some("packs".to_owned()),
                budget: Some("10m".to_owned()),
                seed: Some(7),
                play: Some(PathBuf::from("/left/behind")),
            },
            passed_on: vec!["-p".to_owned(), "laurus-asset".to_owned()],
            ..asked(Task::Fuzz)
        };

        assert_eq!(
            whole[0].args,
            ["nextest", "run", "--profile", "fuzz", "--workspace"]
        );
        assert_eq!(whole[0].given, [("LAURUS_FUZZ", "1m".into())]);
        assert_eq!(
            lines(&narrowed),
            ["cargo nextest run --profile fuzz packs -p laurus-asset"]
        );
        assert_eq!(
            of(&narrowed, &Reach::whole())[0].given,
            [
                ("LAURUS_FUZZ", "10m".into()),
                ("LAURUS_FUZZ_SEED", "7".into()),
                ("LAURUS_FUZZ_INPUT", "/left/behind".into()),
            ]
        );
    }

    #[test]
    fn every_step_names_the_tool_it_cannot_run_without() {
        let needs: Vec<Option<Tool>> = of(&asked(Task::Check), &Reach::whole())
            .iter()
            .map(|step| step.needs)
            .collect();

        assert_eq!(
            needs,
            [
                Some(Tool::Formatter),
                Some(Tool::Audit),
                None,
                Some(Tool::Nextest)
            ]
        );
    }

    #[test]
    fn what_is_shipped_is_built_for_the_baseline_into_a_folder_of_its_own() {
        let steps = of(&asked(Task::Ship), &Reach::whole());

        assert_eq!(
            lines(&asked(Task::Ship)),
            ["cargo build --release -p laurus -p laurus-editor --target-dir target/ship"]
        );
        assert_eq!(
            steps[0].given,
            [("RUSTFLAGS", "-C target-cpu=x86-64-v3".into())]
        );
        assert!(
            !lines(&asked(Task::Check))
                .iter()
                .any(|line| line.contains("build"))
        );
    }

    #[test]
    fn what_is_shipped_and_what_an_export_builds_are_for_the_same_processors() {
        let runtime = include_str!("../../laurus-runtime/src/processor.rs");

        assert!(runtime.contains("BASELINE: Level = Level::V3;"));
        assert!(runtime.contains(&format!("Self::V3 => \"{PROCESSOR_SHIPPED_FOR}\"")));
    }

    #[test]
    fn help_runs_nothing() {
        assert!(of(&asked(Task::Help), &Reach::whole()).is_empty());
        assert!(of(&asked(Task::Sweep), &Reach::whole()).is_empty());
    }

    fn reaching(names: &[&str], audit: bool) -> Reach {
        Reach {
            scope: Scope::Crates(
                names
                    .iter()
                    .map(|name| (*name).to_owned())
                    .collect::<BTreeSet<_>>(),
            ),
            audit,
        }
    }

    #[test]
    fn a_changed_gate_tests_only_the_crates_reached() {
        assert_eq!(
            lines_reaching(
                &asked(Task::Check),
                &reaching(&["laurus-vk", "xtask"], false)
            ),
            [
                "rust-formatter --check",
                "cargo clippy --workspace --all-targets -- -D warnings",
                "cargo nextest run --workspace -E default() & (package(=laurus-vk) | package(=xtask))",
            ]
        );
    }

    #[test]
    fn a_changed_gate_audits_where_a_manifest_or_the_lock_file_changed() {
        let steps = lines_reaching(&asked(Task::Check), &reaching(&["xtask"], true));

        assert_eq!(steps[1], "cargo audit");
        assert_eq!(steps.len(), 4);
    }

    #[test]
    fn a_change_that_reaches_everything_is_the_whole_gate() {
        let everything = Reach {
            scope: Scope::Everything,
            audit: true,
        };

        assert_eq!(
            lines_reaching(&asked(Task::Check), &everything),
            lines(&asked(Task::Check))
        );
    }

    #[test]
    fn a_change_that_reaches_no_crate_still_formats_and_runs_nothing_else() {
        let nothing = Reach {
            scope: Scope::Nothing,
            audit: false,
        };

        assert_eq!(
            lines_reaching(&asked(Task::Check), &nothing),
            ["rust-formatter --check"]
        );
        assert_eq!(
            lines_reaching(&asked(Task::Lint), &nothing),
            Vec::<String>::new()
        );
        assert_eq!(
            lines_reaching(&asked(Task::Test), &nothing),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_changed_test_keeps_the_words_passed_on_after_the_crates() {
        let narrowed = Asked {
            passed_on: vec!["--no-capture".to_owned()],
            ..asked(Task::Test)
        };

        assert_eq!(
            lines_reaching(&narrowed, &reaching(&["xtask"], false)),
            ["cargo nextest run -p xtask --no-capture"]
        );
    }

    #[test]
    fn a_change_that_reaches_the_checks_alone_builds_nothing_of_the_engine() {
        assert_eq!(
            lines_reaching(&asked(Task::Check), &reaching(&["xtask"], false)),
            [
                "rust-formatter --check",
                "cargo clippy -p xtask --all-targets -- -D warnings",
                "cargo nextest run -p xtask",
            ]
        );
    }

    #[test]
    fn a_changed_lint_builds_as_a_whole_one_does_so_dependencies_are_built_once() {
        assert_eq!(
            lines_reaching(&asked(Task::Lint), &reaching(&["a", "b"], false)),
            lines(&asked(Task::Lint))
        );
        assert_eq!(
            lines(&asked(Task::Lint)),
            ["cargo clippy --workspace --all-targets -- -D warnings"]
        );
    }
}
