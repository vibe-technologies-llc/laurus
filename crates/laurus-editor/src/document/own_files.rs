use std::{
    collections::{BTreeMap, BTreeSet},
    io, mem,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use laurus_asset::{Figure, Rules, files, write_whole};
use laurus_scene::{CastFile, EffectFile, MaterialFile, SharedFile, StoryFile};

use super::what_is_at;
use crate::error::{Error, Result};

const MOST_BYTES: u64 = 4 << 20;
const LOOKS_EVERY: Duration = Duration::from_millis(500);

pub trait OwnFile: Clone + Default + PartialEq {
    fn read(path: &Path) -> Result<Self>;

    fn writes(&self, path: &Path) -> Result<()>;

    #[must_use]
    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self;

    fn is_of_somebody_else(path: &Path) -> Error;
}

pub type Sides<File> = [File; 2];
pub type Drafts<File> = Vec<(String, Option<File>)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stands {
    pub file: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drafted<File = MaterialFile> {
    pub stands: Stands,
    pub says: File,
}

struct Held<File> {
    path: PathBuf,
    now: File,
    saved: File,
    on_disk: Option<u64>,
    makes_no_sense: Option<u64>,
}

pub struct OwnFiles<File> {
    held: BTreeMap<String, Held<File>>,
    to_show: BTreeSet<String>,
    times_changed: u64,
    looked_at: Option<Instant>,
}

fn text_at(path: &Path) -> io::Result<String> {
    if files::bytes_of(path)? > MOST_BYTES {
        return Err(io::ErrorKind::FileTooLarge.into());
    }

    files::read_to_string(path)
}

impl OwnFile for MaterialFile {
    fn read(path: &Path) -> Result<Self> {
        let text = text_at(path).map_err(|source| Error::ReadingAMaterial {
            path: path.to_owned(),
            source,
        })?;

        Self::read(&text).map_err(|source| Error::NoMaterial {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::SavingAMaterial {
            path: path.to_owned(),
            source,
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::MaterialOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl OwnFile for EffectFile {
    fn read(path: &Path) -> Result<Self> {
        let text = text_at(path).map_err(|source| Error::ReadingAnEffect {
            path: path.to_owned(),
            source,
        })?;

        Self::read(&text).map_err(|source| Error::NoEffect {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::SavingAnEffect {
            path: path.to_owned(),
            source,
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::EffectOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl OwnFile for SharedFile {
    fn read(path: &Path) -> Result<Self> {
        let text = text_at(path).map_err(|source| Error::ReadingSharedValues {
            path: path.to_owned(),
            source,
        })?;

        Self::read(&text).map_err(|source| Error::NoSharedValues {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| {
            Error::SavingSharedValues {
                path: path.to_owned(),
                source,
            }
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::SharedValuesOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl OwnFile for StoryFile {
    fn read(path: &Path) -> Result<Self> {
        let text = text_at(path).map_err(|source| Error::ReadingAStory {
            path: path.to_owned(),
            source,
        })?;

        Self::read(&text).map_err(|source| Error::NoStory {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::SavingAStory {
            path: path.to_owned(),
            source,
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::StoryOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl OwnFile for CastFile {
    fn read(path: &Path) -> Result<Self> {
        let text = text_at(path).map_err(|source| Error::ReadingACast {
            path: path.to_owned(),
            source,
        })?;

        Self::read(&text).map_err(|source| Error::NoCast {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::SavingACast {
            path: path.to_owned(),
            source,
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::CastOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl OwnFile for Rules {
    fn read(path: &Path) -> Result<Self> {
        let text = text_at(path).map_err(|source| Error::ReadingRules {
            path: path.to_owned(),
            source,
        })?;

        Self::read(&text).map_err(|source| Error::NoRules {
            path: path.to_owned(),
            source: Box::new(source),
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        write_whole(path, &[self.written().as_bytes()]).map_err(|source| Error::SavingRules {
            path: path.to_owned(),
            source,
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::RulesOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl OwnFile for Figure {
    fn read(path: &Path) -> Result<Self> {
        Self::at(path).map_err(|source| Error::ReadingAFigure {
            path: path.to_owned(),
            source,
        })
    }

    fn writes(&self, path: &Path) -> Result<()> {
        self.keep(path).map_err(|source| Error::SavingAFigure {
            path: path.to_owned(),
            source,
        })
    }

    fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        self.taking_what_changed(before, theirs)
    }

    fn is_of_somebody_else(path: &Path) -> Error {
        Error::FigureOfSomebodyElse {
            path: path.to_owned(),
        }
    }
}

impl<File> Default for OwnFiles<File> {
    fn default() -> Self {
        Self {
            held: BTreeMap::new(),
            to_show: BTreeSet::new(),
            times_changed: 0,
            looked_at: None,
        }
    }
}

impl<File: OwnFile> Held<File> {
    fn is_changed(&self) -> bool {
        self.now != self.saved
    }

    fn with_what_was_written_elsewhere(&mut self) -> Result<Option<File>> {
        let on_disk = what_is_at(&self.path);

        if on_disk.is_none() || [self.on_disk, self.makes_no_sense].contains(&on_disk) {
            return Ok(None);
        }

        let theirs = File::read(&self.path).inspect_err(|_| self.makes_no_sense = on_disk)?;

        self.on_disk = on_disk;

        let becomes = self.now.taking_what_changed(&self.saved, &theirs);

        self.saved = theirs;

        Ok(Some(becomes))
    }
}

impl<File: OwnFile> OwnFiles<File> {
    pub const fn times_changed(&self) -> u64 {
        self.times_changed
    }

    pub fn now(&self, file: &str) -> Option<&File> {
        self.held.get(file).map(|held| &held.now)
    }

    pub fn stand(&self) -> impl Iterator<Item = Stands> + '_ {
        self.held.iter().map(|(file, held)| Stands {
            file: file.clone(),
            path: held.path.clone(),
        })
    }

    pub fn takes_in(&mut self, Stands { file, path }: &Stands) -> Result<()> {
        if self.held.contains_key(file) {
            return Ok(());
        }

        let saved = File::read(path)?;

        self.held.insert(
            file.clone(),
            Held {
                on_disk: what_is_at(path),
                path: path.clone(),
                now: saved.clone(),
                saved,
                makes_no_sense: None,
            },
        );

        Ok(())
    }

    pub fn takes_up(&mut self, left: &Drafted<File>) -> Result<()> {
        if left.stands.path.is_file() {
            return self.takes_in(&left.stands);
        }

        let Stands { file, path } = left.stands.clone();

        self.held.entry(file).or_insert_with(|| Held {
            path,
            now: File::default(),
            saved: File::default(),
            on_disk: None,
            makes_no_sense: None,
        });

        Ok(())
    }

    pub fn becomes(&mut self, file: &str, says: &File) -> Option<File> {
        let held = self.held.get_mut(file)?;

        self.times_changed += 1;
        self.to_show.insert(file.to_owned());

        Some(mem::replace(&mut held.now, says.clone()))
    }

    pub fn changed_since(&self, before: BTreeMap<String, File>) -> BTreeMap<String, Sides<File>> {
        before
            .into_iter()
            .filter_map(|(file, before)| {
                let now = self.now(&file).filter(|now| **now != before)?.clone();

                Some((file, [before, now]))
            })
            .collect()
    }

    pub fn are_called(&mut self, before: &Stands, anew: &Stands) {
        if let Some(mut held) = self.held.remove(&before.file) {
            held.path.clone_from(&anew.path);
            self.held.insert(anew.file.clone(), held);
            self.to_show
                .extend([before.file.clone(), anew.file.clone()]);
        }
    }

    pub fn take_what_is_drafted(&mut self) -> Drafts<File> {
        mem::take(&mut self.to_show)
            .into_iter()
            .map(|file| {
                let draft = self
                    .held
                    .get(&file)
                    .filter(|held| held.is_changed())
                    .map(|held| held.now.clone());

                (file, draft)
            })
            .collect()
    }

    pub fn drafts(&self) -> BTreeMap<String, File> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(file, held)| (file.clone(), held.now.clone()))
            .collect()
    }

    pub fn are_changed(&self) -> bool {
        self.held.values().any(Held::is_changed)
    }

    pub fn changed(&self) -> Vec<Drafted<File>> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(file, held)| Drafted {
                stands: Stands {
                    file: file.clone(),
                    path: held.path.clone(),
                },
                says: held.now.clone(),
            })
            .collect()
    }

    pub fn are_to_be_looked_at_again(&mut self) -> bool {
        let is_due = !self.held.is_empty()
            && self
                .looked_at
                .is_none_or(|looked_at| looked_at.elapsed() >= LOOKS_EVERY);

        if is_due {
            self.looked_at = Some(Instant::now());
        }

        is_due
    }

    pub fn with_what_was_written_elsewhere(&mut self) -> (Vec<(String, File)>, Result<()>) {
        let mut taken_up = Vec::new();
        let mut went = Ok(());

        for (file, held) in &mut self.held {
            match held.with_what_was_written_elsewhere() {
                Ok(None) => {}
                Ok(Some(becomes)) => taken_up.push((file.clone(), becomes)),
                Err(error) => went = Err(error),
            }
        }

        (taken_up, went)
    }

    pub fn write(&mut self) -> Result<()> {
        for (file, held) in &mut self.held {
            if !held.is_changed() {
                continue;
            }

            if what_is_at(&held.path).is_some_and(|there| Some(there) != held.on_disk) {
                return Err(File::is_of_somebody_else(&held.path));
            }

            held.now.writes(&held.path)?;
            held.saved.clone_from(&held.now);
            held.on_disk = what_is_at(&held.path);
            self.to_show.insert(file.clone());
        }

        Ok(())
    }
}
