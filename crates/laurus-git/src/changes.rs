use std::{
    collections::BTreeMap,
    fs::{self, Metadata},
};

use gix::{
    bstr::{BString, ByteSlice},
    diff::index::Change as Staged,
    index::{
        File as Index,
        entry::{Flags, Stage},
    },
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
    large::{Followed, Large, Marks, is_a_file},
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
    is_whole_in_git: bool,
    is_in_the_head: Option<bool>,
    is_gone: bool,
    is_untracked: bool,
    differs: bool,
}

struct Viewed {
    seen: BTreeMap<String, Seen>,
    on_disk: BTreeMap<String, u64>,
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
            Self { differs: true, .. }
            | Self {
                is_whole_in_git: true,
                ..
            } => Some(Kind::Modified),
            _ => None,
        }
    }
}

impl Kind {
    pub const fn is_tracked(self) -> bool {
        !matches!(self, Self::Untracked)
    }
}

fn changes_in(seen: BTreeMap<String, Seen>) -> Vec<Change> {
    seen.into_iter()
        .filter_map(|(file, seen)| seen.kind().map(|kind| Change { file, kind }))
        .collect()
}

impl Repository {
    pub fn changes(&self) -> Result<Vec<Change>> {
        let index = self.index()?;
        let mut marks = self.marks_on_disk(&index)?;

        let viewed = self.viewed_under(&self.within, &index, &mut marks)?;

        Ok(changes_in(viewed.seen))
    }

    pub(crate) fn changes_and_large_files(&self) -> Result<(Vec<Change>, Large)> {
        let index = self.index()?;
        let mut marks = self.marks_on_disk(&index)?;

        let viewed = self.viewed_under(&self.within, &index, &mut marks)?;
        let changes = changes_in(viewed.seen);

        let large =
            self.large_among(&index, &changes, &viewed.on_disk, &self.within, &mut marks)?;

        Ok((changes, large))
    }

    pub(crate) fn changes_that_would_be_lost(&self) -> Result<Vec<Change>> {
        let index = self.index()?;
        let mut marks = self.marks_on_disk(&index)?;

        let Viewed { mut seen, .. } = self.viewed_under("", &index, &mut marks)?;

        for seen in seen.values_mut() {
            seen.is_whole_in_git = false;
        }

        Ok(changes_in(seen))
    }

    pub(crate) fn followed_in(
        &self,
        index: &mut Index,
        within: &str,
        marks: &mut Marks<'_>,
    ) -> Result<Vec<(Followed, Metadata)>> {
        let mut followed = Vec::new();
        let mut at = Vec::new();

        for (place, entry) in index.entries().iter().enumerate() {
            let file = entry.path(index).to_str_lossy();

            if entry.stage() == Stage::Unconflicted
                && is_a_file(entry.mode)
                && !entry
                    .flags
                    .intersects(Flags::ASSUME_VALID | Flags::SKIP_WORKTREE)
                && is_under(within, &file)
                && marks.is_large(&file)?
                && let Ok(metadata) = fs::symlink_metadata(self.path_of(&file))
                && metadata.is_file()
            {
                at.push(place);
                followed.push((
                    Followed {
                        file: file.into_owned(),
                        id: entry.id,
                        stat: entry.stat,
                        mode: entry.mode,
                    },
                    metadata,
                ));
            }
        }

        for place in at {
            index.entries_mut()[place].flags |= Flags::UPTODATE;
        }

        Ok(followed)
    }

    fn viewed_under(&self, within: &str, index: &Index, marks: &mut Marks<'_>) -> Result<Viewed> {
        let patterns: Vec<BString> = if within.is_empty() {
            Vec::new()
        } else {
            vec![BString::from(format!("{within}/"))]
        };

        let mut looked_at = index.clone();

        let followed = self.followed_in(&mut looked_at, within, marks)?;

        let items = self
            .git
            .status(Discard)
            .doing(Doing::LookingAtChanges)?
            .index(looked_at.into())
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

        let mut on_disk = BTreeMap::new();

        for (followed, metadata) in followed {
            on_disk.insert(followed.file.clone(), metadata.len());

            let standing = self.standing_of(&followed, &metadata, index)?;

            if standing.differs || standing.is_whole_in_git {
                let entry = seen.entry(followed.file).or_default();

                entry.differs |= standing.differs;
                entry.is_whole_in_git = standing.is_whole_in_git;
            }
        }

        Ok(Viewed { seen, on_disk })
    }
}
