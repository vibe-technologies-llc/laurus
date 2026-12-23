use std::{
    collections::{BTreeMap, BTreeSet},
    io, mem,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use laurus_asset::{files, write_whole};
use laurus_scene::MaterialFile;

use super::what_is_at;
use crate::error::{Error, Result};

const MOST_BYTES: u64 = 1 << 20;
const LOOKS_EVERY: Duration = Duration::from_millis(500);

pub type Sides = [MaterialFile; 2];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stands {
    pub file: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drafted {
    pub stands: Stands,
    pub material: MaterialFile,
}

struct Held {
    path: PathBuf,
    now: MaterialFile,
    saved: MaterialFile,
    on_disk: Option<u64>,
    makes_no_sense: Option<u64>,
}

#[derive(Default)]
pub struct Materials {
    held: BTreeMap<String, Held>,
    to_show: BTreeSet<String>,
    times_changed: u64,
    looked_at: Option<Instant>,
}

pub fn read(path: &Path) -> Result<MaterialFile> {
    let reading = |source| Error::ReadingAMaterial {
        path: path.to_owned(),
        source,
    };

    if files::bytes_of(path).map_err(reading)? > MOST_BYTES {
        return Err(reading(io::ErrorKind::FileTooLarge.into()));
    }

    MaterialFile::read(&files::read_to_string(path).map_err(reading)?).map_err(|source| {
        Error::NoMaterial {
            path: path.to_owned(),
            source: Box::new(source),
        }
    })
}

pub fn writes(path: &Path, material: &MaterialFile) -> Result<()> {
    write_whole(path, &[material.written().as_bytes()]).map_err(|source| Error::SavingAMaterial {
        path: path.to_owned(),
        source,
    })
}

impl Held {
    fn is_changed(&self) -> bool {
        self.now != self.saved
    }

    fn with_what_was_written_elsewhere(&mut self) -> Result<Option<MaterialFile>> {
        let on_disk = what_is_at(&self.path);

        if on_disk.is_none() || [self.on_disk, self.makes_no_sense].contains(&on_disk) {
            return Ok(None);
        }

        let theirs = read(&self.path).inspect_err(|_| self.makes_no_sense = on_disk)?;

        self.on_disk = on_disk;

        let becomes = self.now.taking_what_changed(&self.saved, &theirs);

        self.saved = theirs;

        Ok(Some(becomes))
    }
}

impl Materials {
    pub const fn times_changed(&self) -> u64 {
        self.times_changed
    }

    pub fn now(&self, file: &str) -> Option<&MaterialFile> {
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

        let saved = read(path)?;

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

    pub fn takes_up(&mut self, left: &Drafted) -> Result<()> {
        if left.stands.path.is_file() {
            return self.takes_in(&left.stands);
        }

        let Stands { file, path } = left.stands.clone();

        self.held.entry(file).or_insert_with(|| Held {
            path,
            now: MaterialFile::default(),
            saved: MaterialFile::default(),
            on_disk: None,
            makes_no_sense: None,
        });

        Ok(())
    }

    pub fn becomes(&mut self, file: &str, material: &MaterialFile) -> Option<MaterialFile> {
        let held = self.held.get_mut(file)?;

        self.times_changed += 1;
        self.to_show.insert(file.to_owned());

        Some(mem::replace(&mut held.now, material.clone()))
    }

    pub fn changed_since(&self, before: BTreeMap<String, MaterialFile>) -> BTreeMap<String, Sides> {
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

    pub fn take_what_is_drafted(&mut self) -> Vec<(String, Option<MaterialFile>)> {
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

    pub fn drafts(&self) -> BTreeMap<String, MaterialFile> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(file, held)| (file.clone(), held.now.clone()))
            .collect()
    }

    pub fn are_changed(&self) -> bool {
        self.held.values().any(Held::is_changed)
    }

    pub fn changed(&self) -> Vec<Drafted> {
        self.held
            .iter()
            .filter(|(_, held)| held.is_changed())
            .map(|(file, held)| Drafted {
                stands: Stands {
                    file: file.clone(),
                    path: held.path.clone(),
                },
                material: held.now.clone(),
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

    pub fn with_what_was_written_elsewhere(&mut self) -> (Vec<(String, MaterialFile)>, Result<()>) {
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
                return Err(Error::MaterialOfSomebodyElse {
                    path: held.path.clone(),
                });
            }

            writes(&held.path, &held.now)?;
            held.saved.clone_from(&held.now);
            held.on_disk = what_is_at(&held.path);
            self.to_show.insert(file.clone());
        }

        Ok(())
    }
}
