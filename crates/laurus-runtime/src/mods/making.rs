use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{self, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use laurus_asset::{
    files::{self, Beneath, Lies},
    write_whole,
};
use laurus_scene::{
    Altered, Alters, Manifest, Modifies, Registry, altered_by, named_as_changes_to,
};
use parking_lot::Mutex;

use super::{
    Named, Note,
    fits::{GameIs, LeftOut, unfit},
    found::{Found, WhatLies},
    reckoned::{self, MOST_BYTES_CHANGED, altered_in, alters_in},
};
use crate::{
    error::{Error, Result},
    export::{ADDED, GAME, program_of, words_of},
    packs::{MANIFEST, manifest_of},
    project::{self, Opened},
    saves::game_named,
    stage::Folders,
};

const FIRST_RELEASE: &str = "1.0";

static MADE_OVER: Mutex<BTreeMap<PathBuf, Arc<Over>>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug, PartialEq)]
pub struct GameToMod {
    pub root: PathBuf,
    pub project: Opened,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptAs {
    AWhole,
    AWholeSinceNoChangesSayIt,
    Changes,
    TheGameHasIt,
}

type Stamps = BTreeMap<String, (Option<SystemTime>, u64)>;

struct Over {
    folder: PathBuf,
    root: PathBuf,
    registry: Registry,
    told: Mutex<Told>,
}

#[derive(Default)]
struct Told {
    stamps: Stamps,
    notes: Vec<Note>,
}

fn whole(path: &Path) -> PathBuf {
    fs::canonicalize(path)
        .or_else(|_| path::absolute(path))
        .unwrap_or_else(|_| path.to_owned())
}

fn nearest_there(path: &Path) -> PathBuf {
    path::absolute(path)
        .ok()
        .and_then(|path| {
            path.ancestors()
                .find(|above| above.exists())
                .map(Path::to_owned)
        })
        .unwrap_or_else(|| path.to_owned())
}

fn is_empty_or_absent(folder: &Path) -> Result<()> {
    if folder.is_file() {
        return Err(Error::AlreadyThere {
            path: folder.to_owned(),
        });
    }

    match fs::read_dir(folder) {
        Ok(mut entries) => match entries.next() {
            None => Ok(()),
            Some(Ok(entry)) => Err(Error::AlreadyThere { path: entry.path() }),
            Some(Err(source)) => Err(Error::ReadingAFolder {
                path: folder.to_owned(),
                source,
            }),
        },

        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Error::ReadingAFolder {
            path: folder.to_owned(),
            source,
        }),
    }
}

impl GameToMod {
    pub fn in_folder(folder: &Path) -> Result<Self> {
        let root = if folder.file_name().is_some_and(|name| name == GAME) {
            folder.to_owned()
        } else {
            folder.join(GAME)
        };

        if !root.is_file() {
            return Err(Error::NoExportedGame {
                path: folder.to_owned(),
            });
        }

        Self::opened(root)
    }

    pub fn at(folder: &Path) -> Result<Self> {
        let packed = folder.join(GAME);
        let root = if packed.is_file() {
            packed
        } else {
            folder.to_owned()
        };

        Self::opened(root)
    }

    fn opened(root: PathBuf) -> Result<Self> {
        let root = whole(&root);
        let project = Opened::at(&root)?;

        if !project.project.takes_mods {
            return Err(Error::TakesNoMods {
                game: project.project.name,
            });
        }

        Ok(Self { root, project })
    }

    pub fn name(&self) -> &str {
        &self.project.project.name
    }

    pub fn folder(&self) -> &Path {
        if self.root.is_dir() {
            &self.root
        } else {
            self.root.parent().unwrap_or(&self.root)
        }
    }

    fn is(&self) -> GameIs {
        GameIs {
            key: words_of(self.name()),
            release: self.project.project.release.clone(),
        }
    }

    fn what_lies(&self, folders: &Folders) -> WhatLies {
        let named = game_named(&self.root.join(project::FILE), Some(&self.project));

        WhatLies::of(&self.root.with_file_name(ADDED), &folders.mods_of(&named))
    }

    pub fn program(&self) -> PathBuf {
        self.folder().join(program_of(self.name()))
    }

    pub fn holds(&self, folder: &Path) -> bool {
        whole(&nearest_there(folder)).starts_with(whole(self.folder()))
    }

    pub fn begins_a_mod(&self, folder: &Path, name: &str) -> Result<()> {
        if self.holds(folder) {
            return Err(Error::WithinTheGame {
                path: folder.to_owned(),
            });
        }

        is_empty_or_absent(folder)?;

        let mut modifies = Modifies::default();

        self.name().clone_into(&mut modifies.game);
        modifies
            .from_release
            .clone_from(&self.project.project.release);

        let mut manifest = Manifest::default();

        name.trim().clone_into(&mut manifest.name);
        manifest.release = Some(FIRST_RELEASE.to_owned());
        manifest.modifies = Some(modifies);

        let path = folder.join(MANIFEST);
        let text = manifest.written();

        if words_of(&manifest.name).is_empty() {
            return Err(Error::NoNameForAPack {
                folder: folder.to_owned(),
            });
        }

        Manifest::read(&text).map_err(|source| Error::Manifest {
            path: path.clone(),
            source,
        })?;
        write_whole(&path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
    }

    pub fn is_laid_beneath(
        &self,
        folder: &Path,
        folders: &Folders,
        registry: &Registry,
    ) -> Result<Vec<LeftOut>> {
        let folder = path::absolute(folder).map_err(|source| Error::ReadingAFolder {
            path: folder.to_owned(),
            source,
        })?;

        if self.holds(&folder) {
            return Err(Error::WithinTheGame { path: folder });
        }

        let modifies = manifest_of(&folder)?
            .modifies
            .ok_or_else(|| Error::ModifiesNoGame {
                path: folder.join(MANIFEST),
            })?;
        let WhatLies { additions, mods } = self.what_lies(folders);

        let (needed, lacking) = needed_by(&modifies.needs, mods);

        let unfit = unfit(Some(&modifies), &self.is());
        let needed: Vec<(Named, PathBuf)> = needed
            .into_iter()
            .map(|found| (found.named, found.pack))
            .collect();

        for played in reckoned::laid(&self.root, &additions, needed, registry) {
            for note in &played.notes {
                tracing::debug!(named = %played.named, %note, "a mod another needs is not all as it was meant");
            }
        }

        let over = Arc::new(Over {
            folder: folder.clone(),
            root: self.root.clone(),
            registry: registry.clone(),
            told: Mutex::default(),
        });

        over.lays_what_it_changes();
        MADE_OVER.lock().insert(folder, over);

        Ok(unfit
            .into_iter()
            .chain(lacking.into_iter().map(|needs| LeftOut::Lacks { needs }))
            .collect())
    }
}

pub(super) fn needed_by(needs: &[String], mods: Vec<Found>) -> (Vec<Found>, Vec<String>) {
    let mut there: BTreeMap<String, Found> =
        mods.into_iter().map(|one| (one.key.clone(), one)).collect();
    let mut wanted: Vec<String> = needs.to_vec();
    let mut met = BTreeSet::new();
    let mut found = Vec::new();
    let mut lacking = Vec::new();

    while let Some(name) = wanted.pop() {
        let key = words_of(&name);

        if !met.insert(key.clone()) {
            continue;
        }

        match there.remove(&key) {
            Some(one) => {
                wanted.extend(
                    one.modifies
                        .iter()
                        .flat_map(|modifies| modifies.needs.clone()),
                );
                found.push(one);
            }

            None => lacking.push(name),
        }
    }

    found.reverse();

    (found, lacking)
}

pub fn is_a_mods_folder(folder: &Path) -> bool {
    !folder.join(project::FILE).is_file()
        && folder.join(MANIFEST).is_file()
        && manifest_of(folder).is_ok_and(|manifest| manifest.modifies.is_some())
}

pub fn is_made_over_a_game(path: &Path) -> bool {
    files::folder_over_another(path).is_some()
}

pub fn may_be_changed_over_a_game(path: &Path) -> bool {
    over_around(path)
        .and_then(|over| over.name_of(path))
        .is_some_and(|name| {
            named_as_changes_to(&name).is_some() && Note::of_what_is_not_let_in(&name).is_none()
        })
}

pub fn game_beneath(path: &Path) -> Option<PathBuf> {
    files::what_lies_beneath(path)
}

fn over_around(path: &Path) -> Option<Arc<Over>> {
    let folder = files::folder_over_another(path)?;

    MADE_OVER.lock().get(&folder).cloned()
}

pub fn lets_go_of_the_game(folder: &Path) {
    let Ok(folder) = path::absolute(folder) else {
        return;
    };

    files::lay_beneath(&folder, None);
    MADE_OVER.lock().remove(&folder);
}

pub fn notes_of_the_mod(path: &Path) -> Vec<Note> {
    over_around(path).map_or_else(Vec::new, |over| over.told.lock().notes.clone())
}

pub fn looks_again_at_what_it_changes(path: &Path) -> bool {
    let Some(over) = over_around(path) else {
        return false;
    };

    if over.stamps() == over.told.lock().stamps {
        return false;
    }

    over.lays_what_it_changes();

    true
}

pub fn saved_over_a_game(path: &Path, text: &str) -> Option<Result<KeptAs>> {
    over_around(path).map(|over| over.saves(path, text))
}

pub fn holds_whole(path: &Path) -> Option<Result<()>> {
    over_around(path).map(|over| over.holds_whole(path))
}

impl Over {
    fn stamps(&self) -> Stamps {
        files::names_of_its_own(&self.folder)
            .into_iter()
            .filter(|name| altered_by(name).is_some())
            .filter_map(|name| {
                let about = fs::metadata(self.folder.join(&name)).ok()?;

                Some((name, (about.modified().ok(), about.len())))
            })
            .collect()
    }

    fn lays_what_it_changes(&self) {
        let stamps = self.stamps();
        let mut made = BTreeMap::new();
        let mut made_from = BTreeMap::new();
        let mut notes = Vec::new();

        for changes in stamps.keys() {
            let Some(file) = altered_by(changes) else {
                continue;
            };

            match altered_in(
                &self.folder,
                &self.root,
                (changes.as_str(), file.as_str()),
                &self.registry,
            ) {
                Ok((altered, met)) => {
                    made.insert(file.clone(), altered.written().into_bytes());
                    made_from.insert(file.clone(), self.folder.join(changes));
                    notes.extend(met.into_iter().map(|met| Note::Met {
                        file: file.clone(),
                        met,
                    }));
                }

                Err(note) => notes.push(note),
            }
        }

        files::lay_beneath(
            &self.folder,
            Some(Beneath {
                root: self.root.clone(),
                never_its_own: BTreeSet::from([project::FILE.to_owned()]),
                made: Arc::new(made),
                made_from,
            }),
        );
        *self.told.lock() = Told { stamps, notes };
    }

    fn name_of(&self, path: &Path) -> Option<String> {
        path::absolute(path)
            .ok()?
            .strip_prefix(&self.folder)
            .ok()
            .and_then(laurus_core::name_within)
    }

    fn saves(&self, path: &Path, text: &str) -> Result<KeptAs> {
        let absolute = path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let name = self.name_of(path).ok_or_else(|| Error::OutsideItsFolders {
            path: path.to_owned(),
        })?;

        if let Some(note) = Note::of_what_is_not_let_in(&name) {
            return Err(Error::NotLetIntoAMod { file: name, note });
        }

        let kept = self.is_kept(&absolute, &name, text)?;

        if kept == KeptAs::AWholeSinceNoChangesSayIt {
            tracing::warn!(
                file = name,
                "changes have no words for what was done, so the mod holds the whole file"
            );
        }

        self.lays_what_it_changes();

        Ok(kept)
    }

    fn holds_whole(&self, path: &Path) -> Result<()> {
        let name = self.name_of(path).ok_or_else(|| Error::OutsideItsFolders {
            path: path.to_owned(),
        })?;

        if let Some(note) = Note::of_what_is_not_let_in(&name) {
            return Err(Error::NotLetIntoAMod { file: name, note });
        }

        if files::lies(path).is_none_or(|lies| lies == Lies::InTheFolder) {
            return Ok(());
        }

        let bytes = files::read(path).map_err(|source| Error::CopyingOutOfTheGame {
            path: path.to_owned(),
            source,
        })?;

        write_whole(path, &[&bytes]).map_err(|source| Error::Asset { source })?;

        if let Some(changes) = named_as_changes_to(&name) {
            is_removed(&self.folder.join(changes))?;
        }

        self.lays_what_it_changes();

        Ok(())
    }

    fn is_kept(&self, path: &Path, name: &str, text: &str) -> Result<KeptAs> {
        let changes = named_as_changes_to(name).map(|changes| self.folder.join(changes));
        let written = |path: &Path, text: &str| {
            write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
        };

        let whole_instead = |kept| {
            written(path, text)?;
            changes.as_deref().map_or(Ok(()), is_removed)?;

            Ok(kept)
        };

        let beneath = files::path_beneath(path).filter(|_| !path.is_file());
        let (Some(beneath), Some(changes)) = (beneath, changes.as_deref()) else {
            return whole_instead(KeptAs::AWhole);
        };

        let Some(base) = files::bytes_of(&beneath)
            .ok()
            .filter(|bytes| *bytes <= MOST_BYTES_CHANGED)
            .and_then(|_| files::read_to_string(&beneath).ok())
        else {
            return whole_instead(KeptAs::AWholeSinceNoChangesSayIt);
        };

        let earlier = if changes.is_file() {
            Some(alters_in(changes)?)
        } else {
            None
        };

        if let (Some(earlier), Ok(altered)) = (&earlier, Altered::read(&base, &self.registry))
            && !earlier.is_of_the_version_of(&altered)
        {
            return Err(Error::ChangesOfAnotherVersion {
                path: changes.to_owned(),
            });
        }

        let Ok(Some(alters)) = Alters::leading(&base, text, earlier.as_ref(), &self.registry)
        else {
            return whole_instead(KeptAs::AWholeSinceNoChangesSayIt);
        };

        if alters.says_nothing() {
            is_removed(changes)?;

            return Ok(KeptAs::TheGameHasIt);
        }

        if earlier.as_ref() != Some(&alters) {
            written(changes, &alters.written())?;
        }

        Ok(KeptAs::Changes)
    }
}

fn is_removed(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::TakingChangesBack {
            path: path.to_owned(),
            source,
        }),

        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
