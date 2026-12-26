use std::{fs, path::Path};

use laurus_asset::{files, write_whole};
use laurus_runtime::{is_made_over_a_game, may_be_changed_over_a_game, saved_over_a_game};
use laurus_scene::{MaterialFile, nodes::As};

use crate::error::{Error, Result};

pub fn writes_text(
    path: &Path,
    text: &str,
    refused: impl FnOnce(laurus_asset::Error) -> Error,
) -> Result<()> {
    match saved_over_a_game(path, text) {
        Some(saved) => saved.map(drop).map_err(|source| Error::SavingIntoAMod {
            path: path.to_owned(),
            source: Box::new(source),
        }),

        None => write_whole(path, &[text.as_bytes()]).map_err(refused),
    }
}

fn surface_told_by(material: &MaterialFile) -> Option<String> {
    let goes_by_its_nodes = material.says().code.is_empty();

    let nodes = material.nodes().filter(|_| goes_by_its_nodes)?;

    nodes.told(As::Worn).ok().map(|told| told.text)
}

pub fn brings_a_surface(path: &Path, from: Option<&MaterialFile>, to: &MaterialFile) -> bool {
    if !is_made_over_a_game(path) {
        return false;
    }

    let of_the_game = files::path_beneath(path)
        .and_then(|beneath| files::read_to_string(&beneath).ok())
        .and_then(|text| MaterialFile::read(&text).ok());

    surface_told_by(to).is_some_and(|told| {
        from.into_iter()
            .chain(&of_the_game)
            .all(|known| surface_told_by(known).as_ref() != Some(&told))
    })
}

pub fn is_only_read(path: &Path) -> bool {
    files::pack_around(path).is_some() && !may_be_changed_over_a_game(path)
}

pub fn is_a_folder_there(folder: &Path) -> bool {
    folder.is_dir() || (is_made_over_a_game(folder) && !files::names_in(folder).is_empty())
}

pub fn is_there(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
        || (is_made_over_a_game(path) && (files::is_file(path) || is_a_folder_there(path)))
}

pub fn is_of_the_game_alone(path: &Path) -> bool {
    fs::symlink_metadata(path).is_err() && is_there(path)
}
