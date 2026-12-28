use std::{
    collections::BTreeMap,
    mem,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_runtime::PrefabFiles;
use laurus_scene::{Registry, Scene};

use super::{
    own_files::{Drafted, Stands},
    what_is_at,
};
use crate::{
    error::{Error, Result},
    over_a_game::writes_text,
    versions::refuses_what_wants_a_lock,
};

pub type PrefabSides = BTreeMap<PathBuf, [Arc<Scene>; 2]>;

#[derive(Clone)]
struct Held {
    file: String,
    now: Arc<Scene>,
    saved: Arc<Scene>,
    on_disk: Option<u64>,
}

#[derive(Default)]
pub struct PrefabDrafts {
    held: BTreeMap<PathBuf, Held>,
}

pub struct Merged(BTreeMap<PathBuf, Held>);

fn read(path: &Path, prefabs: &PrefabFiles, registry: &Registry) -> Result<Scene> {
    prefabs
        .read_at(path, registry)
        .map_err(|source| Error::Runtime {
            source: Box::new(source),
        })
}

impl Held {
    fn is_changed(&self) -> bool {
        self.now != self.saved
    }

    fn was_written_elsewhere(&self, path: &Path) -> bool {
        let there = what_is_at(path);

        there.is_some() && there != self.on_disk
    }
}

impl Merged {
    pub fn paths(&self) -> Vec<PathBuf> {
        self.0.keys().cloned().collect()
    }

    pub fn says(&self) -> impl Iterator<Item = (&Path, &Arc<Scene>)> {
        self.0.iter().map(|(path, held)| (&**path, &held.now))
    }
}

impl PrefabDrafts {
    pub fn takes_in(
        &mut self,
        Stands { file, path }: &Stands,
        prefabs: &PrefabFiles,
        registry: &Registry,
    ) -> Result<()> {
        if self.held.contains_key(path) {
            return Ok(());
        }

        let on_disk = what_is_at(path);
        let saved = Arc::new(read(path, prefabs, registry)?);

        self.held.insert(
            path.clone(),
            Held {
                file: file.clone(),
                now: Arc::clone(&saved),
                saved,
                on_disk,
            },
        );

        Ok(())
    }

    pub fn reads_anew(
        &mut self,
        path: &Path,
        prefabs: &PrefabFiles,
        registry: &Registry,
    ) -> Result<Option<Arc<Scene>>> {
        let Some(held) = self.held.get_mut(path).filter(|held| !held.is_changed()) else {
            return Ok(None);
        };

        let says = Arc::new(read(path, prefabs, registry)?);

        held.now = Arc::clone(&says);
        held.saved = Arc::clone(&says);
        held.on_disk = what_is_at(path);

        Ok(Some(says))
    }

    pub fn left<'a>(
        &self,
        left: impl IntoIterator<Item = &'a Drafted<String>>,
        prefabs: &PrefabFiles,
        registry: &Registry,
    ) -> Result<Merged> {
        left.into_iter()
            .map(|Drafted { stands, says }| {
                let path = &stands.path;
                let now = Scene::read(says, registry).map_err(|source| Error::Runtime {
                    source: Box::new(laurus_runtime::Error::Scene {
                        path: path.clone(),
                        source,
                    }),
                })?;

                let left = Held {
                    file: stands.file.clone(),
                    now: Arc::new(now),
                    on_disk: what_is_at(path),
                    saved: Arc::new(read(path, prefabs, registry)?),
                };

                Ok((path.clone(), left))
            })
            .collect::<Result<_>>()
            .map(Merged)
    }

    pub fn takes_up(&mut self, left: &Merged) {
        for (path, left) in &left.0 {
            self.held.entry(path.clone()).or_insert_with(|| Held {
                now: Arc::clone(&left.saved),
                ..left.clone()
            });
        }
    }

    pub fn now(&self, path: &Path) -> Option<&Arc<Scene>> {
        self.held.get(path).map(|held| &held.now)
    }

    pub fn becomes(&mut self, path: &Path, says: &Arc<Scene>) -> Option<Arc<Scene>> {
        let held = self.held.get_mut(path)?;

        Some(mem::replace(&mut held.now, Arc::clone(says)))
    }

    pub fn is_changed(&self, path: &Path) -> bool {
        self.held.get(path).is_some_and(Held::is_changed)
    }

    pub fn changed_paths(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(path, _)| path.clone())
    }

    pub fn are_changed(&self) -> bool {
        self.held.values().any(Held::is_changed)
    }

    pub fn changed_since(&self, before: BTreeMap<PathBuf, Arc<Scene>>) -> PrefabSides {
        before
            .into_iter()
            .filter_map(|(path, before)| {
                let now = Arc::clone(self.now(&path).filter(|now| **now != before)?);

                Some((path, [before, now]))
            })
            .collect()
    }

    pub fn changed(&self, registry: &Registry) -> Vec<Drafted<String>> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(path, held)| Drafted {
                stands: Stands {
                    file: held.file.clone(),
                    path: path.clone(),
                },
                says: held.now.written(registry),
            })
            .collect()
    }

    pub fn were_written_elsewhere(&self) -> bool {
        self.held
            .iter()
            .any(|(path, held)| held.was_written_elsewhere(path))
    }

    pub fn merged_with_what_was_written_elsewhere(
        &self,
        prefabs: &PrefabFiles,
        registry: &Registry,
    ) -> Result<Merged> {
        self.held
            .iter()
            .filter(|(path, held)| held.was_written_elsewhere(path))
            .map(|(path, held)| {
                let on_disk = what_is_at(path);
                let theirs = Arc::new(read(path, prefabs, registry)?);

                let now = if held.is_changed() {
                    let merged = Scene::clone(&held.now).rewritten(&held.saved, &theirs);

                    Arc::new(merged.scene)
                } else {
                    Arc::clone(&theirs)
                };

                let merged = Held {
                    file: held.file.clone(),
                    now,
                    saved: theirs,
                    on_disk,
                };

                Ok((path.clone(), merged))
            })
            .collect::<Result<_>>()
            .map(Merged)
    }

    pub fn holds_what_was_merged(&mut self, merged: &Merged) {
        for (path, merged) in &merged.0 {
            if let Some(held) = self.held.get_mut(path) {
                held.saved = Arc::clone(&merged.saved);
                held.on_disk = merged.on_disk;
            }
        }
    }

    pub fn may_be_written(&self) -> Result<()> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .try_for_each(|(path, _)| refuses_what_wants_a_lock(path))
    }

    pub fn write(&mut self, registry: &Registry) -> Result<Vec<PathBuf>> {
        let mut written = Vec::new();

        for (path, held) in &mut self.held {
            if !held.is_changed() {
                continue;
            }

            if held.was_written_elsewhere(path) {
                return Err(Error::PrefabOfSomebodyElse { path: path.clone() });
            }

            writes_text(path, &held.now.written(registry), |source| Error::Prefab {
                path: path.clone(),
                source,
            })?;

            held.saved = Arc::clone(&held.now);
            held.on_disk = what_is_at(path);
            written.push(path.clone());
        }

        Ok(written)
    }
}
