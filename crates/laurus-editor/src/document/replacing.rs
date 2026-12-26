use std::collections::{BTreeMap, BTreeSet};

use laurus_runtime::{FieldOfAFile, Lane, NamedAs, files_named_in, names_a_file};
use laurus_scene::{Amiss, Key, Keyed, Keys, Part, Parts, Scene, Written};
use toml::Table;

use super::{Document, placed::news};
use crate::{
    error::Result,
    filing::{Shelves, named_anew_in_a_field},
};

const REPLACES: &str = "replace a file";
const KEYS: &str = "keys";
const SETS: &str = "sets";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Replaced {
    pub fields: usize,
    pub entities: usize,
    pub prefabs: usize,
    pub amiss: Vec<Amiss>,
}

impl Document {
    pub fn files_named(&self) -> Result<BTreeMap<String, Option<NamedAs>>> {
        let folded = self.folded()?;
        let mut named = BTreeMap::new();

        for written in every_entity(&folded) {
            if let Some(from) = &written.from {
                named.insert(from.clone(), None);
            }
        }

        let parts = every_entity(&folded)
            .map(|written| &written.parts)
            .chain([&folded.whole]);

        for file in parts.flat_map(files_named_in) {
            let takes = names_a_file(&file.part, file.field).map(|of| of.takes);

            named.insert(file.file, takes);
        }

        Ok(named)
    }

    pub fn would_replace(&self, shelves: &Shelves, file: &str) -> Result<Replaced> {
        let mut folded = self.folded()?;
        let as_it_is = |text: &str| shelves.instead(text, file, file);

        let mut would = replaces_throughout(&mut folded, &as_it_is);

        would.prefabs = self.prefabs_naming(shelves, file);

        Ok(would)
    }

    pub fn replaces_file(&mut self, shelves: &Shelves, file: &str, by: &str) -> Result<Replaced> {
        let folded = self.folded()?;
        let mut anew = folded.clone();
        let is_the_same = shelves.instead(file, by, by).is_some();
        let instead = |text: &str| {
            (!is_the_same)
                .then(|| shelves.instead(text, file, by))
                .flatten()
        };

        let mut replaced = replaces_throughout(&mut anew, &instead);

        replaced.prefabs = self.prefabs_naming(shelves, file);

        if replaced.fields == 0 {
            return Ok(replaced);
        }

        let before = self.laid_out(&folded)?;
        let after = self.laid_out(&anew)?;

        self.edit(REPLACES, None, |editing| {
            editing.becomes_as(&before.scene, after.scene);
        });
        replaced.amiss = news(&before.amiss, after.amiss);

        Ok(replaced)
    }

    fn prefabs_naming(&self, shelves: &Shelves, file: &str) -> usize {
        let mut to_read: Vec<String> = every_entity(&self.scene)
            .filter_map(|written| written.from.clone())
            .collect();
        let mut read = BTreeSet::new();
        let mut naming = 0;

        while let Some(from) = to_read.pop() {
            let Ok(path) = self.prefabs.path_of(&from) else {
                continue;
            };

            if !read.insert(path.clone()) {
                continue;
            }

            let Ok(mut prefab) = self.prefabs.read_at(&path, &self.registry) else {
                continue;
            };

            to_read.extend(every_entity(&prefab).filter_map(|written| written.from.clone()));

            let as_it_is = |text: &str| shelves.instead(text, file, file);
            let names_it = replaces_throughout(&mut prefab, &as_it_is).fields > 0;

            naming += usize::from(names_it);
        }

        naming
    }
}

fn every_entity(scene: &Scene) -> impl Iterator<Item = &Written> {
    scene.entities.values().chain(scene.strays.values())
}

fn replaces_throughout(scene: &mut Scene, anew: &impl Fn(&str) -> Option<String>) -> Replaced {
    let mut replaced = Replaced::default();

    for written in scene.entities.values_mut().chain(scene.strays.values_mut()) {
        let mut fields = replaces_in(&mut written.parts, anew);

        if let Some(from) = written.from.as_deref().and_then(anew) {
            written.from = Some(from);
            fields += 1;
        }

        replaced.fields += fields;
        replaced.entities += usize::from(fields > 0);
    }

    replaced.fields += replaces_in(&mut scene.whole, anew);
    replaced
}

fn replaces_in(parts: &mut Parts, anew: &impl Fn(&str) -> Option<String>) -> usize {
    let mut fields = 0;

    for (part, table) in parts {
        let keyed = (part == Lane::NAME).then(|| set_by(table)).flatten();

        for (field, value) in table.iter_mut() {
            let Some(text) = value.as_str() else {
                continue;
            };

            let renamed = match keyed.filter(|_| field == KEYS) {
                Some(of) => keys_anew(of, text, anew),

                None => {
                    let spelt = names_a_file(part, field).map(|of| of.spelt);

                    named_anew_in_a_field(field, spelt, text, anew)
                }
            };

            if let Some(renamed) = renamed {
                *value = renamed.into();
                fields += 1;
            }
        }
    }

    fields
}

fn set_by(lane: &Table) -> Option<FieldOfAFile> {
    let (part, field) = lane.get(SETS)?.as_str()?.split_once('.')?;

    names_a_file(part, field)
}

fn keys_anew(
    of: FieldOfAFile,
    text: &str,
    anew: &impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let mut keys = Keys::read(text).ok()?;

    let renamed: Vec<Key> = keys
        .iter()
        .filter_map(|key| {
            let Keyed::Text(file) = &key.is else {
                return None;
            };
            let file = named_anew_in_a_field(of.field, Some(of.spelt), file, anew)?;

            Some(Key {
                at: key.at,
                is: Keyed::Text(file.into()),
                goes: key.goes,
            })
        })
        .collect();

    if renamed.is_empty() {
        return None;
    }

    for key in renamed {
        keys.put(key);
    }

    Some(keys.written())
}

#[cfg(test)]
mod tests;
