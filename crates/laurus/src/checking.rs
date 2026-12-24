use std::{
    io::{Write as _, stdout},
    path::{Path, PathBuf},
};

use laurus_runtime::{Folders, Uses, scene_asked_for};

use crate::error::{Error, Result};

fn asked_for(what: &Path) -> Result<PathBuf> {
    if what.exists() {
        Ok(what.to_owned())
    } else {
        Ok(scene_asked_for(what)?)
    }
}

pub fn checked(what: &Path) -> Result<()> {
    let uses = Uses::of(&asked_for(what)?, &Folders::of_this_person()?.sources)?;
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
