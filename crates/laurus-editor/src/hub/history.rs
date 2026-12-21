use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread::Builder,
};

use laurus_git::{Commit, Head, Repository, Tracking};
use tracing::warn;

use crate::error::{Error, Result};

pub const COMMITS_SHOWN: usize = 3;
pub const READING: &str = "Reading the history…";
pub const NOT_IN_GIT: &str = "Not in a git repository";
pub const UNREADABLE: &str = "The history could not be read";
pub const NOTHING_UNCOMMITTED: &str = "Nothing uncommitted";
pub const NO_COMMITS: &str = "No commits yet";
pub const UP_TO_DATE: &str = "Up to date";

const READER: &str = "laurus-hub-git";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Reading,
    NotInGit,
    Unreadable,
    Kept(Kept),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub head: Head,
    pub changes: usize,
    pub tracking: Option<Tracking>,
    pub commits: Vec<Commit>,
}

type Told = (PathBuf, Standing);

enum Serving {
    Nowhere,
    OnAThread {
        asks: Sender<PathBuf>,
        told: Receiver<Told>,
    },
    AtOnce(VecDeque<Told>),
}

pub struct Histories {
    serving: Serving,
    folders: Vec<PathBuf>,
    waits: usize,
    wants_again: bool,
}

impl Kept {
    pub fn branch(&self) -> String {
        match &self.head {
            Head::Branch(name) => name.clone(),
            Head::Unborn(name) => format!("{name}, nothing committed"),
            Head::Detached(id) => format!("Detached at {}", id.short()),
        }
    }

    pub fn tracking_said(&self) -> Option<String> {
        let tracking = self.tracking.as_ref()?;

        Some(match (tracking.ahead, tracking.behind) {
            (0, 0) => UP_TO_DATE.to_owned(),
            (ahead, 0) => format!("{ahead} ahead"),
            (0, behind) => format!("{behind} behind"),
            (ahead, behind) => format!("{ahead} ahead, {behind} behind"),
        })
    }

    pub fn uncommitted(&self) -> String {
        match self.changes {
            0 => NOTHING_UNCOMMITTED.to_owned(),
            1 => "1 uncommitted change".to_owned(),
            changes => format!("{changes} uncommitted changes"),
        }
    }
}

fn read(folder: &Path) -> laurus_git::Result<Option<Kept>> {
    let Some(repository) = Repository::open(folder)? else {
        return Ok(None);
    };

    let look = repository.looked()?;
    let commits = repository.history(COMMITS_SHOWN)?;

    Ok(Some(Kept {
        head: look.head,
        changes: look.changes.len(),
        tracking: look.tracking,
        commits,
    }))
}

fn standing_of(folder: &Path) -> Standing {
    match read(folder) {
        Ok(None) => Standing::NotInGit,
        Ok(Some(kept)) => Standing::Kept(kept),

        Err(error) => {
            warn!(folder = %folder.display(), %error, "a project's history could not be read");

            Standing::Unreadable
        }
    }
}

impl Histories {
    pub fn of(folders: Vec<PathBuf>, at_once: bool) -> Result<Self> {
        let serving = if at_once {
            Serving::AtOnce(VecDeque::new())
        } else {
            Self::started()?
        };

        let mut histories = Self {
            serving,
            folders,
            waits: 0,
            wants_again: false,
        };

        histories.reads_all();

        Ok(histories)
    }

    pub const fn nowhere() -> Self {
        Self {
            serving: Serving::Nowhere,
            folders: Vec::new(),
            waits: 0,
            wants_again: false,
        }
    }

    fn started() -> Result<Serving> {
        let (asks, asked) = channel::<PathBuf>();
        let (tells, told) = channel::<Told>();

        Builder::new()
            .name(READER.to_owned())
            .spawn(move || {
                for folder in asked {
                    let standing = standing_of(&folder);

                    if tells.send((folder, standing)).is_err() {
                        return;
                    }
                }
            })
            .map_err(|source| Error::GitNotStarted { source })?;

        Ok(Serving::OnAThread { asks, told })
    }

    fn reads_all(&mut self) {
        self.wants_again = false;

        for folder in self.folders.clone() {
            let is_asked = match &mut self.serving {
                Serving::Nowhere => false,

                Serving::OnAThread { asks, .. } => asks.send(folder).is_ok(),

                Serving::AtOnce(told) => {
                    let standing = standing_of(&folder);

                    told.push_back((folder, standing));

                    true
                }
            };

            if is_asked {
                self.waits += 1;
            }
        }
    }

    pub fn looks_again(&mut self) {
        if self.waits == 0 {
            self.reads_all();
        } else {
            self.wants_again = true;
        }
    }

    pub fn hears(&mut self) -> Vec<Told> {
        let mut heard = Vec::new();

        loop {
            let next = match &mut self.serving {
                Serving::Nowhere => break,
                Serving::AtOnce(told) => told.pop_front().ok_or(TryRecvError::Empty),
                Serving::OnAThread { told, .. } => told.try_recv(),
            };

            match next {
                Ok(told) => {
                    self.waits = self.waits.saturating_sub(1);
                    heard.push(told);
                }

                Err(TryRecvError::Empty) => break,

                Err(TryRecvError::Disconnected) => {
                    self.serving = Serving::Nowhere;
                    self.waits = 0;
                    self.wants_again = false;
                    heard.extend(
                        self.folders
                            .iter()
                            .map(|folder| (folder.clone(), Standing::Unreadable)),
                    );
                }
            }
        }

        if self.waits == 0 && self.wants_again {
            self.reads_all();
        }

        heard
    }
}

#[cfg(test)]
mod tests;
