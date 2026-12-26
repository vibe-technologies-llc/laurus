use std::{
    io::{Write as _, stdout},
    path::{Path, PathBuf},
};

use laurus_runtime::{Folders, GAME, Game, Opened, Uses, mods_checked_over, scene_asked_for};

use crate::{
    asked::Told,
    error::{Error, Result},
    told::{document_told, prose_is_left_out},
};

fn asked_for(what: &Path) -> Result<PathBuf> {
    if what.exists() {
        Ok(what.to_owned())
    } else {
        Ok(scene_asked_for(what)?)
    }
}

pub fn checked(what: &Path, json: Option<&Told>) -> Result<()> {
    let uses = Uses::of(&asked_for(what)?, &Folders::of_this_person()?)?;
    let broken = uses.how_many_are_broken();
    let mut out = stdout().lock();
    let is_quiet = prose_is_left_out(json);

    if !is_quiet {
        for found in &uses.found {
            writeln!(out, "{found}").ok();
        }
    }

    document_told(json, || uses.document())?;

    if broken > 0 {
        return Err(Error::FoundBroken { broken });
    }

    if is_quiet {
        return Ok(());
    }

    let said = if uses.found.is_empty() {
        "nothing is broken"
    } else {
        "nothing is broken; what is told above fails no check"
    };

    writeln!(out, "{said}").ok();

    Ok(())
}

pub fn tells_what_is_broken(error: &laurus_runtime::Error) {
    if let laurus_runtime::Error::ExportOfTheBroken { found } = error {
        let mut out = stdout().lock();

        for found in found {
            writeln!(out, "{found}").ok();
        }
    }
}

fn game_in(folder: &Path) -> PathBuf {
    let packed = folder.join(GAME);

    if packed.is_file() {
        packed
    } else {
        folder.to_owned()
    }
}

pub fn checked_over(mods: &[PathBuf], game: &Path, json: Option<&Told>) -> Result<()> {
    let opened = Opened::at(&game_in(game))?;
    let checked = mods_checked_over(mods, &opened, Game::default().registry());
    let broken = checked.how_many_fail();
    let mut out = stdout().lock();
    let is_quiet = prose_is_left_out(json);

    if !is_quiet {
        for found in &checked.findings {
            writeln!(out, "{found}").ok();
        }
    }

    document_told(json, || checked.document())?;

    if broken > 0 {
        return Err(Error::ChangesAmiss { amiss: broken });
    }

    if is_quiet {
        return Ok(());
    }

    let tail = if checked.findings.is_empty() {
        ""
    } else {
        "; what is told above fails no check"
    };

    writeln!(
        out,
        "every change finds what it is of, in {} files{tail}",
        checked.files
    )
    .ok();

    Ok(())
}
