use std::{
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use laurus_runtime::{Came, Folders, Game, Opened, Rehearsal, Rehearsed};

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
        came,
    } = rehearsed;
    let holds = match came {
        Came::Held => "holds",
        Came::PassedOver(_) => "passed over",
        Came::Fell(_) => "fails",
    };

    match case {
        Some(case) => println!("{holds}  {file}  {case}  {seconds:.1} s"),
        None => println!("{holds}  {file}"),
    }

    for line in printed {
        set_in(&format!("said {line}"));
    }

    match came {
        Came::Held => {}
        Came::PassedOver(why) => set_in(why),
        Came::Fell(fell) => set_in(&fell.to_string()),
    }
}

fn all_held(held: usize, passed_over: usize) -> String {
    match passed_over {
        0 => format!("all {held} hold"),
        _ => format!("all {held} hold, {passed_over} passed over"),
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
        .filter(|rehearsed| rehearsed.came.fell().is_some())
        .count();
    let passed_over = all
        .iter()
        .filter(|rehearsed| matches!(rehearsed.came, Came::PassedOver(_)))
        .count();

    document_told(json, || Rehearsed::document(&all))?;

    if failed > 0 {
        return Err(Error::TestsFailed {
            failed,
            of: all.len(),
        });
    }

    if !is_quiet {
        println!("{}", all_held(all.len() - passed_over, passed_over));
    }

    Ok(())
}
