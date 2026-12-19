use std::{
    collections::{BTreeMap, BTreeSet},
    fs, mem,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use laurus_asset::{Heights, write_whole};

use crate::error::{Error, Result};

pub type Sides = [Arc<Heights>; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    bytes: u64,
    written: Option<SystemTime>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub file: String,
    pub path: PathBuf,
    pub heights: Arc<Heights>,
}

struct Picture {
    path: PathBuf,
    now: Arc<Heights>,
    saved: Option<Arc<Heights>>,
    on_disk: Option<Stamp>,
    written_here: Option<Stamp>,
}

#[derive(Default)]
pub struct Pictures {
    held: BTreeMap<String, Picture>,
    to_show: BTreeSet<String>,
    times_drawn: u64,
}

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        fs::metadata(path).ok().map(|about| Self {
            bytes: about.len(),
            written: about.modified().ok(),
        })
    }
}

fn read(path: &Path) -> Result<Arc<Heights>> {
    Heights::read(path)
        .map(Arc::new)
        .map_err(|source| Error::ReadingAPicture {
            path: path.to_owned(),
            source,
        })
}

impl Picture {
    fn is_changed(&self) -> bool {
        self.saved
            .as_ref()
            .is_none_or(|saved| !Arc::ptr_eq(saved, &self.now))
    }

    fn is_to_be_written(&self, is_named: impl FnOnce() -> bool) -> bool {
        self.is_changed() && (self.saved.is_some() || is_named())
    }

    fn with_what_was_written_elsewhere(&mut self) -> Result<Option<Arc<Heights>>> {
        let on_disk = Stamp::of(&self.path);

        if on_disk.is_none() || on_disk == self.on_disk && on_disk == self.written_here {
            return Ok(None);
        }

        let Some(before) = &self.saved else {
            return Err(Error::PictureOfSomebodyElse {
                path: self.path.clone(),
            });
        };
        let theirs = read(&self.path)?;

        self.on_disk = on_disk;

        if theirs.differs_in(before).is_none() {
            return Ok(None);
        }

        let becomes = if self.is_changed() {
            Arc::new(self.now.taking_what_changed(before, &theirs))
        } else {
            Arc::clone(&theirs)
        };

        self.saved = Some(theirs);

        Ok(Some(becomes))
    }

    fn is_written_elsewhere(&self) -> bool {
        Stamp::of(&self.path).is_some_and(|on_disk| Some(on_disk) != self.on_disk)
    }

    fn saves(&mut self) -> Result<()> {
        write_whole(&self.path, &[&self.now.as_png()]).map_err(|source| Error::SavingAPicture {
            path: self.path.clone(),
            source,
        })?;

        self.saved = Some(Arc::clone(&self.now));
        self.on_disk = Stamp::of(&self.path);
        self.written_here = self.on_disk;

        Ok(())
    }
}

impl Pictures {
    pub const fn times_drawn(&self) -> u64 {
        self.times_drawn
    }

    pub fn holds(&self, file: &str) -> bool {
        self.held.contains_key(file)
    }

    pub fn now(&self, file: &str) -> Option<&Arc<Heights>> {
        self.held.get(file).map(|picture| &picture.now)
    }

    pub fn path_of(&self, file: &str) -> Option<&Path> {
        self.held.get(file).map(|picture| picture.path.as_path())
    }

    pub fn takes_in(&mut self, file: &str, path: &Path, heights: Arc<Heights>) {
        self.held.insert(
            file.to_owned(),
            Picture {
                path: path.to_owned(),
                saved: Some(Arc::clone(&heights)),
                now: heights,
                on_disk: Stamp::of(path),
                written_here: None,
            },
        );
    }

    pub fn begins(&mut self, file: &str, path: &Path, heights: Arc<Heights>) {
        self.held.insert(
            file.to_owned(),
            Picture {
                path: path.to_owned(),
                now: heights,
                saved: None,
                on_disk: None,
                written_here: None,
            },
        );
    }

    pub fn takes_up(&mut self, left: &Drawn) -> Result<()> {
        if self.holds(&left.file) {
            return Ok(());
        }

        if left.path.is_file() {
            let heights = read(&left.path)?;

            self.takes_in(&left.file, &left.path, heights);
        } else {
            self.begins(&left.file, &left.path, Arc::clone(&left.heights));
        }

        Ok(())
    }

    pub fn becomes(&mut self, file: &str, heights: &Arc<Heights>) -> Option<Arc<Heights>> {
        let picture = self.held.get_mut(file)?;

        self.times_drawn += 1;
        self.to_show.insert(file.to_owned());

        Some(mem::replace(&mut picture.now, Arc::clone(heights)))
    }

    pub fn changed_since(
        &mut self,
        before: BTreeMap<String, Arc<Heights>>,
    ) -> BTreeMap<String, Sides> {
        before
            .into_iter()
            .filter_map(|(file, before)| {
                let picture = self.held.get_mut(&file)?;

                if picture.now.differs_in(&before).is_none() {
                    picture.now = before;

                    return None;
                }

                Some((file, [before, Arc::clone(&picture.now)]))
            })
            .collect()
    }

    pub fn take_what_was_drawn(&mut self) -> Vec<(String, Arc<Heights>)> {
        mem::take(&mut self.to_show)
            .into_iter()
            .filter_map(|file| {
                let now = Arc::clone(self.now(&file)?);

                Some((file, now))
            })
            .collect()
    }

    pub fn forgets_all_but(&mut self, is_wanted: impl Fn(&str) -> bool) {
        self.held
            .retain(|file, picture| picture.saved.is_some() || is_wanted(file));
    }

    pub fn are_changed_from_what_is_written(&self) -> bool {
        self.held
            .values()
            .any(|picture| picture.saved.is_some() && picture.is_changed())
    }

    pub fn changed(&self, is_named: impl Fn(&str) -> bool) -> Vec<Drawn> {
        self.held
            .iter()
            .filter(|(file, picture)| picture.is_to_be_written(|| is_named(file)))
            .map(|(file, picture)| Drawn {
                file: file.clone(),
                path: picture.path.clone(),
                heights: Arc::clone(&picture.now),
            })
            .collect()
    }

    pub fn written_elsewhere(&self, is_named: impl Fn(&str) -> bool) -> Vec<String> {
        self.held
            .iter()
            .filter(|(file, picture)| {
                picture.is_written_elsewhere() && picture.is_to_be_written(|| is_named(file))
            })
            .map(|(file, _)| file.clone())
            .collect()
    }

    pub fn with_what_was_written_elsewhere(&mut self, file: &str) -> Result<Option<Arc<Heights>>> {
        self.held
            .get_mut(file)
            .map_or(Ok(None), Picture::with_what_was_written_elsewhere)
    }

    pub fn save(&mut self, is_named: impl Fn(&str) -> bool) -> Result<()> {
        for (file, picture) in &mut self.held {
            if picture.is_to_be_written(|| is_named(file)) {
                picture.saves()?;
            }
        }

        Ok(())
    }
}
