use std::{
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use laurus_runtime::{Folders, Game, Opened, Rehearsal, Rehearsed};

use crate::{
    asked::Told,
    error::{Error, Result},
    told::{document_told, prose_is_left_out},
};

const SET_IN_BY: &str = "    ";

fn meant_by(words: &[String]) -> (PathBuf, Option<&str>) {
    match words {
        [] => (PathBuf::from("."), None),
        [word] if Opened::is_at(Path::new(word)) => (PathBuf::from(word), None),
        [name] => (PathBuf::from("."), Some(name)),
        [project, name, ..] => (PathBuf::from(project), Some(name)),
    }
}

fn set_in(text: &str) {
    for line in text.lines() {
        println!("{SET_IN_BY}{line}");
    }
}

fn told(rehearsed: &Rehearsed) {
    let Rehearsed {
        file,
        case,
        seconds,
        printed,
        fell,
    } = rehearsed;
    let holds = if fell.is_none() { "holds" } else { "fails" };

    match case {
        Some(case) => println!("{holds}  {file}  {case}  {seconds:.1} s"),
        None => println!("{holds}  {file}"),
    }

    for line in printed {
        set_in(&format!("said {line}"));
    }

    if let Some(fell) = fell {
        set_in(&fell.to_string());
    }
}

pub fn tested(
    words: &[String],
    reached: Option<&Told>,
    threads: Option<NonZeroUsize>,
    json: Option<&Told>,
) -> Result<()> {
    let (project, name) = meant_by(words);
    let opened = Opened::at(&project)?;
    let mut rehearsal = Rehearsal::of(opened, &Folders::of_this_person()?, || Ok(Game::default()))?;

    if let Some(threads) = threads {
        rehearsal = rehearsal.on_threads(threads);
    }

    if reached.is_some() {
        rehearsal = rehearsal.counting_what_is_reached();
    }

    let is_quiet = prose_is_left_out(json);
    let all = rehearsal.plays(name, |rehearsed| {
        if !is_quiet {
            told(rehearsed);
        }
    })?;

    if let Some((told, counted)) = reached.zip(rehearsal.reached()) {
        match told {
            Told::Printed => print!("{counted}"),

            Told::Written(into) => {
                counted.writes(into)?;

                if !is_quiet {
                    println!("{}: what the tests reached", into.display());
                }
            }
        }
    }

    let failed = all
        .iter()
        .filter(|rehearsed| rehearsed.fell.is_some())
        .count();

    document_told(json, || Rehearsed::document(&all))?;

    if failed > 0 {
        return Err(Error::TestsFailed {
            failed,
            of: all.len(),
        });
    }

    if !is_quiet {
        println!("all {} hold", all.len());
    }

    Ok(())
}
