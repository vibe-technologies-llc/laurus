use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread::Builder,
    time::{Duration, SystemTime},
};

use laurus_asset::files;
use laurus_script::{DEFINITIONS, faults_of};

use crate::{bench::Bench, files::Kind, scripts::tab::MOST_BYTES};

const LOOKS_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub line: usize,
    pub says: String,
}

pub type Wrongs = BTreeMap<PathBuf, Unreadable>;

#[derive(Default)]
pub struct Elsewhere {
    thread: Option<Reading>,
    asked_at: Option<u64>,
    wrong: Wrongs,
}

struct Reading {
    asks: Sender<Vec<PathBuf>>,
    told: Receiver<Wrongs>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    at: Option<SystemTime>,
    length: u64,
}

struct Read {
    stamp: Stamp,
    wrong: Option<Unreadable>,
}

fn stamp_of(path: &PathBuf) -> Option<Stamp> {
    let about = std::fs::metadata(path).ok()?;

    about.is_file().then(|| Stamp {
        at: about.modified().ok(),
        length: about.len(),
    })
}

fn what_is_wrong_in(path: &Path, stamp: Stamp) -> Option<Unreadable> {
    let is_for_an_editor_to_read = path.file_name().is_some_and(|name| name == DEFINITIONS);

    if is_for_an_editor_to_read || stamp.length > MOST_BYTES {
        return None;
    }

    let text = files::read_to_string(path).ok()?;

    faults_of(&text).into_iter().next().map(|fault| Unreadable {
        line: fault.at.line,
        says: fault.wrong.to_string(),
    })
}

fn reads(asked: &Receiver<Vec<PathBuf>>, tells: &Sender<Wrongs>) {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut read: BTreeMap<PathBuf, Read> = BTreeMap::new();
    let mut told = Wrongs::new();

    loop {
        match asked.recv_timeout(LOOKS_EVERY) {
            Ok(anew) => paths = anew,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }

        read.retain(|path, _| paths.contains(path));

        for path in &paths {
            let Some(stamp) = stamp_of(path) else {
                read.remove(path);

                continue;
            };

            if read.get(path).is_none_or(|read| read.stamp != stamp) {
                let wrong = what_is_wrong_in(path, stamp);

                read.insert(path.clone(), Read { stamp, wrong });
            }
        }

        let wrong: Wrongs = read
            .iter()
            .filter_map(|(path, read)| Some((path.clone(), read.wrong.clone()?)))
            .collect();

        if wrong != told {
            told = wrong.clone();

            if tells.send(wrong).is_err() {
                return;
            }
        }
    }
}

impl Reading {
    fn start() -> Option<Self> {
        let (asks, asked) = channel();
        let (tells, told) = channel();

        Builder::new()
            .name("scripts-elsewhere".to_owned())
            .spawn(move || reads(&asked, &tells))
            .inspect_err(|error| {
                tracing::warn!(
                    error = error as &dyn std::error::Error,
                    "scripts that are not open are not read"
                );
            })
            .ok()?;

        Some(Self { asks, told })
    }
}

impl Elsewhere {
    pub fn of(&self, path: &std::path::Path) -> Option<&Unreadable> {
        self.wrong.get(path)
    }

    pub fn all(&self) -> impl Iterator<Item = (&PathBuf, &Unreadable)> {
        self.wrong.iter()
    }

    fn follows(&mut self, revision: u64, paths: impl FnOnce() -> Vec<PathBuf>) {
        if self.asked_at != Some(revision) {
            if self.thread.is_none() {
                self.thread = Reading::start();
            }

            if let Some(reading) = &self.thread {
                let _ = reading.asks.send(paths());
            }

            self.asked_at = Some(revision);
        }

        if let Some(reading) = &self.thread {
            while let Ok(wrong) = reading.told.try_recv() {
                self.wrong = wrong;
            }
        }
    }
}

impl Bench {
    pub fn follows_scripts_elsewhere(&mut self) {
        let revision = self.files.revision();
        let shelves = self.shelves().ok();
        let files = &self.files;

        self.scripts.elsewhere.follows(revision, || {
            files
                .of(Kind::Script)
                .filter_map(|found| match &shelves {
                    Some(shelves) => shelves.path_of(&found.file),
                    None => files.path_of(found),
                })
                .filter(|path| laurus_asset::files::pack_around(path).is_none())
                .map(|path| crate::scripts::whole(&path))
                .collect()
        });
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use laurus_fuzz::Scratch;
    use laurus_script::DEFINITIONS;

    use super::{stamp_of, what_is_wrong_in};

    #[test]
    fn the_definitions_written_for_a_code_editor_are_not_read_as_a_script() {
        let scratch = Scratch::named("laurus-editor-elsewhere");
        let [definitions, script] = [DEFINITIONS, "cart.rhai"].map(|name| scratch.path(name));

        for path in [&definitions, &script] {
            fs::write(path, "module builtin;\n").expect("a file");
        }

        let wrong = [&definitions, &script]
            .map(|path| what_is_wrong_in(path, stamp_of(path).expect("a stamp")).is_some());

        assert_eq!(wrong, [false, true]);
    }
}
