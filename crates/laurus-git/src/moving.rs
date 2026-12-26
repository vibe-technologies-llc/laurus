use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{ErrorKind, Write as _},
    path::{Path, PathBuf},
};

use gix::{ObjectId, bstr::ByteSlice, objs::tree::EntryMode};

use crate::{
    Repository,
    across::across,
    changes::Kind,
    committing::{leads_out, stat_of},
    error::{Doing, Done, Error, Result},
    history::Changed,
    large::{Marks, Pointer, Store},
};

const WRITTEN_BESIDE: &str = ".laurus-git";

struct Awaited {
    pointer: Pointer,
    written: Vec<u8>,
    path: PathBuf,
    is_executable: bool,
}

impl Awaited {
    fn is_given_by(&self, store: &Store) -> Result<()> {
        if store.gives(&self.pointer, &self.path, self.is_executable)? {
            return Ok(());
        }

        written_through(&self.path, &self.written, self.is_executable)
    }
}

fn wrote(path: &Path) -> impl Fn(std::io::Error) -> Error {
    let path = path.to_owned();

    move |source| Error::Write {
        path: path.clone(),
        source,
    }
}

pub(crate) fn placed_through(
    path: &Path,
    is_executable: bool,
    writes: impl FnOnce(&mut File) -> std::io::Result<()>,
) -> Result<()> {
    let mut beside = path.as_os_str().to_owned();

    beside.push(WRITTEN_BESIDE);

    let beside = Path::new(&beside);
    let failed = wrote(path);

    let placed = File::create(beside).and_then(|mut file| {
        writes(&mut file)?;
        file.sync_all()?;
        made_executable(&file, is_executable)?;
        drop(file);

        fs::rename(beside, path)
    });

    placed.map_err(|source| {
        fs::remove_file(beside).ok();

        failed(source)
    })
}

pub(crate) fn written_through(path: &Path, bytes: &[u8], is_executable: bool) -> Result<()> {
    placed_through(path, is_executable, |file| file.write_all(bytes))
}

#[cfg(unix)]
fn made_executable(file: &File, is_executable: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    if is_executable {
        let mut permissions = file.metadata()?.permissions();

        permissions.set_mode(permissions.mode() | 0o111);
        file.set_permissions(permissions)?;
    }

    Ok(())
}

#[cfg(not(unix))]
fn made_executable(_: &File, _: bool) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn linked(path: &Path, to: &[u8]) -> Result<()> {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(wrote(path)(error)),
        _ => {}
    }

    std::os::unix::fs::symlink(OsStr::from_bytes(to), path).map_err(wrote(path))
}

#[cfg(not(unix))]
fn linked(path: &Path, to: &[u8]) -> Result<()> {
    written_through(path, to, false)
}

impl Repository {
    pub(crate) fn stays_inside(&self, file: &str) -> Result<()> {
        let leads_out_by_a_link = Path::new(file)
            .ancestors()
            .skip(1)
            .filter(|folder| !folder.as_os_str().is_empty())
            .any(|folder| {
                fs::symlink_metadata(self.root.join(folder))
                    .is_ok_and(|metadata| metadata.is_symlink())
            });

        if leads_out(file) || leads_out_by_a_link {
            return Err(Error::LeadsOut {
                file: file.to_owned(),
            });
        }

        Ok(())
    }

    pub(crate) fn is_free_to_move(&self, changed: &[Changed]) -> Result<()> {
        let local = self.changes_that_would_be_lost()?;
        let uncommitted = local
            .iter()
            .filter(|change| change.kind.is_tracked())
            .count();

        if uncommitted > 0 {
            return Err(Error::Uncommitted { count: uncommitted });
        }

        let untracked: Vec<&str> = local.iter().map(|change| change.file.as_str()).collect();

        if let Some(changed) = changed.iter().find(|changed| {
            changed.kind != Kind::Deleted && untracked.contains(&changed.file.as_str())
        }) {
            return Err(Error::WouldWriteOver {
                file: changed.file.clone(),
            });
        }

        Ok(())
    }

    pub(crate) fn moves(&self, from: ObjectId, to: ObjectId) -> Result<()> {
        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        let changed = self.changed_between(Some(from), to)?;

        self.is_free_to_move(&changed)?;
        self.puts(&changed, to)
    }

    pub(crate) fn puts(&self, changed: &[Changed], to: ObjectId) -> Result<()> {
        for changed in changed {
            self.stays_inside(&changed.file)?;
        }

        let before = self.index()?;
        let mut index = self.git.index_from_tree(&to).doing(Doing::ReadingATree)?;

        index.set_timestamp(before.timestamp());

        let mut marks = self.marks_within(&index)?;

        let mut large = Vec::new();

        for changed in changed {
            large.extend(self.writes_unless_large(changed, &mut marks)?);
        }

        drop(marks);

        let store = self.store();

        across(&large, |large| large.is_given_by(&store))?;

        let kept: BTreeMap<&[u8], (ObjectId, gix::index::entry::Stat)> = before
            .entries()
            .iter()
            .map(|entry| (entry.path(&before).as_bytes(), (entry.id, entry.stat)))
            .collect();
        let rewritten: BTreeSet<&str> = changed
            .iter()
            .map(|changed| changed.file.as_str())
            .collect();

        let stats = index
            .entries()
            .iter()
            .map(|entry| {
                let file = entry.path(&index).to_str_lossy();

                if rewritten.contains(file.as_ref()) {
                    return stat_of(&self.root.join(file.as_ref())).map(Some);
                }

                Ok(kept
                    .get(file.as_bytes())
                    .filter(|(id, _)| *id == entry.id)
                    .map(|(_, stat)| *stat))
            })
            .collect::<Result<Vec<_>>>()?;

        for (entry, stat) in index.entries_mut().iter_mut().zip(stats) {
            if let Some(stat) = stat {
                entry.stat = stat;
            }
        }

        self.keeps(&mut index)
    }

    pub(crate) fn writes(&self, changed: &Changed, marks: &mut Marks<'_>) -> Result<()> {
        self.writes_unless_large(changed, marks)?
            .map_or(Ok(()), |large| large.is_given_by(&self.store()))
    }

    fn writes_unless_large(
        &self,
        changed: &Changed,
        marks: &mut Marks<'_>,
    ) -> Result<Option<Awaited>> {
        let path = self.root.join(&changed.file);

        let (Some(id), Some(mode)) = (changed.id, changed.mode) else {
            return self.takes_away(&path, &self.root).map(|()| None);
        };

        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(wrote(folder))?;
        }

        let blob = self.git.find_blob(id).doing(Doing::ReadingABlob)?;

        if mode.is_link() {
            return linked(&path, &blob.data).map(|()| None);
        }

        if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_dir()) {
            fs::remove_dir_all(&path).map_err(wrote(&path))?;
        }

        let is_executable = mode == EntryMode::from(gix::objs::tree::EntryKind::BlobExecutable);

        if marks.is_large(&changed.file)?
            && let Some(pointer) = self.pointer_of(id)?
        {
            return Ok(Some(Awaited {
                pointer,
                written: blob.data.clone(),
                path,
                is_executable,
            }));
        }

        written_through(&path, &blob.data, is_executable).map(|()| None)
    }

    pub(crate) fn takes_away(&self, path: &Path, keeping: &Path) -> Result<()> {
        match fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(wrote(path)(error)),
            _ => {}
        }

        for folder in path.ancestors().skip(1) {
            if folder == keeping || folder == self.root || fs::remove_dir(folder).is_err() {
                break;
            }
        }

        Ok(())
    }
}
