use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::PathBuf,
};

use gix::{
    ObjectId,
    bstr::{BStr, ByteSlice},
    index::{
        File as Index,
        entry::{Flags, Mode, Stage},
    },
    merge::{
        blob::builtin_driver::text::Labels,
        tree::{Outcome, TreatAsUnresolved},
    },
    refs::{
        FullName,
        transaction::{Change, PreviousValue, RefEdit, RefLog},
    },
};

use crate::{
    Id, Repository,
    branches::branch_named,
    changes::Kind,
    committing::{Written, mode_of, stat_of},
    error::{Doing, Done, Error, Result},
    history::Changed,
    moving::written_through,
};

const MERGE_HEAD: &str = "MERGE_HEAD";
const MERGE_MSG: &str = "MERGE_MSG";
const BASE: &str = "base";
const COMMENTED: char = '#';

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merged {
    UpToDate,
    FastForwarded { commits: usize },
    Committed { id: Id },
    Conflicted { files: Vec<String> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Ours,
    Theirs,
    AsEdited,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merging {
    pub theirs: Id,
    pub message: String,
    pub conflicts: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sides {
    pub base: Option<Vec<u8>>,
    pub ours: Option<Vec<u8>>,
    pub theirs: Option<Vec<u8>>,
}

pub(crate) fn conflicts_in(index: &Index) -> Vec<String> {
    let mut files: Vec<String> = index
        .entries()
        .iter()
        .filter(|entry| entry.stage() != Stage::Unconflicted)
        .map(|entry| entry.path(index).to_str_lossy().into_owned())
        .collect();

    files.dedup();
    files
}

fn without_comments(message: &str) -> String {
    message
        .lines()
        .filter(|line| !line.starts_with(COMMENTED))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn is_conflicted(index: &Index, file: &BStr) -> bool {
    [Stage::Base, Stage::Ours, Stage::Theirs]
        .into_iter()
        .any(|stage| index.entry_by_path_and_stage(file, stage).is_some())
}

fn merge_head() -> Result<FullName> {
    FullName::try_from(MERGE_HEAD).map_err(|_| Error::NotABranchName {
        name: MERGE_HEAD.to_owned(),
    })
}

impl Side {
    const fn stage(self) -> Option<Stage> {
        match self {
            Self::Ours => Some(Stage::Ours),
            Self::Theirs => Some(Stage::Theirs),
            Self::AsEdited => None,
        }
    }
}

impl Repository {
    pub fn merge_branch(&self, name: &str) -> Result<Merged> {
        let branch = branch_named(name)?;
        let theirs = self.tip_of(&branch)?.ok_or_else(|| Error::NoSuchBranch {
            name: name.to_owned(),
        })?;

        self.merges(theirs, name, &format!("Merge branch '{name}'"))
    }

    pub fn merging(&self) -> Result<Option<Merging>> {
        let Some(theirs) = self.merging_head()? else {
            return Ok(None);
        };

        let path = self.merge_message_path();

        let message = match fs::read(&path) {
            Ok(bytes) => without_comments(&String::from_utf8_lossy(&bytes)),
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(source) => return Err(Error::Read { path, source }),
        };

        Ok(Some(Merging {
            theirs: Id(theirs),
            message,
            conflicts: conflicts_in(&self.index()?),
        }))
    }

    pub fn sides_of(&self, file: &str) -> Result<Sides> {
        let index = self.index()?;
        let path: &BStr = file.into();

        if !is_conflicted(&index, path) {
            return Err(Error::NotConflicted {
                file: file.to_owned(),
            });
        }

        let at = |stage| {
            index
                .entry_by_path_and_stage(path, stage)
                .map(|entry| {
                    self.git
                        .find_blob(entry.id)
                        .map(|blob| blob.detach().data)
                        .doing(Doing::ReadingABlob)
                })
                .transpose()
        };

        Ok(Sides {
            base: at(Stage::Base)?,
            ours: at(Stage::Ours)?,
            theirs: at(Stage::Theirs)?,
        })
    }

    fn index_in_conflict_over(&self, file: &str) -> Result<Index> {
        if self.merging_head()?.is_none() {
            return Err(Error::NotMerging);
        }

        self.stays_inside(file)?;

        let index = self.index()?;

        if !is_conflicted(&index, file.into()) {
            return Err(Error::NotConflicted {
                file: file.to_owned(),
            });
        }

        Ok(index)
    }

    pub fn settle_as(&self, file: &str, bytes: &[u8]) -> Result<()> {
        self.index_in_conflict_over(file)?;

        let path = self.path_of(file);
        let is_executable = fs::symlink_metadata(&path)
            .is_ok_and(|metadata| metadata.is_file() && gix::fs::is_executable(&metadata));

        written_through(&path, bytes, is_executable)?;
        self.settle(file, Side::AsEdited)
    }

    pub fn settle(&self, file: &str, side: Side) -> Result<()> {
        let mut index = self.index_in_conflict_over(file)?;
        let path: &BStr = file.into();

        let written = match side.stage() {
            Some(stage) => {
                let taken = index
                    .entry_by_path_and_stage(path, stage)
                    .and_then(|entry| Some((entry.id, entry.mode.to_tree_entry_mode()?)));

                self.writes(
                    &Changed {
                        file: file.to_owned(),
                        kind: Kind::Modified,
                        mode: taken.map(|(_, mode)| mode),
                        id: taken.map(|(id, _)| id),
                    },
                    &mut self.marks_on_disk(&index)?,
                )?;

                taken
                    .map(|(id, mode)| {
                        Ok(Written {
                            kind: mode.kind(),
                            id,
                            stat: stat_of(&self.path_of(file))?,
                        })
                    })
                    .transpose()?
            }

            None => self.blob_of(file, &mut self.marks_on_disk(&index)?)?,
        };

        index.remove_entries(|_, at, _| at == path);

        if let Some(written) = written {
            index.dangerously_push_entry(
                written.stat,
                written.id,
                Flags::empty(),
                mode_of(written.kind),
                path,
            );
            index.sort_entries();
        }

        self.keeps(&mut index)
    }

    pub fn finish_merge(&self, message: &str) -> Result<Id> {
        let Some(merging) = self.merging()? else {
            return Err(Error::NotMerging);
        };

        if !merging.conflicts.is_empty() {
            return Err(Error::Unsettled {
                count: merging.conflicts.len(),
            });
        }

        let message = match message.trim() {
            "" => merging.message.trim(),
            typed => typed,
        };

        if message.is_empty() {
            return Err(Error::NoMessage);
        }

        self.has_an_author()?;

        let ours = self.head_commit()?.ok_or(Error::NoCommits)?;
        let tree = self.tree_of(&self.index()?)?;

        let id = self
            .git
            .commit(
                "HEAD",
                format!("{message}\n"),
                tree,
                [ours, merging.theirs.0],
            )
            .doing(Doing::Committing)?
            .detach();

        self.ends_the_merge()?;
        self.minds_locks(None);

        Ok(Id(id))
    }

    pub fn abort_merge(&self) -> Result<()> {
        if self.merging_head()?.is_none() {
            return Err(Error::NotMerging);
        }

        let head_tree = self.head_tree()?;
        let head = self
            .git
            .index_from_tree(&head_tree)
            .doing(Doing::ReadingATree)?;
        let index = self.index()?;

        let was: BTreeMap<&BStr, (ObjectId, Mode)> = head
            .entries()
            .iter()
            .map(|entry| (entry.path(&head), (entry.id, entry.mode)))
            .collect();

        let mut touched: BTreeSet<&BStr> = index
            .entries()
            .iter()
            .filter(|entry| {
                entry.stage() != Stage::Unconflicted
                    || was.get(entry.path(&index)) != Some(&(entry.id, entry.mode))
            })
            .map(|entry| entry.path(&index))
            .collect();

        touched.extend(was.keys().copied().filter(|file| {
            index
                .entry_by_path_and_stage(file, Stage::Unconflicted)
                .is_none()
        }));

        let changed: Vec<Changed> = touched
            .into_iter()
            .map(|file| {
                let kept = was
                    .get(file)
                    .and_then(|(id, mode)| Some((*id, mode.to_tree_entry_mode()?)));

                Changed {
                    file: file.to_str_lossy().into_owned(),
                    kind: if kept.is_some() {
                        Kind::Modified
                    } else {
                        Kind::Deleted
                    },
                    mode: kept.map(|(_, mode)| mode),
                    id: kept.map(|(id, _)| id),
                }
            })
            .collect();

        self.puts(&changed, head_tree)?;
        self.ends_the_merge()?;
        self.minds_locks(None);

        Ok(())
    }

    pub(crate) fn merges(&self, theirs: ObjectId, label: &str, message: &str) -> Result<Merged> {
        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        let branch = self.branch_on()?;
        let full = branch_named(&branch)?;

        let Some(ours) = self.head_commit()? else {
            return self.fast_forwards(full, None, theirs, label);
        };

        if ours == theirs
            || self
                .git
                .is_ancestor(theirs, ours)
                .doing(Doing::ReadingHistory)?
        {
            return Ok(Merged::UpToDate);
        }

        if self
            .git
            .is_ancestor(ours, theirs)
            .doing(Doing::ReadingHistory)?
        {
            return self.fast_forwards(full, Some(ours), theirs, label);
        }

        self.has_an_author()?;

        let labels = Labels {
            ancestor: Some(BASE.into()),
            current: Some(branch.as_str().into()),
            other: Some(label.into()),
        };
        let options = self.git.tree_merge_options().doing(Doing::Merging)?.into();

        let mut merged = self
            .git
            .merge_commits(ours, theirs, labels, options)
            .doing(Doing::Merging)?
            .tree_merge;

        self.leaves_large_files_whole(&mut merged)?;

        let tree = merged.tree.write().doing(Doing::WritingATree)?.detach();

        if !merged.has_unresolved_conflicts(TreatAsUnresolved::git()) {
            let id = self
                .git
                .new_commit(format!("{message}\n"), tree, [ours, theirs])
                .doing(Doing::Committing)?
                .id;

            self.moves(self.head_tree()?, tree)?;
            self.git
                .reference(
                    full,
                    id,
                    PreviousValue::MustExistAndMatch(ours.into()),
                    format!("merge {label}: Merge made by laurus"),
                )
                .doing(Doing::MovingAReference)?;
            self.minds_locks(None);

            return Ok(Merged::Committed { id: Id(id) });
        }

        self.moves(self.head_tree()?, tree)?;

        let moved = self.index()?;
        let staged = merged
            .index(TreatAsUnresolved::git(), Some(&moved))
            .doing(Doing::Merging)?;
        let mut index = Index::from_state(staged, self.git.index_path());

        self.keeps(&mut index)?;
        written_through(
            &self.merge_message_path(),
            format!("{message}\n").as_bytes(),
            false,
        )?;
        self.git
            .reference(MERGE_HEAD, theirs, PreviousValue::Any, "merge")
            .doing(Doing::MovingAReference)?;

        Ok(Merged::Conflicted {
            files: conflicts_in(&index),
        })
    }

    fn leaves_large_files_whole(&self, merged: &mut Outcome<'_>) -> Result<()> {
        let staged = merged
            .index(TreatAsUnresolved::git(), None)
            .doing(Doing::Merging)?;

        for ours in staged.entries() {
            let file = ours.path(&staged);

            if ours.stage() == Stage::Ours
                && let Some(theirs) = staged.entry_by_path_and_stage(file, Stage::Theirs)
                && let Some(mode) = ours.mode.to_tree_entry_mode()
                && self.pointer_of(ours.id)?.is_some()
                && self.pointer_of(theirs.id)?.is_some()
            {
                merged
                    .tree
                    .upsert(file, mode.kind(), ours.id)
                    .doing(Doing::WritingATree)?;
            }
        }

        Ok(())
    }

    pub(crate) fn merging_head(&self) -> Result<Option<ObjectId>> {
        if !self.git.git_dir().join(MERGE_HEAD).is_file() {
            return Ok(None);
        }

        Ok(self
            .git
            .try_find_reference(&merge_head()?)
            .doing(Doing::ReadingTheHead)?
            .and_then(|reference| reference.target().try_id().map(ToOwned::to_owned)))
    }

    fn fast_forwards(
        &self,
        full: FullName,
        ours: Option<ObjectId>,
        theirs: ObjectId,
        label: &str,
    ) -> Result<Merged> {
        let their_tree = self
            .git
            .find_commit(theirs)
            .doing(Doing::ReadingHistory)?
            .tree_id()
            .doing(Doing::ReadingATree)?
            .detach();

        self.moves(self.head_tree()?, their_tree)?;

        let expected = ours.map_or(PreviousValue::MustNotExist, |ours| {
            PreviousValue::MustExistAndMatch(ours.into())
        });

        self.git
            .reference(
                full,
                theirs,
                expected,
                format!("merge {label}: Fast-forward"),
            )
            .doing(Doing::MovingAReference)?;

        let commits = match ours {
            Some(ours) => {
                self.git
                    .ahead_behind_counts(theirs, ours)
                    .doing(Doing::ReadingHistory)?
                    .ahead
            }

            None => self.history(usize::MAX)?.len(),
        };

        self.minds_locks(None);

        Ok(Merged::FastForwarded { commits })
    }

    fn tree_of(&self, index: &Index) -> Result<ObjectId> {
        let mut editor = self
            .git
            .edit_tree(ObjectId::empty_tree(self.git.object_hash()))
            .doing(Doing::ReadingATree)?;

        for entry in index.entries() {
            if let Some(mode) = entry.mode.to_tree_entry_mode() {
                editor
                    .upsert(entry.path(index), mode.kind(), entry.id)
                    .doing(Doing::WritingATree)?;
            }
        }

        Ok(editor.write().doing(Doing::WritingATree)?.detach())
    }

    fn ends_the_merge(&self) -> Result<()> {
        self.git
            .edit_reference(RefEdit {
                change: Change::Delete {
                    expected: PreviousValue::Any,
                    log: RefLog::AndReference,
                },
                name: merge_head()?,
                deref: false,
            })
            .doing(Doing::MovingAReference)?;

        let path = self.merge_message_path();

        match fs::remove_file(&path) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(Error::Write {
                path,
                source: error,
            }),
            _ => Ok(()),
        }
    }

    fn merge_message_path(&self) -> PathBuf {
        self.git.git_dir().join(MERGE_MSG)
    }
}
