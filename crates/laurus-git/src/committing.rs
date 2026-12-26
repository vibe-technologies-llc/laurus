use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Component, Path},
};

use gix::{
    ObjectId,
    bstr::{BStr, ByteSlice},
    fs::SharedPermissions,
    index::{
        File as Index,
        entry::{Flags, Mode, Stat},
        fs::Metadata,
    },
    objs::tree::EntryKind,
    refs::{
        FullName, Target,
        transaction::{Change, LogChange, PreviousValue, RefEdit},
    },
};

use crate::{
    Id, Repository,
    error::{Doing, Done, Error, Result},
    large::{Marks, Taken},
};

pub(crate) struct Written {
    pub kind: EntryKind,
    pub id: ObjectId,
    pub stat: Stat,
}

pub(crate) struct Staged {
    pub tree: ObjectId,
    pub written: Vec<(String, Option<Written>)>,
}

impl Staged {
    fn entries(&self) -> impl Iterator<Item = (&str, Option<&Written>)> {
        self.written
            .iter()
            .map(|(file, blob)| (file.as_str(), blob.as_ref()))
    }
}

pub(crate) fn leads_out(file: &str) -> bool {
    Path::new(file)
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
        || file
            .split('/')
            .any(|part| part.eq_ignore_ascii_case(".git"))
}

pub(crate) fn refuses_what_leads_out(files: &[String]) -> Result<()> {
    match files.iter().find(|file| leads_out(file)) {
        Some(file) => Err(Error::LeadsOut { file: file.clone() }),
        None => Ok(()),
    }
}

pub(crate) fn stat_of(path: &Path) -> Result<Stat> {
    let read = |source| Error::Read {
        path: path.to_owned(),
        source,
    };

    let metadata = Metadata::from_path_no_follow(path).map_err(read)?;

    Ok(Stat::from_fs(&metadata).unwrap_or_default())
}

pub(crate) const fn mode_of(kind: EntryKind) -> Mode {
    match kind {
        EntryKind::BlobExecutable => Mode::FILE_EXECUTABLE,
        EntryKind::Link => Mode::SYMLINK,
        EntryKind::Tree => Mode::DIR,
        EntryKind::Commit => Mode::COMMIT,
        EntryKind::Blob => Mode::FILE,
    }
}

pub(crate) fn kept_in<'a>(
    index: &mut Index,
    files: impl IntoIterator<Item = (&'a str, Option<&'a Written>)>,
) {
    let mut gone: BTreeSet<&BStr> = BTreeSet::new();
    let mut added: Vec<(&BStr, &Written)> = Vec::new();

    for (file, written) in files {
        let path: &BStr = file.into();

        match (index.entry_index_by_path(path), written) {
            (Ok(at), Some(written)) => {
                let entry = &mut index.entries_mut()[at];

                entry.id = written.id;
                entry.stat = written.stat;
                entry.mode = mode_of(written.kind);
            }

            (Err(_), Some(written)) => added.push((path, written)),

            (Ok(_), None) => {
                gone.insert(path);
            }

            (Err(_), None) => {}
        }
    }

    if !gone.is_empty() {
        index.remove_entries(|_, at, _| gone.contains(at));
    }

    if added.is_empty() {
        return;
    }

    added.sort_unstable_by_key(|(path, _)| *path);
    added.dedup_by_key(|(path, _)| *path);

    for (path, written) in added {
        index.dangerously_push_entry(
            written.stat,
            written.id,
            Flags::empty(),
            mode_of(written.kind),
            path,
        );
    }

    index.sort_entries();
}

impl Repository {
    pub fn commit_files(&self, files: &[String], message: &str) -> Result<Id> {
        let message = message.trim();

        if files.is_empty() {
            return Err(Error::NothingChosen);
        }

        if message.is_empty() {
            return Err(Error::NoMessage);
        }

        refuses_what_leads_out(files)?;

        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        self.has_an_author()?;

        let base = self.head_tree()?;
        let mut index = self.index()?;

        let staged = self.stages(base, files, &index)?;

        if staged.tree == base {
            return Err(Error::NothingChanged);
        }

        self.follows_what_is_staged(&staged, &index)?;

        let parents: Vec<ObjectId> = self.head_commit()?.into_iter().collect();
        let id = self
            .git
            .commit("HEAD", format!("{message}\n"), staged.tree, parents)
            .doing(Doing::Committing)?
            .detach();

        kept_in(&mut index, staged.entries());
        self.keeps(&mut index)?;
        self.minds_locks(Some(files));

        Ok(Id(id))
    }

    pub fn mends(&self, files: &[String], message: &str) -> Result<Id> {
        refuses_what_leads_out(files)?;

        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        let last = self.head_commit()?.ok_or(Error::NoCommits)?;
        let commit = self.git.find_commit(last).doing(Doing::ReadingHistory)?;
        let parents: Vec<ObjectId> = commit.parent_ids().map(gix::Id::detach).collect();

        if parents.len() > 1 {
            return Err(Error::MendsAMerge);
        }

        if let Some(branch) = self.remote_branch_holding(last)? {
            return Err(Error::OnTheRemote { branch });
        }

        self.has_an_author()?;

        let was = commit.message_raw_sloppy().to_str_lossy().into_owned();
        let message = match message.trim() {
            "" => was.trim_end(),
            typed => typed,
        };

        if message.is_empty() {
            return Err(Error::NoMessage);
        }

        let base = self.head_tree()?;
        let mut index = self.index()?;

        let staged = self.stages(base, files, &index)?;

        if staged.tree == base && message.trim() == was.trim() {
            return Err(Error::NothingChanged);
        }

        let before = match parents.first() {
            Some(parent) => self.tree_of_commit(*parent)?,
            None => ObjectId::empty_tree(self.git.object_hash()),
        };

        if staged.tree != base && staged.tree == before {
            return Err(Error::LeftEmpty);
        }

        self.follows_what_is_staged(&staged, &index)?;

        let author = commit.author().doing(Doing::ReadingHistory)?;
        let committer = self
            .git
            .committer()
            .ok_or(Error::NoAuthor)?
            .doing(Doing::ReadingTheConfiguration)?;
        let message = format!("{message}\n");

        let id = self
            .git
            .new_commit_as(committer, author, &message, staged.tree, parents)
            .doing(Doing::Committing)?
            .id;

        self.moves_the_head(
            last,
            id,
            &format!(
                "commit (amend): {}",
                message.lines().next().unwrap_or_default()
            ),
        )?;

        kept_in(&mut index, staged.entries());
        self.keeps(&mut index)?;
        self.minds_locks(Some(files));

        Ok(Id(id))
    }

    fn moves_the_head(&self, from: ObjectId, to: ObjectId, said: &str) -> Result<()> {
        let head = FullName::try_from("HEAD").map_err(|_| Error::OnNoBranch)?;

        self.git
            .edit_reference(RefEdit {
                change: Change::Update {
                    log: LogChange {
                        message: said.into(),
                        ..LogChange::default()
                    },
                    expected: PreviousValue::MustExistAndMatch(from.into()),
                    new: Target::Object(to),
                },
                name: head,
                deref: true,
            })
            .doing(Doing::MovingAReference)?;

        Ok(())
    }

    pub(crate) fn tree_of_commit(&self, commit: ObjectId) -> Result<ObjectId> {
        Ok(self
            .git
            .find_commit(commit)
            .doing(Doing::ReadingHistory)?
            .tree_id()
            .doing(Doing::ReadingATree)?
            .detach())
    }

    pub(crate) fn stages(&self, base: ObjectId, files: &[String], index: &Index) -> Result<Staged> {
        let mut editor = self.git.edit_tree(base).doing(Doing::ReadingATree)?;
        let mut written = Vec::with_capacity(files.len());

        let mut marks = self.marks_on_disk(index)?;

        let mut taken = self.takes_large_files(files, &mut marks)?;

        for file in files {
            let blob = match taken.remove(file) {
                Some(taken) => Some(self.pointer_blob_of(&taken)?),
                None => self.blob_of(file, &mut marks)?,
            };

            match &blob {
                Some(blob) => editor.upsert(file.as_str(), blob.kind, blob.id),
                None => editor.remove(file.as_str()),
            }
            .doing(Doing::WritingATree)?;

            written.push((file.clone(), blob));
        }

        let tree = editor.write().doing(Doing::WritingATree)?.detach();

        Ok(Staged { tree, written })
    }

    fn follows_what_is_staged(&self, staged: &Staged, index: &Index) -> Result<()> {
        let mut marks = self.marks_on_disk(index)?;
        let mut gone_to_large_files = Vec::new();

        for (file, blob) in &staged.written {
            if blob.is_some() && marks.is_large(file)? {
                gone_to_large_files.push(file.clone());
            }
        }

        self.follows_all(staged.tree, &gone_to_large_files)
    }

    pub(crate) fn has_an_author(&self) -> Result<()> {
        match self.git.author() {
            None => return Err(Error::NoAuthor),
            Some(author) => author.doing(Doing::ReadingTheConfiguration)?,
        };

        match self.git.committer() {
            None => Err(Error::NoAuthor),
            Some(committer) => committer.doing(Doing::ReadingTheConfiguration).map(drop),
        }
    }

    pub(crate) fn index(&self) -> Result<Index> {
        if self.git.index_path().is_file() {
            return self.git.open_index().doing(Doing::ReadingTheIndex);
        }

        let index = self.git.index_or_empty().doing(Doing::ReadingTheIndex)?;

        Ok(Index::clone(&index))
    }

    pub(crate) fn keeps(&self, index: &mut Index) -> Result<()> {
        index
            .write(Default::default(), SharedPermissions::Umask)
            .doing(Doing::WritingTheIndex)
    }

    pub(crate) fn blob_of(&self, file: &str, marks: &mut Marks<'_>) -> Result<Option<Written>> {
        let path = self.path_of(file);
        let read = |source| Error::Read {
            path: path.clone(),
            source,
        };

        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(source) => return Err(read(source)),
        };

        if metadata.is_file() && marks.is_large(file)? {
            let taken = Taken::from(&self.store(), &path, &metadata)?;

            return self.pointer_blob_of(&taken).map(Some);
        }

        let (kind, bytes) = if metadata.is_symlink() {
            let target = fs::read_link(&path).map_err(read)?;

            (
                EntryKind::Link,
                target.as_os_str().as_encoded_bytes().to_vec(),
            )
        } else if gix::fs::is_executable(&metadata) {
            (EntryKind::BlobExecutable, fs::read(&path).map_err(read)?)
        } else {
            (EntryKind::Blob, fs::read(&path).map_err(read)?)
        };

        let id = self
            .git
            .write_blob(bytes)
            .doing(Doing::WritingABlob)?
            .detach();

        Ok(Some(Written {
            kind,
            id,
            stat: stat_of(&path)?,
        }))
    }
}
