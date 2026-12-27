use std::{
    env,
    error::Error as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

use laurus_runtime::{
    Came, Folders, Game, Opened, Rehearsal, Result, Session, Validation, packed_beside,
    refused_by_the_processor, scene_asked_for, window_for,
};

use crate::spins::Spinning;

mod spins;

const AS_TESTING: &str = "test";

fn game() -> Result<Game> {
    Game::with(&[&Spinning])
}

fn played(scene: &Path) -> Result<()> {
    let folders = Folders::of_this_person()?;
    let request = window_for(Some(scene), &folders);

    let mut session = Session::open(&request, Validation::of_this_build(), &folders)?
        .with_sound(&request.title)
        .told_to_a_screen_reader(&request.title);

    session.play(scene, None, folders, game)?;
    session.run()
}

fn tested(project: &Path) -> Result<ExitCode> {
    let rehearsal = Rehearsal::of(Opened::at(project)?, &Folders::of_this_person()?, game)?;
    let rehearsed = rehearsal.plays(None, |one| {
        let case = one.case.as_deref().unwrap_or("the whole file");

        match &one.came {
            Came::Held => println!("holds  {}  {case}", one.file),
            Came::PassedOver(why) => println!("passed over  {}  {case}: {why}", one.file),
            Came::Fell(fell) => println!("fails  {}  {case}: {fell}", one.file),
        }
    })?;

    if rehearsed.iter().any(|one| one.came.fell().is_some()) {
        return Ok(ExitCode::FAILURE);
    }

    Ok(ExitCode::SUCCESS)
}

#[inline(never)]
fn run() -> Result<ExitCode> {
    let mut words = env::args_os().skip(1).peekable();

    if words.next_if(|word| word == AS_TESTING).is_some() {
        return tested(
            &words
                .next()
                .map_or_else(|| PathBuf::from("."), PathBuf::from),
        );
    }

    let packed = env::current_exe()
        .ok()
        .and_then(|program| packed_beside(&program));
    let asked = words
        .next()
        .map(PathBuf::from)
        .or(packed)
        .unwrap_or_else(|| PathBuf::from("."));

    played(&scene_asked_for(&asked)?)?;

    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    if let Some(refused) = refused_by_the_processor("game") {
        return refused;
    }

    tracing_subscriber::fmt::init();

    run().unwrap_or_else(|error| {
        eprintln!("game: {error}");

        let mut cause = error.source();

        while let Some(one) = cause {
            eprintln!("  {one}");
            cause = one.source();
        }

        ExitCode::FAILURE
    })
}
