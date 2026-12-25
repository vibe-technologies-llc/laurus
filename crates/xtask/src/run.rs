use std::{
    collections::BTreeSet,
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

use xtask::{Error, Result, Tool};

use crate::plan::{Program, Step, Summary};

const LINES_SHOWN_OF_A_FAILURE: usize = 60;
const LOGS: &str = "xtask";
const NEXTEST_SUMMARY: &str = "Summary [";
const OWN_ENV_NAMES: [&str; 6] = [
    "CARGO_BIN_NAME",
    "CARGO_CRATE_NAME",
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_PATH",
    "CARGO_PRIMARY_PACKAGE",
    "CARGO_TARGET_TMPDIR",
];
const OWN_ENV_PREFIX: &str = "CARGO_PKG_";
const PROGRESS: [&str; 12] = [
    "Compiling ",
    "Checking ",
    "Finished ",
    "Blocking ",
    "Downloading ",
    "Downloaded ",
    "Updating ",
    "Locking ",
    "Fresh ",
    "PASS [",
    "START ",
    "SLOW ",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Kept,
    Streamed,
}

pub fn workspace_root() -> Result<PathBuf> {
    let program = Program::Cargo.path();
    let answer = Command::new(program)
        .args(["locate-project", "--workspace", "--message-format", "plain"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|source| Error::Spawn { program, source })?;

    if !answer.status.success() {
        return Err(Error::NoWorkspace {
            code: answer.status.code(),
        });
    }

    let manifest = String::from_utf8_lossy(&answer.stdout);

    Ok(Path::new(manifest.trim())
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf))
}

pub fn all(root: &Path, steps: &[Step], output: Output, keep_going: bool) -> Result<()> {
    let needed: BTreeSet<Tool> = steps.iter().filter_map(|step| step.needs).collect();

    for tool in needed {
        installed(tool)?;
    }

    let logs = logs_within(root);

    if output == Output::Kept {
        fresh(&logs)?;
    }

    let mut failed = 0;

    for (index, step) in steps.iter().enumerate() {
        let passed = match output {
            Output::Kept => kept(root, &logs, index, step)?,
            Output::Streamed => streamed(root, step)?,
        };

        if !passed {
            failed += 1;

            if !keep_going {
                break;
            }
        }
    }

    match failed {
        0 => Ok(()),
        count => Err(Error::Failed {
            count,
            of: steps.len(),
        }),
    }
}

fn installed(tool: Tool) -> Result<()> {
    let (program, asked): (_, &[&str]) = match tool {
        Tool::Formatter => (Program::Formatter, &["--version"]),
        Tool::Audit => (Program::Cargo, &["audit", "--version"]),
        Tool::Nextest => (Program::Cargo, &["nextest", "--version"]),
    };

    let answered = Command::new(program.path())
        .args(asked)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    match answered {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(Error::ToolMissing { tool }),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Err(Error::ToolMissing { tool }),
        Err(source) => Err(Error::Spawn {
            program: program.path(),
            source,
        }),
    }
}

fn fresh(logs: &Path) -> Result<()> {
    let log_error = |source| Error::Log {
        path: logs.to_path_buf(),
        source,
    };

    if logs.exists() {
        fs::remove_dir_all(logs).map_err(log_error)?;
    }
    fs::create_dir_all(logs).map_err(log_error)
}

fn logs_within(root: &Path) -> PathBuf {
    env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| root.join("target"), PathBuf::from)
        .join(LOGS)
}

fn is_own_cargo_env(name: &str) -> bool {
    name.starts_with(OWN_ENV_PREFIX) || OWN_ENV_NAMES.contains(&name)
}

fn command(root: &Path, step: &Step) -> Command {
    let mut command = Command::new(step.program.path());

    for (name, _) in env::vars_os() {
        if let Some(name) = name.to_str()
            && is_own_cargo_env(name)
        {
            command.env_remove(name);
        }
    }

    command
        .current_dir(root)
        .args(&step.args)
        .envs(step.given.iter().map(|(name, value)| (name, value)));
    command
}

fn kept(root: &Path, logs: &Path, index: usize, step: &Step) -> Result<bool> {
    let path = logs.join(format!("{:02}-{}.log", index + 1, slug(step.name)));
    let log_error = |source| Error::Log {
        path: path.clone(),
        source,
    };

    let log = File::create(&path).map_err(log_error)?;
    let errors = log.try_clone().map_err(log_error)?;

    print!("{} ... ", step.name);
    io::stdout().flush().ok();

    let began = Instant::now();
    let status = command(root, step)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .status()
        .map_err(|source| Error::Spawn {
            program: step.program.path(),
            source,
        })?;
    let took = began.elapsed().as_secs_f64();

    let written = fs::read_to_string(&path).unwrap_or_default();

    if status.success() {
        println!("ok ({took:.1}s)");

        if step.summary == Summary::Nextest
            && let Some(summary) = written.lines().rfind(|line| line.contains(NEXTEST_SUMMARY))
        {
            println!("    {}", summary.trim());
        }
    } else {
        println!("FAILED ({took:.1}s)");

        let lines: Vec<&str> = written.lines().filter(|line| !is_progress(line)).collect();

        for line in &lines[lines.len().saturating_sub(LINES_SHOWN_OF_A_FAILURE)..] {
            println!("    {line}");
        }

        println!("    the whole output: {}", path.display());
    }
    Ok(status.success())
}

fn streamed(root: &Path, step: &Step) -> Result<bool> {
    println!("== {}", step.name);

    let began = Instant::now();
    let status = command(root, step)
        .status()
        .map_err(|source| Error::Spawn {
            program: step.program.path(),
            source,
        })?;

    println!(
        "== {} {} ({:.1}s)",
        step.name,
        if status.success() { "ok" } else { "FAILED" },
        began.elapsed().as_secs_f64()
    );
    Ok(status.success())
}

fn is_progress(line: &str) -> bool {
    let line = line.trim_start();

    PROGRESS.iter().any(|word| line.starts_with(word))
}

fn slug(name: &str) -> String {
    name.split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::{is_own_cargo_env, is_progress, slug};

    #[test]
    fn xtask_s_own_cargo_package_env_is_stripped_while_workspace_settings_stay() {
        assert!(is_own_cargo_env("CARGO_MANIFEST_DIR"));
        assert!(is_own_cargo_env("CARGO_PKG_NAME"));
        assert!(is_own_cargo_env("CARGO_PKG_VERSION_MAJOR"));
        assert!(is_own_cargo_env("CARGO_BIN_NAME"));
        assert!(!is_own_cargo_env("CARGO_TARGET_DIR"));
        assert!(!is_own_cargo_env("CARGO_TERM_COLOR"));
        assert!(!is_own_cargo_env("CARGO_HOME"));
    }

    #[test]
    fn a_failure_is_shown_without_the_build_s_progress() {
        assert!(is_progress("   Compiling laurus-core v0.1.0 (/work)"));
        assert!(is_progress(
            "        PASS [   0.004s] (1/9) xtask grammar::tests::nothing_named_is_refused"
        ));
        assert!(!is_progress(
            "        FAIL [   0.004s] (2/9) xtask grammar::tests::nothing_named_is_refused"
        ));
        assert!(!is_progress("error[E0308]: mismatched types"));
    }

    #[test]
    fn a_step_s_log_is_named_by_its_words() {
        assert_eq!(slug("format check"), "format-check");
        assert_eq!(slug("clippy (all targets)"), "clippy-all-targets");
    }
}
