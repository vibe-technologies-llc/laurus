use std::{
    fs,
    io::ErrorKind,
    path::{Component, Path},
};

use gix::{
    ObjectId,
    bstr::BStr,
    fs::SharedPermissions,
    index::{
        File as Index,
        entry::{Flags, Mode, Stat},
        fs::Metadata,
    },
    objs::tree::EntryKind,
};

use crate::{
    Id, Repository,
    error::{Doing, Done, Error, Result},
    large::Marks,
};

pub(crate) struct Written {
    pub kind: EntryKind,
    pub id: ObjectId,
    pub stat: Stat,
}

pub(crate) fn leads_out(file: &str) -> bool {
    Path::new(file)
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
        || file
            .split('/')
            .any(|part| part.eq_ignore_ascii_case(".git"))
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

pub(crate) fn kept_in(index: &mut Index, file: &str, written: Option<&Written>) {
    let path: &BStr = file.into();

    match (index.entry_index_by_path(path), written) {
        (Ok(at), Some(written)) => {
            let entry = &mut index.entries_mut()[at];

            entry.id = written.id;
            entry.stat = written.stat;
            entry.mode = mode_of(written.kind);
        }

        (Err(_), Some(written)) => {
            index.dangerously_push_entry(
                written.stat,
                written.id,
                Flags::empty(),
                mode_of(written.kind),
                path,
            );
            index.sort_entries();
        }

        (Ok(_), None) => index.remove_entries(|_, at, _| at == path),
        (Err(_), None) => {}
    }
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

        if let Some(file) = files.iter().find(|file| leads_out(file)) {
            return Err(Error::LeadsOut { file: file.clone() });
        }

        if self.merging_head()?.is_some() {
            return Err(Error::MergeUnderway);
        }

        self.has_an_author()?;

        let base = self.head_tree()?;
        let mut editor = self.git.edit_tree(base).doing(Doing::ReadingATree)?;
        let mut written = Vec::with_capacity(files.len());
        let mut index = self.index()?;

        let mut marks = self.marks_on_disk(&index)?;

        for file in files {
            let blob = self.blob_of(file, &mut marks)?;

            match &blob {
                Some(blob) => editor.upsert(file.as_str(), blob.kind, blob.id),
                None => editor.remove(file.as_str()),
            }
            .doing(Doing::WritingATree)?;

            written.push((file, blob));
        }

        let tree = editor.write().doing(Doing::WritingATree)?.detach();

        if tree == base {
            return Err(Error::NothingChanged);
        }

        let mut gone_to_large_files = Vec::new();

        for (file, blob) in &written {
            if blob.is_some() && marks.is_large(file)? {
                gone_to_large_files.push((*file).clone());
            }
        }

        self.follows_all(tree, &gone_to_large_files)?;

        let parents: Vec<ObjectId> = self.head_commit()?.into_iter().collect();
        let id = self
            .git
            .commit("HEAD", format!("{message}\n"), tree, parents)
            .doing(Doing::Committing)?
            .detach();

        for (file, blob) in &written {
            kept_in(&mut index, file, blob.as_ref());
        }

        self.keeps(&mut index)?;

        Ok(Id(id))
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
            let kind = if gix::fs::is_executable(&metadata) {
                EntryKind::BlobExecutable
            } else {
                EntryKind::Blob
            };

            return self.large_blob_of(&path, kind).map(Some);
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
