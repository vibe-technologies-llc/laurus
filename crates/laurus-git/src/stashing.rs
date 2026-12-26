use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
};

use gix::{
    ObjectId,
    bstr::ByteSlice,
    index::entry::Flags,
    merge::{blob::builtin_driver::text::Labels, tree::TreatAsUnresolved},
    refs::{
        FullName, Target,
        transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog},
    },
};

use crate::{
    Head, Id, Repository,
    changes::Kind,
    committing::{Written, kept_in},
    discarding::Reset,
    error::{Doing, Done, Error, Result},
    history::Changed,
    merging::conflicts_in,
    replacing::{linked_to, written_with_the_mode_of},
};

pub(crate) const STASHED: &str = "refs/stash";
const LOCK_OF_THE_STASH: &str = "refs/stash.lock";
const LOG_OF_THE_STASH: &str = "logs/refs/stash";
const MOST_BYTES_OF_THE_LOG: u64 = 8 << 20;
const HEX_OF_AN_ID: usize = 40;
const NO_BRANCH: &str = "(no branch)";
const TYPED: &str = "On ";
const UNTYPED: &str = "WIP on ";
const BASE: &str = "base";
const PUT_ASIDE: &str = "put aside";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aside {
    pub id: Id,
    pub branch: Option<String>,
    pub message: String,
    pub seconds: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakenBack {
    Whole,
    Conflicted { files: Vec<String> },
}

fn told_in(said: &str) -> (Option<String>, String) {
    said.strip_prefix(TYPED)
        .or_else(|| said.strip_prefix(UNTYPED))
        .and_then(|rest| rest.split_once(": "))
        .map_or_else(
            || (None, said.to_owned()),
            |(branch, message)| {
                (
                    (branch != NO_BRANCH).then(|| branch.to_owned()),
                    message.to_owned(),
                )
            },
        )
}

fn one_line(message: &str) -> String {
    message
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn without_line(log: &[u8], id: &[u8]) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    let new_of = |line: &[u8]| {
        line.get(HEX_OF_AN_ID + 1..=2 * HEX_OF_AN_ID)
            .map(<[u8]>::to_vec)
    };

    let mut lines: Vec<Vec<u8>> = log
        .split_inclusive(|&byte| byte == b'\n')
        .map(<[u8]>::to_vec)
        .collect();

    let at = lines
        .iter()
        .rposition(|line| new_of(line).is_some_and(|new| new == id))?;

    let before = at
        .checked_sub(1)
        .and_then(|before| new_of(&lines[before]))
        .unwrap_or_else(|| vec![b'0'; HEX_OF_AN_ID]);

    lines.remove(at);

    if let Some(after) = lines.get_mut(at)
        && after.len() >= HEX_OF_AN_ID
        && before.len() == HEX_OF_AN_ID
    {
        after[..HEX_OF_AN_ID].copy_from_slice(&before);
    }

    let newest = lines.last().and_then(|line| new_of(line));

    Some((lines.concat(), newest))
}

fn stashed_name() -> Result<FullName> {
    FullName::try_from(STASHED).map_err(|_| Error::NotABranchName {
        name: STASHED.to_owned(),
    })
}

fn wrote(path: &Path) -> impl Fn(io::Error) -> Error {
    let path = path.to_owned();

    move |source| Error::Write {
        path: path.clone(),
        source,
    }
}

impl Repository {
    fn log_of_the_stash(&self) -> PathBuf {
        self.git.common_dir().join(LOG_OF_THE_STASH)
    }

    fn bytes_of_the_log(&self) -> Result<Vec<u8>> {
        let path = self.log_of_the_stash();
        let read = |source| Error::Read {
            path: path.clone(),
            source,
        };

        let mut bytes = Vec::new();

        match File::open(&path) {
            Ok(file) => file
                .take(MOST_BYTES_OF_THE_LOG + 1)
                .read_to_end(&mut bytes)
                .map_err(read)?,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(bytes),
            Err(source) => return Err(read(source)),
        };

        if bytes.len() as u64 > MOST_BYTES_OF_THE_LOG {
            return Err(read(ErrorKind::FileTooLarge.into()));
        }

        Ok(bytes)
    }

    pub fn aside(&self) -> Result<Vec<Aside>> {
        let Some(stash) = self
            .git
            .try_find_reference(STASHED)
            .doing(Doing::ReadingHistory)?
        else {
            return Ok(Vec::new());
        };

        self.bytes_of_the_log()?;

        let mut log = stash.log_iter();

        let lines = log
            .all()
            .map_err(gix::Error::from_error)
            .doing(Doing::ReadingHistory)?;

        let mut aside = Vec::new();

        for line in lines.into_iter().flatten() {
            let line = line
                .map_err(gix::Error::from_error)
                .doing(Doing::ReadingHistory)?;

            let (branch, message) = told_in(&line.message.to_str_lossy());

            aside.push(Aside {
                id: Id(line.new_oid()),
                branch,
                message,
                seconds: line.signature.seconds(),
            });
        }

        aside.reverse();

        Ok(aside)
    }

    fn is_put_aside(&self, id: Id) -> Result<()> {
        if self.aside()?.iter().any(|aside| aside.id == id) {
            Ok(())
        } else {
            Err(Error::NotPutAside { id: id.to_string() })
        }
    }

    pub fn puts_aside(&self, files: &[String], message: &str) -> Result<Id> {
        let reset = self.planned_reset(files)?;

        self.has_an_author()?;

        let id = self.keeps_aside(&reset, message)?;

        self.resets(&reset)?;

        Ok(id)
    }

    fn keeps_aside(&self, reset: &Reset, message: &str) -> Result<Id> {
        let head = self.head_commit()?.ok_or(Error::NoCommits)?;
        let head_tree = self.head_tree()?;
        let index = self.index()?;

        let (tracked, untracked): (Vec<String>, Vec<String>) =
            reset.files().into_iter().partition(|file| {
                index.entry_by_path(file.as_str().into()).is_some()
                    || reset.head.entry_by_path(file.as_str().into()).is_some()
            });

        let mut staged = self.git.edit_tree(head_tree).doing(Doing::ReadingATree)?;

        for file in &tracked {
            let entry = index
                .entry_by_path(file.as_str().into())
                .filter(|entry| !entry.flags.contains(Flags::INTENT_TO_ADD))
                .and_then(|entry| Some((entry.id, entry.mode.to_tree_entry_mode()?)));

            match entry {
                Some((id, mode)) => staged.upsert(file.as_str(), mode.kind(), id),
                None => staged.remove(file.as_str()),
            }
            .doing(Doing::WritingATree)?;
        }

        let staged = staged.write().doing(Doing::WritingATree)?.detach();
        let worked = self.stages(head_tree, &tracked, &index)?.tree;
        let loose = if untracked.is_empty() {
            None
        } else {
            let empty = ObjectId::empty_tree(self.git.object_hash());

            Some(self.stages(empty, &untracked, &index)?.tree)
        };

        let branch = match self.head()? {
            Head::Branch(name) | Head::Unborn(name) => name,
            Head::Detached(_) => NO_BRANCH.to_owned(),
        };
        let subject = format!("{} {}", Id(head).short(), self.commit(Id(head))?.summary);
        let said = match one_line(message).as_str() {
            "" => format!("{UNTYPED}{branch}: {subject}"),
            typed => format!("{TYPED}{branch}: {typed}"),
        };

        let written = |message: String, tree: ObjectId, parents: Vec<ObjectId>| {
            self.git
                .new_commit(message, tree, parents)
                .map(|commit| commit.id)
                .doing(Doing::Committing)
        };

        let indexed = written(
            format!("index on {branch}: {subject}\n"),
            staged,
            vec![head],
        )?;
        let mut parents = vec![head, indexed];

        if let Some(loose) = loose {
            parents.push(written(
                format!("untracked files on {branch}: {subject}\n"),
                loose,
                Vec::new(),
            )?);
        }

        let id = written(format!("{said}\n"), worked, parents)?;

        self.git
            .edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        mode: RefLog::AndReference,
                        force_create_reflog: true,
                        message: said.into(),
                    },
                    expected: PreviousValue::Any,
                    new: Target::Object(id),
                },
                name: stashed_name()?,
                deref: false,
            })
            .doing(Doing::MovingAReference)?;

        Ok(Id(id))
    }

    pub fn takes_back(&self, id: Id) -> Result<TakenBack> {
        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        self.is_put_aside(id)?;

        let commit = self
            .git
            .find_commit(id.0)
            .map_err(|_| Error::NotPutAside { id: id.to_string() })?;
        let parents: Vec<ObjectId> = commit.parent_ids().map(gix::Id::detach).collect();

        let [base, _, rest @ ..] = parents.as_slice() else {
            return Err(Error::NotPutAside { id: id.to_string() });
        };

        let theirs = self.tree_of_commit(id.0)?;
        let base = self.tree_of_commit(*base)?;
        let ours = self.head_tree()?;

        let result = if base == ours {
            theirs
        } else {
            let branch = self.head()?;
            let labels = Labels {
                ancestor: Some(BASE.into()),
                current: branch.branch().map(Into::into),
                other: Some(PUT_ASIDE.into()),
            };
            let options = self.git.tree_merge_options().doing(Doing::Merging)?;

            let mut merged = self
                .git
                .merge_trees(base, ours, theirs, labels, options)
                .doing(Doing::Merging)?;

            if merged.has_unresolved_conflicts(TreatAsUnresolved::git()) {
                let state = merged
                    .index(TreatAsUnresolved::git(), None)
                    .doing(Doing::Merging)?;
                let index = gix::index::File::from_state(state, self.git.index_path());

                return Ok(TakenBack::Conflicted {
                    files: conflicts_in(&index),
                });
            }

            merged.tree.write().doing(Doing::WritingATree)?.detach()
        };

        let changed = self.changed_between(Some(ours), result)?;
        let loose = match rest.first() {
            Some(untracked) => {
                let tree = self.tree_of_commit(*untracked)?;

                self.changed_between(None, tree)?
            }

            None => Vec::new(),
        };

        self.writes_back(result, &changed, &loose)?;
        self.drops_aside(id.0)?;

        let touched: Vec<String> = changed
            .iter()
            .chain(&loose)
            .map(|changed| changed.file.clone())
            .collect();

        self.minds_locks(Some(&touched));

        Ok(TakenBack::Whole)
    }

    fn writes_back(&self, result: ObjectId, changed: &[Changed], loose: &[Changed]) -> Result<()> {
        let mut after = self
            .git
            .index_from_tree(&result)
            .doing(Doing::ReadingATree)?;
        let in_the_way = |file: &str| Error::WouldWriteOver {
            file: file.to_owned(),
        };

        if let Some(taken) = loose
            .iter()
            .find(|loose| after.entry_by_path(loose.file.as_str().into()).is_some())
        {
            return Err(in_the_way(&taken.file));
        }

        self.is_clear_for(changed, loose)?;

        let listed: Vec<(&str, Written)> = loose
            .iter()
            .filter_map(|loose| {
                let (id, mode) = loose.id.zip(loose.mode)?;

                Some((
                    loose.file.as_str(),
                    Written {
                        kind: mode.kind(),
                        id,
                        stat: Default::default(),
                    },
                ))
            })
            .collect();

        kept_in(
            &mut after,
            listed.iter().map(|(file, written)| (*file, Some(written))),
        );

        let mut marks = self.marks_within(&after)?;
        let (gone, written): (Vec<&Changed>, Vec<&Changed>) = changed
            .iter()
            .chain(loose)
            .partition(|changed| changed.id.is_none());

        for gone in gone {
            self.takes_away(&self.path_of(&gone.file), self.root())?;
        }

        for changed in &written {
            self.empties_the_folder_at(&changed.file)?;
            self.writes(changed, &mut marks)?;
        }

        drop(marks);

        let added = changed
            .iter()
            .filter(|changed| changed.kind == Kind::Added)
            .filter_map(|changed| {
                self.written_as(changed)
                    .map(|written| written.map(|written| (changed.file.as_str(), written)))
                    .transpose()
            })
            .collect::<Result<Vec<(&str, Written)>>>()?;
        let mut index = self.index()?;

        kept_in(
            &mut index,
            added.iter().map(|(file, written)| (*file, Some(written))),
        );
        self.keeps(&mut index)
    }

    fn is_clear_for(&self, changed: &[Changed], loose: &[Changed]) -> Result<()> {
        let touched: BTreeSet<&str> = changed
            .iter()
            .chain(loose)
            .map(|changed| changed.file.as_str())
            .collect();

        for file in &touched {
            self.stays_inside(file)?;
        }

        let local = self.changes_that_would_be_lost()?;
        let lying: Vec<_> = local
            .iter()
            .filter(|change| touched.contains(change.file.as_str()))
            .collect();

        let uncommitted = lying
            .iter()
            .filter(|change| change.kind.is_tracked())
            .count();

        if uncommitted > 0 {
            return Err(Error::Uncommitted { count: uncommitted });
        }

        let in_the_way = |file: &str| Error::WouldWriteOver {
            file: file.to_owned(),
        };

        if let Some(change) = lying.first() {
            return Err(in_the_way(&change.file));
        }

        let gone: BTreeSet<&str> = changed
            .iter()
            .filter(|changed| changed.id.is_none())
            .map(|changed| changed.file.as_str())
            .collect();
        let head_tree = self.head_tree()?;
        let head = self
            .git
            .index_from_tree(&head_tree)
            .doing(Doing::ReadingATree)?;

        for changed in changed.iter().chain(loose) {
            if changed.id.is_none() {
                continue;
            }

            let is_ignored_there = head.entry_by_path(changed.file.as_str().into()).is_none()
                && fs::symlink_metadata(self.path_of(&changed.file))
                    .is_ok_and(|there| !there.is_dir());

            if is_ignored_there {
                return Err(in_the_way(&changed.file));
            }

            self.is_clear_to_write(&changed.file, &gone)?;
        }

        Ok(())
    }

    pub fn forgets_aside(&self, id: Id) -> Result<()> {
        self.is_put_aside(id)?;
        self.drops_aside(id.0)
    }

    fn drops_aside(&self, id: ObjectId) -> Result<()> {
        let common = self.git.common_dir();
        let lock = common.join(LOCK_OF_THE_STASH);
        let failed = wrote(&lock);

        let taken = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock)
            .map_err(&failed)?;

        let dropped = self.drops_from_the_log(id, taken, &lock);

        if !matches!(dropped, Ok(true)) {
            fs::remove_file(&lock).ok();
        }

        if let Ok(false) = dropped {
            self.git
                .edit_reference(RefEdit {
                    change: Change::Delete {
                        expected: PreviousValue::Any,
                        log: RefLog::AndReference,
                    },
                    name: stashed_name()?,
                    deref: false,
                })
                .doing(Doing::MovingAReference)?;
        }

        dropped.map(drop)
    }

    fn drops_from_the_log(&self, id: ObjectId, mut lock: File, locked: &Path) -> Result<bool> {
        let log = self.log_of_the_stash();
        let (rest, newest) = without_line(
            &self.bytes_of_the_log()?,
            id.to_hex().to_string().as_bytes(),
        )
        .ok_or_else(|| Error::NotPutAside { id: id.to_string() })?;

        let Some(newest) = newest else {
            return Ok(false);
        };

        let log = linked_to(&log)?;

        written_with_the_mode_of(&log, &log, &rest)?;

        lock.write_all(&newest)
            .and_then(|()| lock.write_all(b"\n"))
            .and_then(|()| lock.sync_all())
            .map_err(wrote(locked))?;
        drop(lock);

        fs::rename(locked, self.git.common_dir().join(STASHED)).map_err(wrote(locked))?;

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{told_in, without_line};

    const ZERO: &str = "0000000000000000000000000000000000000000";

    fn line(before: &str, after: &str) -> String {
        format!("{before} {after} a <a@b> 0 +0000\tsaid\n")
    }

    #[test]
    fn a_line_taken_out_of_the_log_leaves_the_next_one_following_the_one_before() {
        let [one, two, three] = ["1", "2", "3"].map(|digit| digit.repeat(40));

        let log = [line(ZERO, &one), line(&one, &two), line(&two, &three)].concat();

        let (rest, newest) = without_line(log.as_bytes(), two.as_bytes()).expect("there");

        assert_eq!(
            String::from_utf8(rest).expect("text"),
            [line(ZERO, &one), line(&one, &three)].concat()
        );
        assert_eq!(newest.expect("one left"), three.as_bytes());

        let (rest, newest) =
            without_line(line(ZERO, &one).as_bytes(), one.as_bytes()).expect("there");

        assert!(rest.is_empty());
        assert_eq!(newest, None);
        assert_eq!(without_line(log.as_bytes(), ZERO.as_bytes()), None);
    }

    #[test]
    fn what_git_says_of_what_it_put_aside_is_told_apart() {
        assert_eq!(
            told_in("WIP on main: 1234567 Begin"),
            (Some("main".to_owned()), "1234567 Begin".to_owned())
        );
        assert_eq!(
            told_in("On (no branch): half a lamp"),
            (None, "half a lamp".to_owned())
        );
        assert_eq!(told_in("odd"), (None, "odd".to_owned()));
    }
}
