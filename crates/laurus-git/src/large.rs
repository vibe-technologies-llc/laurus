mod batch;
mod caller;
mod carrying;
mod door;
#[cfg(test)]
mod fuzzed;
mod lockable;
mod locks;
mod marks;
mod pointer;
mod reach;
mod store;
mod sweeping;
mod wanted;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs::{self, Metadata},
    io::ErrorKind,
    path::Path,
    time::Duration,
};

use gix::{
    ObjectId, Remote,
    bstr::ByteSlice,
    index::{
        File as Index,
        entry::{Mode, Stage, Stat},
    },
    objs::tree::EntryKind,
    remote::Direction,
};

pub(crate) use self::{
    batch::Bound, door::is_this_machine, marks::Marks, pointer::Pointer, store::Store,
};
use self::{locks::unless_locked_by_others, pointer::BYTES_NO_POINTER_REACHES, store::summed};
pub use self::{
    locks::{Lock, Owner},
    pointer::{Broken, Oid},
    sweeping::Spare,
};
use crate::{
    Repository,
    across::across,
    branches::branch_named,
    changes::{Change, Kind},
    committing::{Written, stat_of},
    diff::Diff,
    error::{Doing, Done, Error, Result},
    is_under,
    merging::Sides,
    moving::written_through,
    progress::Progress,
};

pub(crate) const LOOKS_WHETHER_IT_IS_WANTED_EVERY: Duration = Duration::from_millis(50);
const LONGEST_SILENCE: Duration = Duration::from_secs(60);
const ATTRIBUTES: &str = ".gitattributes";
const GOES_TO_LARGE_FILES: &str = "filter=lfs diff=lfs merge=lfs -text";
const BYTES_HEAVY_IN_GIT: u64 = 50 << 20;
const ANY_NAME: &str = "any";
const OF_A_PATTERN: [char; 6] = ['*', '?', '[', ']', '\\', '"'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    pub file: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heavy {
    pub file: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sort {
    pub extension: String,
    pub files: usize,
    pub bytes: u64,
    pub is_tracked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Large {
    pub missing: Vec<Missing>,
    pub left_out: Vec<Missing>,
    pub broken: Vec<String>,
    pub heavy: Vec<Heavy>,
    pub sorts: Vec<Sort>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fetched {
    pub files: usize,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tracks {
    Extension(String),
    File(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Standing {
    pub differs: bool,
    pub is_whole_in_git: bool,
}

pub(crate) struct Followed {
    pub file: String,
    pub id: ObjectId,
    pub stat: Stat,
    pub mode: Mode,
}

#[derive(Clone, Copy)]
pub(crate) struct Summed {
    stat: Stat,
    bytes: u64,
    pointer: Pointer,
}

pub(crate) struct Taken {
    kind: EntryKind,
    stat: Stat,
    pointer: Pointer,
}

pub fn extension_of(file: &str) -> Option<&str> {
    let name = file.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    let is_plain = extension
        .chars()
        .all(|letter| letter.is_alphanumeric() || letter == '-' || letter == '_');

    (is_plain && !stem.is_empty() && !extension.is_empty()).then_some(extension)
}

fn pattern_of(file: &str) -> String {
    file.chars().fold(String::from("/"), |mut pattern, letter| {
        if letter.is_whitespace() {
            pattern.push_str("[[:space:]]");
        } else {
            if OF_A_PATTERN.contains(&letter) {
                pattern.push('\\');
            }

            pattern.push(letter);
        }

        pattern
    })
}

fn small_file_at(path: &Path, metadata: &Metadata) -> Result<Option<Vec<u8>>> {
    if metadata.len() >= BYTES_NO_POINTER_REACHES || !metadata.is_file() {
        return Ok(None);
    }

    fs::read(path).map(Some).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })
}

fn pointer_at(path: &Path) -> Result<Option<std::result::Result<Pointer, Broken>>> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),

        Err(source) => {
            return Err(Error::Read {
                path: path.to_owned(),
                source,
            });
        }
    };

    Ok(small_file_at(path, &metadata)?
        .map(|bytes| Pointer::read(&bytes))
        .filter(|read| *read != Err(Broken::NoPointer)))
}

fn weighed(bytes: &[u8]) -> Option<u64> {
    Pointer::read(bytes).map_or_else(
        |_| (!bytes.is_empty()).then_some(bytes.len() as u64),
        |pointer| Some(pointer.bytes),
    )
}

pub(crate) const fn is_a_file(mode: Mode) -> bool {
    matches!(mode, Mode::FILE | Mode::FILE_EXECUTABLE)
}

impl Taken {
    pub(crate) fn from(store: &Store, path: &Path, metadata: &Metadata) -> Result<Self> {
        let stat = stat_of(path)?;
        let kind = if gix::fs::is_executable(metadata) {
            EntryKind::BlobExecutable
        } else {
            EntryKind::Blob
        };

        let pointer = match pointer_at(path)? {
            Some(Ok(pointer)) => pointer,

            Some(Err(reason)) => {
                return Err(Error::BrokenPointer {
                    path: path.to_owned(),
                    reason,
                });
            }

            None => store.takes(path)?,
        };

        Ok(Self {
            kind,
            stat,
            pointer,
        })
    }
}

impl Repository {
    pub(crate) fn store(&self) -> Store {
        Store::of(self.git.common_dir())
    }

    pub(crate) fn pointer_of(&self, id: ObjectId) -> Result<Option<Pointer>> {
        if let Some(known) = self.pointers.borrow().get(&id) {
            return Ok(*known);
        }

        let header = self.git.find_header(id).doing(Doing::ReadingABlob)?;

        let pointer = if header.size() < BYTES_NO_POINTER_REACHES && header.kind().is_blob() {
            let blob = self.git.find_blob(id).doing(Doing::ReadingABlob)?;

            Pointer::read(&blob.data).ok()
        } else {
            None
        };

        self.pointers.borrow_mut().insert(id, pointer);

        Ok(pointer)
    }

    fn pointer_to(&self, path: &Path, metadata: &Metadata) -> Result<Pointer> {
        if let Some(bytes) = small_file_at(path, metadata)?
            && let Ok(pointer) = Pointer::read(&bytes)
        {
            return Ok(pointer);
        }

        let stat = stat_of(path)?;

        if let Some(known) = self.sums.borrow().get(path)
            && known.stat == stat
            && known.bytes == metadata.len()
        {
            return Ok(known.pointer);
        }

        let pointer = summed(path)?;

        self.sums.borrow_mut().insert(
            path.to_owned(),
            Summed {
                stat,
                bytes: metadata.len(),
                pointer,
            },
        );

        Ok(pointer)
    }

    pub(crate) fn standing_of(
        &self,
        followed: &Followed,
        metadata: &Metadata,
        index: &Index,
    ) -> Result<Standing> {
        let path = self.path_of(&followed.file);
        let options = self
            .git
            .stat_options()
            .doing(Doing::ReadingTheConfiguration)?;
        let stat = stat_of(&path)?;

        let is_as_written =
            stat.matches(&followed.stat, options) && !stat.is_racy(index.timestamp(), options);
        let is_executable = gix::fs::is_executable(metadata);
        let is_moded = cfg!(unix) && is_executable != (followed.mode == Mode::FILE_EXECUTABLE);

        if let Some(pointer) = self.pointer_of(followed.id)? {
            return Ok(Standing {
                differs: is_moded || !is_as_written && self.pointer_to(&path, metadata)? != pointer,
                is_whole_in_git: false,
            });
        }

        let is_the_same = is_as_written || {
            let size = self
                .git
                .find_header(followed.id)
                .doing(Doing::ReadingABlob)?
                .size();

            size == metadata.len() && self.raw_id_of(&path, size)? == followed.id
        };

        Ok(Standing {
            differs: is_moded || !is_the_same,
            is_whole_in_git: is_the_same && metadata.len() > 0,
        })
    }

    fn raw_id_of(&self, path: &Path, bytes: u64) -> Result<ObjectId> {
        let mut file = fs::File::open(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;

        gix::objs::compute_stream_hash(
            self.git.object_hash(),
            gix::objs::Kind::Blob,
            &mut file,
            bytes,
            &mut gix::progress::Discard,
            &std::sync::atomic::AtomicBool::new(false),
        )
        .doing(Doing::ReadingABlob)
    }

    pub(crate) fn takes_large_files(
        &self,
        files: &[String],
        marks: &mut Marks<'_>,
    ) -> Result<BTreeMap<String, Taken>> {
        let mut large = Vec::new();

        for file in files {
            let path = self.path_of(file);

            if let Ok(metadata) = fs::symlink_metadata(&path)
                && metadata.is_file()
                && marks.is_large(file)?
            {
                large.push((file, path, metadata));
            }
        }

        let store = self.store();
        let taken = across(&large, |(_, path, metadata)| {
            Taken::from(&store, path, metadata)
        })?;

        Ok(large
            .into_iter()
            .zip(taken)
            .map(|((file, ..), taken)| (file.clone(), taken))
            .collect())
    }

    pub(crate) fn pointer_blob_of(&self, taken: &Taken) -> Result<Written> {
        let id = self
            .git
            .write_blob(taken.pointer.written())
            .doing(Doing::WritingABlob)?
            .detach();

        Ok(Written {
            kind: taken.kind,
            id,
            stat: taken.stat,
        })
    }

    pub(crate) fn follows_all(&self, committed: ObjectId, written: &[String]) -> Result<()> {
        let index = self
            .git
            .index_from_tree(&committed)
            .doing(Doing::ReadingATree)?;
        let mut marks = self.marks_within(&index)?;

        for file in written {
            if !marks.is_large(file)? {
                return Err(Error::NotTrackedInTheCommit { file: file.clone() });
            }
        }

        Ok(())
    }

    pub(crate) fn large_among(
        &self,
        index: &Index,
        changes: &[Change],
        on_disk: &BTreeMap<String, u64>,
        within: &str,
        marks: &mut Marks<'_>,
    ) -> Result<Large> {
        let mut large = Large::default();
        let wanted = self.wanted_large_files()?;
        let mut sorts: BTreeMap<String, (usize, u64)> = BTreeMap::new();

        let mut counts = |file: &str, bytes: u64| {
            if let Some(extension) = extension_of(file) {
                let (files, whole) = sorts.entry(extension.to_owned()).or_default();

                *files += 1;
                *whole += bytes;
            }
        };

        for entry in index.entries() {
            let file = entry.path(index).to_str_lossy();

            if entry.stage() != Stage::Unconflicted
                || !is_a_file(entry.mode)
                || !is_under(within, &file)
            {
                continue;
            }

            let followed = on_disk.get(&*file).copied();
            let mut bytes = followed.unwrap_or_else(|| u64::from(entry.stat.size));

            if followed.is_some_and(|bytes| bytes < BYTES_NO_POINTER_REACHES)
                && self.pointer_of(entry.id)?.is_some()
            {
                match pointer_at(&self.path_of(&file))? {
                    Some(Ok(pointer)) => {
                        bytes = pointer.bytes;

                        let lacked = if wanted.has(&file) {
                            &mut large.missing
                        } else {
                            &mut large.left_out
                        };

                        lacked.push(Missing {
                            file: file.clone().into_owned(),
                            bytes,
                        });
                    }

                    Some(Err(_)) => large.broken.push(file.clone().into_owned()),
                    None => {}
                }
            }

            counts(&file, bytes);
        }

        for change in changes {
            if change.kind == Kind::Deleted {
                continue;
            }

            let Ok(metadata) = fs::symlink_metadata(self.path_of(&change.file)) else {
                continue;
            };

            if change.kind == Kind::Untracked {
                counts(&change.file, metadata.len());
            }

            if metadata.is_file()
                && metadata.len() >= BYTES_HEAVY_IN_GIT
                && !marks.is_large(&change.file)?
            {
                large.heavy.push(Heavy {
                    file: change.file.clone(),
                    bytes: metadata.len(),
                });
            }
        }

        for (extension, (files, bytes)) in sorts {
            let named = if within.is_empty() {
                format!("{ANY_NAME}.{extension}")
            } else {
                format!("{within}/{ANY_NAME}.{extension}")
            };

            large.sorts.push(Sort {
                is_tracked: marks.is_large(&named)?,
                extension,
                files,
                bytes,
            });
        }

        Ok(large)
    }

    pub fn attributes_file(&self) -> String {
        if self.within.is_empty() {
            ATTRIBUTES.to_owned()
        } else {
            format!("{}/{ATTRIBUTES}", self.within)
        }
    }

    pub fn track(&self, tracks: &[Tracks]) -> Result<()> {
        let path = self.path_of(&self.attributes_file());

        let mut text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            Err(source) => return Err(Error::Read { path, source }),
        };

        let before = text.len();

        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }

        for tracks in tracks {
            let pattern = match tracks {
                Tracks::Extension(extension) => format!("*.{extension}"),

                Tracks::File(file) => {
                    let inside = if self.within.is_empty() {
                        file.as_str()
                    } else {
                        file.strip_prefix(&self.within)
                            .and_then(|rest| rest.strip_prefix('/'))
                            .ok_or_else(|| Error::LeadsOut { file: file.clone() })?
                    };

                    pattern_of(inside)
                }
            };
            let line = format!("{pattern} {GOES_TO_LARGE_FILES}");

            if !text.lines().any(|known| known.trim() == line) {
                writeln!(text, "{line}").ok();
            }
        }

        if text.len() == before {
            return Ok(());
        }

        written_through(&path, text.as_bytes(), false)
    }

    pub(crate) fn compared(&self, before: &[u8], after: &[u8]) -> Diff {
        let now = Pointer::read(after);

        if now.is_err() && Pointer::read(before).is_err() {
            return Diff::between(before, after);
        }

        Diff::Large {
            before: weighed(before),
            after: weighed(after),
            is_here: now.is_ok_and(|pointer| self.store().has(&pointer)) || now.is_err(),
        }
    }

    pub(crate) fn compared_on_disk(&self, file: &str, before: &[u8]) -> Result<Option<Diff>> {
        let path = self.path_of(file);
        let index = self.index()?;

        if !self.marks_on_disk(&index)?.is_large(file)? {
            return Ok(None);
        }

        let (after, is_here) = match pointer_at(&path)? {
            Some(Ok(pointer)) => (Some(pointer.bytes), pointer.bytes == 0),
            _ => (
                fs::metadata(&path).ok().map(|metadata| metadata.len()),
                true,
            ),
        };

        Ok(Some(Diff::Large {
            before: weighed(before),
            after,
            is_here,
        }))
    }

    pub fn diff_in_conflict(&self, file: &str) -> Result<Diff> {
        let Sides { ours, theirs, .. } = self.sides_of(file)?;

        Ok(self.compared(
            ours.as_deref().unwrap_or_default(),
            theirs.as_deref().unwrap_or_default(),
        ))
    }

    fn lacking_between(&self, from: Option<ObjectId>, to: ObjectId) -> Result<Vec<Pointer>> {
        let index = self.git.index_from_tree(&to).doing(Doing::ReadingATree)?;
        let mut marks = self.marks_within(&index)?;
        let store = self.store();
        let wanted = self.wanted_large_files()?;
        let mut lacking = BTreeSet::new();

        for changed in self.changed_between(from, to)? {
            if let (Some(id), Some(mode)) = (changed.id, changed.mode)
                && mode.is_blob()
                && wanted.has(&changed.file)
                && marks.is_large(&changed.file)?
                && let Some(pointer) = self.pointer_of(id)?
                && !store.has(&pointer)
            {
                lacking.insert(pointer);
            }
        }

        Ok(lacking.into_iter().collect())
    }

    fn brings(&self, wanted: &[Pointer], remote: &Remote<'_>, progress: &Progress) -> Result<()> {
        let branch = branch_named(&self.branch_on()?)?.as_bstr().to_string();
        let mut reached = self.reaches(remote, Bound::Here, progress)?;

        let lacking =
            self.carries_large_files(wanted, &mut reached, &branch, Bound::Here, progress)?;

        match lacking.len() {
            0 => Ok(()),
            count => Err(Error::LackedByTheRemote { count }),
        }
    }

    fn brings_from_its_remote(&self, wanted: &[Pointer], progress: &Progress) -> Result<()> {
        if wanted.is_empty() {
            return Ok(());
        }

        let branch = branch_named(&self.branch_on()?)?;
        let remote = self.remote_for(&branch, Direction::Fetch)?;

        self.brings(wanted, &remote, progress)
    }

    pub(crate) fn readies_a_merge(
        &self,
        theirs: ObjectId,
        remote: Option<&Remote<'_>>,
        progress: &Progress,
    ) -> Result<()> {
        let tree_of = |commit: ObjectId| {
            Ok(self
                .git
                .find_commit(commit)
                .doing(Doing::ReadingHistory)?
                .tree_id()
                .doing(Doing::ReadingATree)?
                .detach())
        };
        let base = match self.head_commit()? {
            Some(ours) => self
                .git
                .merge_bases_many(ours, &[theirs])
                .doing(Doing::ReadingHistory)?
                .first()
                .map(|base| tree_of(base.detach()))
                .transpose()?,
            None => None,
        };

        let wanted = self.lacking_between(base, tree_of(theirs)?)?;

        match remote {
            Some(remote) if !wanted.is_empty() => self.brings(&wanted, remote, progress),
            _ => self.brings_from_its_remote(&wanted, progress),
        }
    }

    fn tip_of_branch(&self, name: &str) -> Result<ObjectId> {
        self.tip_of(&branch_named(name)?)?
            .ok_or_else(|| Error::NoSuchBranch {
                name: name.to_owned(),
            })
    }

    pub fn readies_a_merge_of(&self, name: &str, progress: &Progress) -> Result<()> {
        self.readies_a_merge(self.tip_of_branch(name)?, None, progress)
    }

    pub fn readies_a_switch_to(&self, name: &str, progress: &Progress) -> Result<()> {
        let tree = self
            .git
            .find_commit(self.tip_of_branch(name)?)
            .doing(Doing::ReadingHistory)?
            .tree_id()
            .doing(Doing::ReadingATree)?
            .detach();
        let wanted = self.lacking_between(Some(self.head_tree()?), tree)?;

        self.brings_from_its_remote(&wanted, progress)
    }

    pub fn fetch_large_files(&self, progress: &Progress) -> Result<Fetched> {
        let mut index = self.index()?;

        let followed = {
            let mut marks = self.marks_on_disk(&index)?;

            self.followed_in(&mut index.clone(), "", &mut marks)?
        };
        let (store, root) = (self.store(), self.root());
        let chosen = self.wanted_large_files()?;

        let mut pointers = Vec::new();
        let mut broken = None;

        for (followed, metadata) in followed {
            if metadata.len() >= BYTES_NO_POINTER_REACHES || self.pointer_of(followed.id)?.is_none()
            {
                continue;
            }

            let path = self.path_of(&followed.file);

            match pointer_at(&path)? {
                Some(Ok(pointer)) => pointers.push((followed.file, pointer)),

                Some(Err(reason)) => {
                    broken.get_or_insert(Error::BrokenPointer { path, reason });
                }

                None => {}
            }
        }

        let wanted: BTreeSet<Pointer> = pointers
            .iter()
            .filter(|(file, _)| chosen.has(file))
            .map(|(_, pointer)| *pointer)
            .filter(|pointer| !store.has(pointer))
            .collect();
        let wanted: Vec<Pointer> = wanted.into_iter().collect();
        let brought = self.brings_from_its_remote(&wanted, progress);

        let mut fetched = Fetched::default();

        for (file, _) in &pointers {
            self.stays_inside(file)?;
        }

        let given = across(&pointers, |(file, pointer)| {
            let path = root.join(file);

            if pointer_at(&path)? != Some(Ok(*pointer)) {
                return Ok(None);
            }

            let is_executable =
                fs::metadata(&path).is_ok_and(|metadata| gix::fs::is_executable(&metadata));

            store
                .gives(pointer, &path, is_executable)?
                .then(|| stat_of(&path))
                .transpose()
        })?;

        for ((file, pointer), stat) in pointers.iter().zip(given) {
            let Some(stat) = stat else {
                continue;
            };

            if let Ok(at) = index.entry_index_by_path(file.as_str().into()) {
                index.entries_mut()[at].stat = stat;
            }

            fetched.files += 1;
            fetched.bytes += pointer.bytes;
        }

        if fetched.files > 0 {
            self.keeps(&mut index)?;
        }

        self.minds_locks(None);

        brought?;

        broken.map_or(Ok(fetched), Err)
    }

    pub(crate) fn sends_large_files(
        &self,
        commits: &[ObjectId],
        remote: &Remote<'_>,
        branch: &str,
        progress: &Progress,
    ) -> Result<()> {
        let index = self.index()?;
        let mut marks = self.marks_on_disk(&index)?;
        let mut touched = BTreeSet::new();
        let mut named = BTreeSet::new();
        let mut is_any_large = false;

        for commit in commits {
            let (tree, parent) = self.trees_of(crate::Id(*commit))?;

            for changed in self.changed_between(parent, tree)? {
                if let (Some(id), Some(mode)) = (changed.id, changed.mode)
                    && mode.is_blob()
                    && let Some(pointer) = self.pointer_of(id)?
                    && pointer.bytes > 0
                {
                    named.insert(pointer);
                }

                is_any_large = is_any_large || marks.is_large(&changed.file)?;
                touched.insert(changed.file);
            }
        }

        if named.is_empty() && !is_any_large {
            return Ok(());
        }

        let mut reached = match self.reaches(remote, Bound::There, progress) {
            Err(error) if named.is_empty() && !matches!(error, Error::Stopped) => {
                tracing::warn!(%error, "the remote would not say what is locked");

                return Ok(());
            }

            reached => reached?,
        };

        unless_locked_by_others(&mut reached, branch, &touched)?;

        let named: Vec<Pointer> = named.into_iter().collect();
        let lacking =
            self.carries_large_files(&named, &mut reached, branch, Bound::There, progress)?;

        match lacking.len() {
            0 => Ok(()),
            count => Err(Error::LackedHere { count }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{extension_of, pattern_of};

    #[test]
    fn a_file_is_of_the_kind_its_last_letters_say() {
        assert_eq!(extension_of("models/rock.v2.glb"), Some("glb"));
        assert_eq!(extension_of("rock.GLB"), Some("GLB"));

        for none in ["rock", ".gitattributes", "a.b/rock", "rock.", "rock.a b"] {
            assert_eq!(extension_of(none), None, "{none}");
        }
    }

    #[test]
    fn a_file_tracked_by_its_name_is_named_so_that_nothing_in_it_is_a_pattern() {
        assert_eq!(pattern_of("models/old rock"), "/models/old[[:space:]]rock");
        assert_eq!(pattern_of("a[1]*"), "/a\\[1\\]\\*");
    }
}
