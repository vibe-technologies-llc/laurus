use std::{
    collections::{BTreeMap, BTreeSet},
    fs, mem,
    path::{Path, PathBuf},
    sync::Arc,
    thread::{Builder, JoinHandle},
    time::SystemTime,
};

use laurus_asset::{Heights, write_whole};
use laurus_core::span;

use crate::error::{Error, Result};

const WRITER: &str = "laurus-pictures";

pub type Sides = [Arc<Heights>; 2];

pub type Writer = Arc<dyn Fn(&Path, &Heights) -> laurus_asset::Result<()> + Send + Sync>;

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

struct Job {
    file: String,
    path: PathBuf,
    heights: Arc<Heights>,
}

struct Written {
    file: String,
    heights: Arc<Heights>,
    stamp: Option<Stamp>,
}

struct Outcome {
    written: Vec<Written>,
    failed: Option<Error>,
}

struct Round {
    files: BTreeSet<String>,
    thread: JoinHandle<Outcome>,
}

pub struct Pictures {
    held: BTreeMap<String, Picture>,
    to_show: BTreeSet<String>,
    times_drawn: u64,
    round: Option<Round>,
    writer: Writer,
}

fn written_whole(path: &Path, heights: &Heights) -> laurus_asset::Result<()> {
    write_whole(path, &[&heights.as_png()])
}

fn writes(writer: &Writer, jobs: Vec<Job>) -> Outcome {
    let mut written = Vec::new();

    for Job {
        file,
        path,
        heights,
    } in jobs
    {
        if let Err(source) = writer(&path, &heights) {
            return Outcome {
                written,
                failed: Some(Error::SavingAPicture { path, source }),
            };
        }

        let stamp = Stamp::of(&path);

        written.push(Written {
            file,
            heights,
            stamp,
        });
    }

    Outcome {
        written,
        failed: None,
    }
}

impl Default for Pictures {
    fn default() -> Self {
        Self {
            held: BTreeMap::new(),
            to_show: BTreeSet::new(),
            times_drawn: 0,
            round: None,
            writer: Arc::new(written_whole),
        }
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        if let Some(round) = self.round.take() {
            round.thread.join().ok();
        }
    }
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

    #[cfg(test)]
    pub fn writes_with(&mut self, writer: Writer) {
        self.writer = writer;
    }

    pub fn is_writing(&self) -> bool {
        self.round.is_some()
    }

    fn is_being_written(&self, file: &str) -> bool {
        self.round
            .as_ref()
            .is_some_and(|round| round.files.contains(file))
    }

    pub fn written_elsewhere(&self, is_named: impl Fn(&str) -> bool) -> Vec<String> {
        self.held
            .iter()
            .filter(|(file, picture)| {
                !self.is_being_written(file)
                    && picture.is_written_elsewhere()
                    && picture.is_to_be_written(|| is_named(file))
            })
            .map(|(file, _)| file.clone())
            .collect()
    }

    pub fn with_what_was_written_elsewhere(&mut self, file: &str) -> Result<Option<Arc<Heights>>> {
        if self.is_being_written(file) {
            return Ok(None);
        }

        self.held
            .get_mut(file)
            .map_or(Ok(None), Picture::with_what_was_written_elsewhere)
    }

    pub fn begins_writing(&mut self, is_named: impl Fn(&str) -> bool) -> Result<bool> {
        if self.round.is_some() {
            return Ok(true);
        }

        let jobs: Vec<Job> = self
            .held
            .iter()
            .filter(|(file, picture)| picture.is_to_be_written(|| is_named(file)))
            .map(|(file, picture)| Job {
                file: file.clone(),
                path: picture.path.clone(),
                heights: Arc::clone(&picture.now),
            })
            .collect();

        if jobs.is_empty() {
            return Ok(false);
        }

        let files = jobs.iter().map(|job| job.file.clone()).collect();
        let writer = Arc::clone(&self.writer);
        let thread = Builder::new()
            .name(WRITER.to_owned())
            .spawn(move || {
                let _writing = span("write pictures drawn in");

                writes(&writer, jobs)
            })
            .map_err(|source| Error::PicturesNotStartedWriting { source })?;

        self.round = Some(Round { files, thread });

        Ok(true)
    }

    pub fn finishes_writing(&mut self) -> Option<Result<()>> {
        let round = self.round.take_if(|round| round.thread.is_finished())?;

        Some(self.puts_down(round))
    }

    fn puts_down(&mut self, round: Round) -> Result<()> {
        let Outcome { written, failed } = round
            .thread
            .join()
            .map_err(|_| Error::PictureWriterStopped)?;

        for Written {
            file,
            heights,
            stamp,
        } in written
        {
            if let Some(picture) = self.held.get_mut(&file) {
                picture.saved = Some(heights);
                picture.on_disk = stamp;
                picture.written_here = stamp;
            }
        }

        failed.map_or(Ok(()), Err)
    }
}
