use std::collections::BTreeMap;

use gix::{
    bstr::{BString, ByteSlice},
    diff::index::Change as Staged,
    progress::Discard,
    status::{
        Item, UntrackedFiles,
        index_worktree::Item as Worked,
        plumbing::index_as_worktree::{Change as Worktree, EntryStatus},
        tree_index::TrackRenames,
    },
};

use crate::{
    Repository,
    error::{Doing, Done, Result},
    is_under,
};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Added,
    Modified,
    Deleted,
    Untracked,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub file: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Default)]
struct Seen {
    is_in_the_head: Option<bool>,
    is_gone: bool,
    is_untracked: bool,
    differs: bool,
}

impl Seen {
    fn kind(self) -> Option<Kind> {
        match self {
            Self {
                is_untracked: true, ..
            } => Some(Kind::Untracked),

            Self {
                is_in_the_head: Some(false),
                ..
            } => Some(Kind::Added),

            Self { is_gone: true, .. } => Some(Kind::Deleted),
            Self { differs: true, .. } => Some(Kind::Modified),
            _ => None,
        }
    }
}

impl Kind {
    pub const fn is_tracked(self) -> bool {
        !matches!(self, Self::Untracked)
    }
}

impl Repository {
    pub fn changes(&self) -> Result<Vec<Change>> {
        self.changes_under(&self.within)
    }

    pub(crate) fn changes_anywhere(&self) -> Result<Vec<Change>> {
        self.changes_under("")
    }

    fn changes_under(&self, within: &str) -> Result<Vec<Change>> {
        let patterns: Vec<BString> = if within.is_empty() {
            Vec::new()
        } else {
            vec![BString::from(format!("{within}/"))]
        };

        let items = self
            .git
            .status(Discard)
            .doing(Doing::LookingAtChanges)?
            .index(self.index()?.into())
            .untracked_files(UntrackedFiles::Files)
            .index_worktree_rewrites(None)
            .tree_index_track_renames(TrackRenames::Disabled)
            .into_iter(patterns)
            .doing(Doing::LookingAtChanges)?;

        let mut seen: BTreeMap<String, Seen> = BTreeMap::new();

        for item in items {
            let item = item.doing(Doing::LookingAtChanges)?;
            let file = item.location().to_str_lossy().into_owned();

            if !is_under(within, &file) {
                continue;
            }

            let entry = seen.entry(file).or_default();

            match item {
                Item::TreeIndex(Staged::Addition { .. }) => entry.is_in_the_head = Some(false),

                Item::TreeIndex(Staged::Deletion { .. }) => {
                    entry.is_in_the_head = Some(true);
                    entry.is_gone = true;
                }

                Item::TreeIndex(_) => entry.differs = true,

                Item::IndexWorktree(Worked::Modification { status, .. }) => match status {
                    EntryStatus::Change(Worktree::Removed) => entry.is_gone = true,
                    EntryStatus::NeedsUpdate(_) => {}
                    EntryStatus::IntentToAdd => entry.is_in_the_head = Some(false),
                    _ => entry.differs = true,
                },

                Item::IndexWorktree(Worked::DirectoryContents { entry: walked, .. }) => {
                    if walked.status == gix::dir::entry::Status::Untracked {
                        entry.is_untracked = true;
                    }
                }

                Item::IndexWorktree(Worked::Rewrite { .. }) => entry.differs = true,
            }
        }

        Ok(seen
            .into_iter()
            .filter_map(|(file, seen)| seen.kind().map(|kind| Change { file, kind }))
            .collect())
    }
}
