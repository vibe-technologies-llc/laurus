use std::{fs, path::Path};

use gix::{
    ObjectId,
    bstr::ByteSlice,
    fs::SharedPermissions,
    index::{
        File as Index,
        entry::{Flags, Stage, Stat},
    },
};

use crate::{
    Repository,
    error::{Doing, Done, Result},
    large::is_a_file,
};

impl Repository {
    pub(crate) fn index(&self) -> Result<Index> {
        if self.git.index_path().is_file() {
            return self.git.open_index().doing(Doing::ReadingTheIndex);
        }

        let index = self.git.index_or_empty().doing(Doing::ReadingTheIndex)?;

        Ok(Index::clone(&index))
    }

    pub(crate) fn keeps(&self, index: &mut Index) -> Result<()> {
        self.forgets_what_is_racily_clean(index);

        index
            .write(Default::default(), SharedPermissions::Umask)
            .doing(Doing::WritingTheIndex)
    }

    fn forgets_what_is_racily_clean(&self, index: &mut Index) {
        let read_at = index.timestamp();

        let changed: Vec<usize> = index
            .entries()
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                entry.stage() == Stage::Unconflicted
                    && is_a_file(entry.mode)
                    && !entry.flags.intersects(
                        Flags::ASSUME_VALID | Flags::SKIP_WORKTREE | Flags::INTENT_TO_ADD,
                    )
                    && entry.stat.is_racy(read_at, Default::default())
            })
            .filter(|(_, entry)| {
                gix::path::from_bstr(entry.path(index)).map_or(true, |file| {
                    !matches!(
                        self.is_as_recorded(&self.root.join(file), entry.id),
                        Ok(true)
                    )
                })
            })
            .map(|(at, _)| at)
            .collect();

        for at in changed {
            index.entries_mut()[at].stat = Stat::default();
        }
    }

    fn is_as_recorded(&self, path: &Path, id: ObjectId) -> Result<bool> {
        let Ok(metadata) = fs::symlink_metadata(path) else {
            return Ok(false);
        };

        if metadata.is_symlink() {
            let recorded = self.git.find_blob(id).doing(Doing::ReadingABlob)?;

            return Ok(fs::read_link(path).is_ok_and(|target| {
                target.as_os_str().as_encoded_bytes() == recorded.data.as_bstr().as_bytes()
            }));
        }

        Ok(metadata.is_file() && self.holds(path, &metadata, id)?)
    }
}
