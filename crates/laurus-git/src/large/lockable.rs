use std::{
    collections::BTreeSet,
    fs::{self, Metadata},
    io::{ErrorKind, Read as _},
    path::{Path, PathBuf},
};

use gix::{bstr::ByteSlice, index::entry::Stage};
use serde::{Deserialize, Serialize};

use crate::{
    Repository,
    committing::{leads_out, stat_of},
    error::{Error, Result},
    large::{Lock, is_a_file},
    moving::written_through,
};

const HELD: &str = "laurus/locks";
const VERSION: u32 = 1;
const MOST_BYTES_KEPT: u64 = 8 << 20;
const SETS_READ_ONLY: &str = "lfs.setlockablereadonly";

#[derive(Deserialize, Serialize)]
struct Kept {
    version: u32,
    files: BTreeSet<String>,
}

pub(crate) fn held_in(bytes: &[u8]) -> Option<BTreeSet<String>> {
    let kept: Kept = serde_json::from_slice(bytes)
        .ok()
        .filter(|kept: &Kept| kept.version == VERSION)?;

    Some(
        kept.files
            .into_iter()
            .filter(|file| !file.is_empty() && !leads_out(file))
            .collect(),
    )
}

#[cfg(unix)]
fn mode_wanted(mode: u32, is_written: bool) -> u32 {
    if is_written {
        mode | 0o200
    } else {
        mode & !0o222
    }
}

#[cfg(unix)]
fn is_written_wrongly(metadata: &Metadata, is_written: bool) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let mode = metadata.permissions().mode();

    mode_wanted(mode, is_written) != mode
}

#[cfg(unix)]
fn set_to_be_written(path: &Path, metadata: &Metadata, is_written: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let wanted = mode_wanted(metadata.permissions().mode(), is_written);

    fs::set_permissions(path, fs::Permissions::from_mode(wanted))
}

#[cfg(not(unix))]
fn is_written_wrongly(metadata: &Metadata, is_written: bool) -> bool {
    metadata.permissions().readonly() == is_written
}

#[cfg(not(unix))]
fn set_to_be_written(path: &Path, metadata: &Metadata, is_written: bool) -> std::io::Result<()> {
    let mut permissions = metadata.permissions();

    permissions.set_readonly(!is_written);
    fs::set_permissions(path, permissions)
}

fn warned(error: &Error) {
    tracing::warn!(
        error = error as &dyn std::error::Error,
        "lockable files could not be made read-only or writable"
    );
}

impl Repository {
    fn makes_lockable_read_only(&self) -> bool {
        self.surroundings.lockable_files_are_read_only
            && self
                .git
                .config_snapshot()
                .boolean(SETS_READ_ONLY)
                .unwrap_or(true)
    }

    fn held_path(&self) -> PathBuf {
        self.git.common_dir().join(HELD)
    }

    fn held_locks(&self) -> BTreeSet<String> {
        let path = self.held_path();
        let mut bytes = Vec::new();

        let read = fs::File::open(&path)
            .and_then(|file| file.take(MOST_BYTES_KEPT).read_to_end(&mut bytes));

        match read {
            Err(error) if error.kind() == ErrorKind::NotFound => BTreeSet::new(),

            read => read.ok().and_then(|_| held_in(&bytes)).unwrap_or_else(|| {
                tracing::warn!(path = %path.display(), "what was kept of the locks held cannot be read");

                BTreeSet::new()
            }),
        }
    }

    fn keeps_held_locks(&self, files: BTreeSet<String>) {
        let path = self.held_path();
        let kept = Kept {
            version: VERSION,
            files,
        };

        let written = serde_json::to_vec(&kept)
            .map_err(std::io::Error::from)
            .and_then(|bytes| {
                path.parent().map_or(Ok(()), fs::create_dir_all)?;

                Ok(bytes)
            })
            .map_err(|source| Error::Write {
                path: path.clone(),
                source,
            })
            .and_then(|bytes| written_through(&path, &bytes, false));

        if let Err(error) = written {
            warned(&error);
        }
    }

    fn lockable_among(&self, files: Option<&[String]>) -> Result<Vec<String>> {
        let index = self.index()?;
        let mut marks = self.marks_on_disk(&index)?;
        let tracked;

        let files = match files {
            Some(files) => files,

            None => {
                tracked = index
                    .entries()
                    .iter()
                    .filter(|entry| entry.stage() == Stage::Unconflicted && is_a_file(entry.mode))
                    .map(|entry| entry.path(&index).to_str_lossy().into_owned())
                    .collect::<Vec<_>>();
                &tracked
            }
        };

        let mut lockable = Vec::new();

        for file in files {
            if marks.is_lockable(file)? {
                lockable.push(file.clone());
            }
        }

        Ok(lockable)
    }

    fn sets_each(&self, files: &[(String, bool)]) -> Result<()> {
        let mut index = self.index()?;
        let mut is_told = false;

        for (file, is_written) in files {
            let path = self.path_of(file);
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };

            let is_to_change = metadata.is_file() && is_written_wrongly(&metadata, *is_written);

            if !is_to_change || self.stays_inside(file).is_err() {
                continue;
            }

            let before = stat_of(&path)?;

            set_to_be_written(&path, &metadata, *is_written).map_err(|source| Error::Write {
                path: path.clone(),
                source,
            })?;

            if let Ok(at) = index.entry_index_by_path(file.as_str().into())
                && index.entries()[at].stat == before
            {
                index.entries_mut()[at].stat = stat_of(&path)?;
                is_told = true;
            }
        }

        if is_told {
            self.keeps(&mut index)?;
        }

        Ok(())
    }

    fn sets_as_locked(&self, files: Option<&[String]>) -> Result<()> {
        if !self.makes_lockable_read_only() {
            return Ok(());
        }

        let held = self.held_locks();
        let files: Vec<(String, bool)> = self
            .lockable_among(files)?
            .into_iter()
            .map(|file| {
                let is_held = held.contains(&file);

                (file, is_held)
            })
            .collect();

        self.sets_each(&files)
    }

    pub(crate) fn minds_locks(&self, files: Option<&[String]>) {
        if let Err(error) = self.sets_as_locked(files) {
            warned(&error);
        }
    }

    pub fn minds_every_lock(&self) {
        self.minds_locks(None);
    }

    pub(crate) fn was_locked(&self, file: &str) {
        let mut held = self.held_locks();

        held.insert(file.to_owned());
        self.keeps_held_locks(held);

        if let Err(error) = self.sets_each(&[(file.to_owned(), true)]) {
            warned(&error);
        }
    }

    pub(crate) fn was_unlocked(&self, file: &str) {
        let mut held = self.held_locks();

        if held.remove(file) {
            self.keeps_held_locks(held);
        }

        self.minds_locks(Some(&[file.to_owned()]));
    }

    pub(crate) fn hears_which_locks_are_held(&self, locks: &[Lock]) {
        let held = self.held_locks();
        let ours: BTreeSet<String> = locks
            .iter()
            .filter(|lock| lock.is_ours)
            .map(|lock| lock.file.clone())
            .collect();

        if ours == held {
            return;
        }

        let changed: Vec<String> = ours.symmetric_difference(&held).cloned().collect();

        self.keeps_held_locks(ours);
        self.minds_locks(Some(&changed));
    }

    pub fn wants_a_lock(&self, file: &str) -> Result<bool> {
        let is_read_only = fs::symlink_metadata(self.path_of(file))
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().readonly());

        Ok(is_read_only
            && self.makes_lockable_read_only()
            && !self.held_locks().contains(file)
            && !self.lockable_among(Some(&[file.to_owned()]))?.is_empty())
    }
}
