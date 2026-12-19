mod grammar;
mod plan;
mod run;

use std::{env, error::Error as _, process::ExitCode};

use xtask::Result;

use crate::grammar::Task;

fn main() -> ExitCode {
    match done() {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            eprintln!("xtask: {error}");

            let mut cause = error.source();

            while let Some(below) = cause {
                eprintln!("  because {below}");
                cause = below.source();
            }

            ExitCode::FAILURE
        }
    }
}

fn done() -> Result<()> {
    let asked = grammar::parsed(env::args().skip(1))?;

    if asked.task == Task::Help {
        print!("{}", grammar::USAGE);
        return Ok(());
    }

    let root = run::workspace_root()?;

    run::all(&root, &plan::of(&asked), asked.output, asked.keep_going)
}
