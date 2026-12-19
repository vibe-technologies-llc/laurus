mod grammar;
mod narrowing;
mod plan;
mod run;
mod sweeping;

use std::{env, error::Error as _, process::ExitCode};

use xtask::{Result, changes::Reach};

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

    if asked.task == Task::Sweep {
        return sweeping::report(&root, asked.remove, asked.days);
    }

    let reach = if asked.changed {
        match narrowing::reach(&root)? {
            Some(reach) => reach,
            None => return Ok(()),
        }
    } else {
        Reach::whole()
    };

    run::all(
        &root,
        &plan::of(&asked, &reach),
        asked.output,
        asked.keep_going,
    )
}
