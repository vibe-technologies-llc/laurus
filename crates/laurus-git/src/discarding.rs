use std::{
    collections::BTreeSet,
    fs::{self, DirEntry},
    path::{Path, PathBuf},
};

use gix::index::File as Index;

use crate::{
    Repository,
    changes::Kind,
    committing::{Written, kept_in, refuses_what_leads_out, stat_of},
    error::{Doing, Done, Error, Result},
    history::Changed,
    is_under,
};

pub(crate) struct Reset {
    pub head: Index,
    pub restored: Vec<Changed>,
    pub leaving: Vec<String>,
}

impl Reset {
    pub(crate) fn files(&self) -> Vec<String> {
        self.restored
            .iter()
            .map(|changed| changed.file.clone())
            .chain(self.leaving.iter().cloned())
            .collect()
    }
}

fn read_of(path: &Path) -> impl Fn(std::io::Error) -> Error {
    let path = path.to_owned();

    move |source| Error::Read {
        path: path.clone(),
        source,
    }
}

impl Repository {
    pub fn throws_away(&self, files: &[String]) -> Result<usize> {
        let reset = self.planned_reset(files)?;

        self.resets(&reset)?;

        Ok(reset.restored.len() + reset.leaving.len())
    }

    pub(crate) fn planned_reset(&self, files: &[String]) -> Result<Reset> {
        if files.is_empty() {
            return Err(Error::NothingChosen);
        }

        refuses_what_leads_out(files)?;

        if let Some(file) = files.iter().find(|file| !is_under(&self.within, file)) {
            return Err(Error::OutsideTheProject { file: file.clone() });
        }

        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        let chosen: BTreeSet<&str> = files.iter().map(String::as_str).collect();
        let head_tree = self.head_tree()?;
        let head = self
            .git
            .index_from_tree(&head_tree)
            .doing(Doing::ReadingATree)?;
        let mut restored = Vec::new();
        let mut leaving = Vec::new();

        for change in self.changes()? {
            if !chosen.contains(change.file.as_str()) {
                continue;
            }

            self.stays_inside(&change.file)?;

            let was = head
                .entry_by_path(change.file.as_str().into())
                .and_then(|entry| Some((entry.id, entry.mode.to_tree_entry_mode()?)));

            match was {
                Some((id, mode)) => restored.push(Changed {
                    file: change.file,
                    kind: Kind::Modified,
                    mode: Some(mode),
                    id: Some(id),
                }),
                None => leaving.push(change.file),
            }
        }

        if restored.is_empty() && leaving.is_empty() {
            return Err(Error::NothingChanged);
        }

        let gone: BTreeSet<&str> = leaving.iter().map(String::as_str).collect();

        if let Some(file) = leaving.iter().find(|file| self.path_of(file).is_dir()) {
            return Err(Error::WouldWriteOver { file: file.clone() });
        }

        for changed in &restored {
            self.is_clear_to_write(&changed.file, &gone)?;
        }

        Ok(Reset {
            head,
            restored,
            leaving,
        })
    }

    pub(crate) fn is_clear_to_write(&self, file: &str, leaving: &BTreeSet<&str>) -> Result<()> {
        let in_the_way = |file: &str| Error::WouldWriteOver {
            file: file.to_owned(),
        };

        for folder in Path::new(file).ancestors().skip(1) {
            let Some(folder) = folder.to_str().filter(|folder| !folder.is_empty()) else {
                continue;
            };

            if fs::symlink_metadata(self.path_of(folder)).is_ok_and(|there| !there.is_dir())
                && !leaving.contains(folder)
            {
                return Err(in_the_way(folder));
            }
        }

        let path = self.path_of(file);

        if !fs::symlink_metadata(&path).is_ok_and(|there| there.is_dir()) {
            return Ok(());
        }

        let mut folders: Vec<PathBuf> = vec![path];

        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(&folder).map_err(read_of(&folder))? {
                let entry: DirEntry = entry.map_err(read_of(&folder))?;
                let path = entry.path();

                if entry.file_type().map_err(read_of(&path))?.is_dir() {
                    folders.push(path);
                    continue;
                }

                let lying = self.file_of(&path).unwrap_or_default();

                if !leaving.contains(lying.as_str()) {
                    return Err(in_the_way(&lying));
                }
            }
        }

        Ok(())
    }

    pub(crate) fn resets(&self, reset: &Reset) -> Result<()> {
        let project = self.root.join(&self.within);

        for file in &reset.leaving {
            self.takes_away(&self.path_of(file), &project)?;
        }

        let mut marks = self.marks_within(&reset.head)?;

        for changed in &reset.restored {
            self.empties_the_folder_at(&changed.file)?;
            self.writes(changed, &mut marks)?;
        }

        drop(marks);

        let restored = reset
            .restored
            .iter()
            .filter_map(|changed| {
                self.written_as(changed)
                    .map(|written| written.map(|written| (changed.file.as_str(), written)))
                    .transpose()
            })
            .collect::<Result<Vec<(&str, Written)>>>()?;
        let mut index = self.index()?;

        kept_in(
            &mut index,
            restored
                .iter()
                .map(|(file, written)| (*file, Some(written))),
        );
        kept_in(
            &mut index,
            reset.leaving.iter().map(|file| (file.as_str(), None)),
        );
        self.keeps(&mut index)?;
        self.minds_locks(Some(&reset.files()));

        Ok(())
    }

    pub(crate) fn written_as(&self, changed: &Changed) -> Result<Option<Written>> {
        let (Some(id), Some(mode)) = (changed.id, changed.mode) else {
            return Ok(None);
        };

        Ok(Some(Written {
            kind: mode.kind(),
            id,
            stat: stat_of(&self.path_of(&changed.file))?,
        }))
    }

    pub(crate) fn empties_the_folder_at(&self, file: &str) -> Result<()> {
        let path = self.path_of(file);

        if fs::symlink_metadata(&path).is_ok_and(|there| there.is_dir()) {
            fs::remove_dir_all(&path).map_err(|source| Error::Write {
                path: path.clone(),
                source,
            })?;
        }

        Ok(())
    }
}
