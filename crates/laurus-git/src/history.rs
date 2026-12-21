use gix::{
    ObjectId, bstr::ByteSlice, object::tree::diff::ChangeDetached, objs::tree::EntryMode,
    revision::walk::Sorting, traverse::commit::simple::CommitTimeOrder,
};

use crate::{
    Id, Repository,
    changes::{Change, Kind},
    error::{Doing, Done, Error, Result},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub email: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: Id,
    pub summary: String,
    pub message: String,
    pub author: Person,
    pub seconds: i64,
    pub offset: i32,
}

pub(crate) struct Changed {
    pub file: String,
    pub kind: Kind,
    pub mode: Option<EntryMode>,
    pub id: Option<ObjectId>,
}

impl Repository {
    pub fn history(&self, most: usize) -> Result<Vec<Commit>> {
        let Some(head) = self.head_commit()? else {
            return Ok(Vec::new());
        };

        let walk = self
            .git
            .rev_walk([head])
            .sorting(Sorting::ByCommitTime(CommitTimeOrder::NewestFirst))
            .all()
            .doing(Doing::ReadingHistory)?;

        walk.take(most)
            .map(|info| {
                let info = info.doing(Doing::ReadingHistory)?;

                self.commit(Id(info.id))
            })
            .collect()
    }

    pub fn commit(&self, id: Id) -> Result<Commit> {
        let commit = self
            .git
            .find_commit(id.0)
            .map_err(|_| Error::NoSuchCommit { id: id.to_string() })?;

        let message = commit.message().doing(Doing::ReadingHistory)?;
        let summary = message.summary().to_str_lossy().into_owned();
        let author = commit.author().doing(Doing::ReadingHistory)?;
        let time = author.time().doing(Doing::ReadingHistory)?;

        Ok(Commit {
            id,
            summary,
            message: commit
                .message_raw_sloppy()
                .to_str_lossy()
                .trim_end()
                .to_owned(),
            author: Person {
                name: author.name.to_str_lossy().trim().to_owned(),
                email: author.email.to_str_lossy().trim().to_owned(),
            },
            seconds: time.seconds,
            offset: time.offset,
        })
    }

    pub fn changed_by(&self, id: Id) -> Result<Vec<Change>> {
        let (tree, parent) = self.trees_of(id)?;

        Ok(self
            .changed_between(parent, tree)?
            .into_iter()
            .map(|changed| Change {
                file: changed.file,
                kind: changed.kind,
            })
            .collect())
    }

    pub(crate) fn trees_of(&self, id: Id) -> Result<(ObjectId, Option<ObjectId>)> {
        let commit = self
            .git
            .find_commit(id.0)
            .map_err(|_| Error::NoSuchCommit { id: id.to_string() })?;

        let tree = commit.tree_id().doing(Doing::ReadingATree)?.detach();
        let parent = match commit.parent_ids().next() {
            Some(parent) => Some(
                parent
                    .object()
                    .doing(Doing::ReadingHistory)?
                    .peel_to_commit()
                    .doing(Doing::ReadingHistory)?
                    .tree_id()
                    .doing(Doing::ReadingATree)?
                    .detach(),
            ),
            None => None,
        };

        Ok((tree, parent))
    }

    pub(crate) fn changed_between(
        &self,
        before: Option<ObjectId>,
        after: ObjectId,
    ) -> Result<Vec<Changed>> {
        let before = before
            .map(|tree| self.git.find_tree(tree))
            .transpose()
            .doing(Doing::ReadingATree)?;
        let after = self.git.find_tree(after).doing(Doing::ReadingATree)?;

        let changes = self
            .git
            .diff_tree_to_tree(before.as_ref(), Some(&after), gix::diff::Options::default())
            .doing(Doing::ComparingTrees)?;

        let mut changed: Vec<Changed> = changes
            .into_iter()
            .filter_map(|change| {
                let (location, kind, mode, id) = match change {
                    ChangeDetached::Addition {
                        location,
                        entry_mode,
                        id,
                        ..
                    } => (location, Kind::Added, Some(entry_mode), Some(id)),

                    ChangeDetached::Deletion {
                        location,
                        entry_mode,
                        ..
                    } => (location, Kind::Deleted, Some(entry_mode), None),

                    ChangeDetached::Modification {
                        location,
                        entry_mode,
                        id,
                        ..
                    } => (location, Kind::Modified, Some(entry_mode), Some(id)),

                    ChangeDetached::Rewrite {
                        location,
                        entry_mode,
                        id,
                        ..
                    } => (location, Kind::Added, Some(entry_mode), Some(id)),
                };

                let is_a_tree = mode.is_some_and(|mode| mode.is_tree());

                (!is_a_tree).then(|| Changed {
                    file: location.to_str_lossy().into_owned(),
                    kind,
                    mode: mode.filter(|_| kind != Kind::Deleted),
                    id,
                })
            })
            .collect();

        changed.sort_by(|one, other| one.file.cmp(&other.file));

        Ok(changed)
    }
}
