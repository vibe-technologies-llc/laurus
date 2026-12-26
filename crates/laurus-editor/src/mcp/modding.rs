use std::path::{Path, PathBuf};

use laurus_runtime::{Folders, GameToMod, LeftOut, is_a_mods_folder};
use laurus_scene::Registry;
use tracing::Level;

use crate::{
    error::{Error, Result},
    log::Messages,
    memory::Memory,
};

fn runtime(source: laurus_runtime::Error) -> Error {
    Error::Runtime {
        source: Box::new(source),
    }
}

fn where_its_game_is(folder: &Path, said: Option<&Path>, folders: &Folders) -> Result<PathBuf> {
    if let Some(said) = said {
        return Ok(said.to_owned());
    }

    Memory::within(&folders.settings)?
        .game_of(folder)
        .map(Path::to_owned)
        .ok_or(Error::WhereTheGameOfTheModIs)
}

pub fn lays_its_game_beneath(
    folder: &Path,
    said: Option<&Path>,
    (folders, registry): (&Folders, &Registry),
    messages: &Messages,
) -> Result<Option<(PathBuf, GameToMod)>> {
    if !is_a_mods_folder(folder) {
        return match said {
            Some(_) => Err(Error::NoModToLayOverAGame),
            None => Ok(None),
        };
    }

    let at = where_its_game_is(folder, said, folders)?;
    let game = GameToMod::at(&at).map_err(runtime)?;

    let amiss = game
        .is_laid_beneath(folder, folders, registry)
        .map_err(runtime)?;

    for why in amiss {
        if let LeftOut::ForAnotherGame { game } = why {
            return Err(Error::ModOfAnotherGame { game });
        }

        messages.say(Level::WARN, format!("The mod does not fit: {why}"));
    }

    Ok(Some((at, game)))
}

#[cfg(test)]
mod tests {
    use laurus_fuzz::Scratch;

    use super::*;

    #[test]
    fn the_game_of_a_mod_is_where_it_is_said_to_be_and_else_where_the_editor_had_it() {
        let scratch = Scratch::made();
        let folders = Folders {
            sources: scratch.path("sources"),
            library: scratch.path("library"),
            settings: scratch.path("settings"),
            saves: scratch.path("saves"),
            upscalers: scratch.path("data"),
            packs: scratch.path("packs"),
        };
        let camp = scratch.path("camp");
        let (had, said) = (scratch.path("had"), scratch.path("said"));

        let unknown = where_its_game_is(&camp, None, &folders);

        let mut memory = Memory::within(&folders.settings).expect("a memory");

        memory.is_over_a_game(&camp, &had);
        memory.keep().expect("it is kept");

        assert!(matches!(unknown, Err(Error::WhereTheGameOfTheModIs)));
        assert_eq!(where_its_game_is(&camp, None, &folders).unwrap(), had);
        assert_eq!(
            where_its_game_is(&camp, Some(&said), &folders).unwrap(),
            said
        );
    }
}
