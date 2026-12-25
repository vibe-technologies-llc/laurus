use std::{
    io::{Write as _, stdout},
    path::{Path, PathBuf},
};

use laurus_runtime::{
    Folders, GAME, Game, ModNote, Opened, Uses, met_by_a_folder, scene_asked_for,
};

use crate::error::{Error, Result};

fn asked_for(what: &Path) -> Result<PathBuf> {
    if what.exists() {
        Ok(what.to_owned())
    } else {
        Ok(scene_asked_for(what)?)
    }
}

pub fn checked(what: &Path) -> Result<()> {
    let uses = Uses::of(&asked_for(what)?, &Folders::of_this_person()?)?;
    let broken = uses.how_many_are_broken();
    let mut out = stdout().lock();

    for found in &uses.found {
        writeln!(out, "{found}").ok();
    }

    if broken > 0 {
        return Err(Error::FoundBroken { broken });
    }

    let said = if uses.found.is_empty() {
        "nothing is broken"
    } else {
        "nothing is broken; what is told above fails no check"
    };

    writeln!(out, "{said}").ok();

    Ok(())
}

fn game_in(folder: &Path) -> PathBuf {
    let packed = folder.join(GAME);

    if packed.is_file() {
        packed
    } else {
        folder.to_owned()
    }
}

pub fn checked_over(folder: &Path, game: &Path) -> Result<()> {
    let opened = Opened::at(&game_in(game))?;
    let checked = met_by_a_folder(folder, &opened.folder, Game::default().registry());
    let mut out = stdout().lock();
    let mut amiss = 0;

    for (changes, met) in &checked {
        let notes = match met {
            Ok(met) => met
                .iter()
                .map(|met| ModNote::Met {
                    file: changes.clone(),
                    met: met.clone(),
                })
                .collect(),
            Err(note) => vec![note.clone()],
        };

        amiss += notes.len();

        for note in notes {
            writeln!(out, "{note}").ok();
        }
    }

    if amiss > 0 {
        return Err(Error::ChangesAmiss { amiss });
    }

    writeln!(
        out,
        "every change finds what it is of, in {} files",
        checked.len()
    )
    .ok();

    Ok(())
}
