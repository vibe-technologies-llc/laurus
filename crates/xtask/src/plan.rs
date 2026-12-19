use xtask::Tool;

use crate::grammar::{Asked, Task};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub name: &'static str,
    pub program: Program,
    pub args: Vec<String>,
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

pub fn of(asked: &Asked) -> Vec<Step> {
    match asked.task {
        Task::Help => Vec::new(),
        Task::Format => vec![format(asked.check)],
        Task::Audit => vec![audit()],
        Task::Lint => vec![lint()],
        Task::Test => vec![test(&asked.passed_on)],
        Task::Check => vec![format(true), audit(), lint(), test(&[])],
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

fn lint() -> Step {
    Step::new(
        "clippy",
        Program::Cargo,
        [
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )
}

fn test(passed_on: &[String]) -> Step {
    let mut step = Step::new("nextest", Program::Cargo, ["nextest", "run"]).needing(Tool::Nextest);

    if passed_on.is_empty() {
        step.args.push("--workspace".to_owned());
    } else {
        step.args.extend(passed_on.iter().cloned());
    }

    step.summary = Summary::Nextest;
    step
}

#[cfg(test)]
mod tests {
    use xtask::Tool;

    use super::{Program, of};
    use crate::{
        grammar::{Asked, Task},
        run::Output,
    };

    fn asked(task: Task) -> Asked {
        Asked {
            task,
            check: false,
            keep_going: false,
            output: Output::Kept,
            passed_on: Vec::new(),
        }
    }

    fn lines(asked: &Asked) -> Vec<String> {
        of(asked)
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
        let written = of(&asked(Task::Check))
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
    fn every_step_names_the_tool_it_cannot_run_without() {
        let needs: Vec<Option<Tool>> = of(&asked(Task::Check))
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
    fn help_runs_nothing() {
        assert!(of(&asked(Task::Help)).is_empty());
    }
}
