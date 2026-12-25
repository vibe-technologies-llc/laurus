use std::{
    collections::BTreeSet,
    io::Read as _,
    path::{Path, PathBuf},
};

use laurus_asset::Pack;
use laurus_scene::{Manifest, Modifies, is_a_title};
use toml::Table;

use super::Named;
use crate::{
    export::words_of,
    packs::{MANIFEST, name_of_a_pack, packs_in},
};

pub const MOST_MODS: usize = 128;

const MOST_BYTES_OF_A_MANIFEST: u64 = 1 << 22;
const MOD: &str = "mod";

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub key: String,
    pub named: Named,
    pub by: Option<String>,
    pub pack: PathBuf,
    pub modifies: Option<Modifies>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhatLies {
    pub additions: Vec<PathBuf>,
    pub mods: Vec<Found>,
}

fn manifest_text(pack: &Pack) -> Option<String> {
    let mut text = String::new();

    if pack.bytes_of(MANIFEST)? > MOST_BYTES_OF_A_MANIFEST {
        return None;
    }

    pack.file(MANIFEST)
        .and_then(|mut file| file.read_to_string(&mut text))
        .inspect_err(|error| {
            tracing::error!(
                error = error as &dyn std::error::Error,
                "what a pack says of itself could not be read"
            );
        })
        .ok()?;

    Some(text)
}

fn begins_a_table_of_a_mod(line: &str) -> bool {
    line.trim_start_matches(|letter: char| letter.is_whitespace() || "[\"'".contains(letter))
        .strip_prefix(MOD)
        .is_some_and(|rest| {
            !rest.starts_with(|letter: char| letter.is_alphanumeric() || "_-".contains(letter))
        })
}

fn is_meant_as_a_mod(text: &str) -> bool {
    text.parse::<Table>().map_or_else(
        |_| text.lines().any(begins_a_table_of_a_mod),
        |says| says.contains_key(MOD),
    )
}

fn unread(pack: &Path) -> Found {
    let name = name_of_a_pack(pack).unwrap_or_default();

    Found {
        key: words_of(name),
        named: Named {
            name: name.to_owned(),
            release: String::new(),
        },
        by: None,
        pack: pack.to_owned(),
        modifies: None,
    }
}

pub(super) fn mod_in(path: &Path) -> Option<Found> {
    let pack = match Pack::opened(path) {
        Ok(pack) => pack,

        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                pack = %path.display(),
                "a pack beside the game could not be read"
            );

            return Some(unread(path));
        }
    };

    pack.bytes_of(MANIFEST)?;

    let Some(text) = manifest_text(&pack) else {
        return Some(unread(path));
    };

    let manifest = match Manifest::read(&text) {
        Ok(manifest) => manifest,

        Err(error) => {
            if !is_meant_as_a_mod(&text) {
                return None;
            }

            tracing::error!(
                error = &error as &dyn std::error::Error,
                pack = %path.display(),
                "what a mod says of itself makes no sense"
            );

            return Some(unread(path));
        }
    };

    let modifies = manifest.modifies?;
    let release = manifest.release.unwrap_or_default();

    if !release.is_empty() && !is_a_title(&release) {
        return Some(unread(path));
    }

    Some(Found {
        key: words_of(&manifest.name),
        named: Named {
            name: manifest.name,
            release,
        },
        by: manifest.credit.by.filter(|by| is_a_title(by)),
        pack: path.to_owned(),
        modifies: Some(modifies),
    })
}

pub fn is_a_mod(pack: &Path) -> bool {
    mod_in(pack).is_some()
}

impl WhatLies {
    pub fn of(added: &Path, own: &Path) -> Self {
        let mut found = Self::default();
        let mut keys = BTreeSet::new();

        let mut keep = |found: &mut Vec<Found>, one: Found| {
            if !keys.insert(one.key.clone()) || found.len() >= MOST_MODS {
                tracing::warn!(
                    pack = %one.pack.display(),
                    "a mod is passed over: one of its name is there already, or there are too many"
                );

                return;
            }

            found.push(one);
        };

        for pack in packs_in(own) {
            let one = mod_in(&pack).unwrap_or_else(|| {
                tracing::warn!(pack = %pack.display(), "a pack among the mods says it is none");

                unread(&pack)
            });

            keep(&mut found.mods, one);
        }

        for pack in packs_in(added) {
            match mod_in(&pack) {
                Some(one) => keep(&mut found.mods, one),
                None => found.additions.push(pack),
            }
        }

        found
            .mods
            .sort_by(|one, other| (&one.key, &one.pack).cmp(&(&other.key, &other.pack)));
        found
    }
}
