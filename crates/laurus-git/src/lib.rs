mod across;
mod apart;
mod branches;
mod changes;
mod committing;
mod diff;
mod discarding;
mod error;
#[cfg(test)]
mod fuzzed;
mod history;
mod indexed;
mod large;
mod merging;
mod moving;
mod progress;
mod pulling;
mod pushing;
mod replacing;
mod stashing;
mod surroundings;
mod web;

use std::{
    cell::RefCell,
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
};

use gix::{ObjectId, bstr::ByteSlice};

pub use crate::{
    changes::{Change, Kind},
    diff::{Contents, Diff, Hunk, Line, MOST_BYTES_READ_AS_TEXT},
    error::{Doing, Error, Refusal, Result},
    history::{Commit, Person},
    large::{
        Broken, Fetched, Heavy, Large, Lock, Missing, Oid, Owner, Sort, Spare, Tracks, extension_of,
    },
    merging::{Merged, Merging, Side, Sides},
    progress::{Progress, Step},
    pulling::Pulled,
    pushing::Pushed,
    stashing::{Aside, TakenBack},
    surroundings::Surroundings,
};
use crate::{
    error::Done,
    large::{Pointer, Summed},
};

const GIT_FOLDER: &str = ".git";
const BRANCHES: &str = "refs/heads/";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Id(ObjectId);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    Unborn(String),
    Detached(Id),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracking {
    pub remote: String,
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub head: Head,
    pub branches: Vec<String>,
    pub changes: Vec<Change>,
    pub tracking: Option<Tracking>,
    pub merging: Option<Merging>,
    pub large: Large,
    pub aside: Vec<Aside>,
}

pub struct Repository {
    git: gix::Repository,
    root: PathBuf,
    within: String,
    surroundings: Surroundings,
    pointers: RefCell<HashMap<ObjectId, Option<Pointer>>>,
    sums: RefCell<HashMap<PathBuf, Summed>>,
}

impl Id {
    const SHORT: usize = 7;

    pub fn short(&self) -> String {
        self.0.to_hex_with_len(Self::SHORT).to_string()
    }

    pub fn named(word: &str) -> Option<Self> {
        ObjectId::from_hex(word.as_bytes()).ok().map(Self)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

impl Head {
    pub fn branch(&self) -> Option<&str> {
        match self {
            Self::Branch(name) | Self::Unborn(name) => Some(name),
            Self::Detached(_) => None,
        }
    }
}

pub fn repository_around(folder: &Path) -> Option<PathBuf> {
    let folder = std::path::absolute(folder).ok()?;

    folder
        .ancestors()
        .find(|folder| folder.join(GIT_FOLDER).exists())
        .map(Path::to_owned)
}

fn inside(root: &Path, folder: &Path) -> Result<String> {
    let outside = || Error::OutsideTheRepository {
        folder: folder.to_owned(),
    };

    let folder = std::path::absolute(folder).map_err(|_| outside())?;
    let parts = folder
        .strip_prefix(root)
        .map_err(|_| outside())?
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<Vec<_>>>()
        .ok_or_else(outside)?;

    Ok(parts.join("/"))
}

impl Repository {
    pub fn open(folder: &Path) -> Result<Option<Self>> {
        Self::open_in(folder, Surroundings::of_this_process())
    }

    pub fn open_in(folder: &Path, surroundings: Surroundings) -> Result<Option<Self>> {
        let Some(root) = repository_around(folder) else {
            return Ok(None);
        };

        let git = gix::open(&root).doing(Doing::Opening)?;
        let within = inside(&root, folder)?;

        Self::around(git, root, within, surroundings).map(Some)
    }

    pub fn made(folder: &Path) -> Result<Self> {
        let git = gix::init(folder).doing(Doing::Making)?;
        let root = std::path::absolute(folder).map_err(|source| Error::Read {
            path: folder.to_owned(),
            source,
        })?;

        Self::around(git, root, String::new(), Surroundings::of_this_process())
    }

    fn around(
        mut git: gix::Repository,
        root: PathBuf,
        within: String,
        surroundings: Surroundings,
    ) -> Result<Self> {
        carries_large_files_itself(&mut git)?;

        Ok(Self {
            git,
            root,
            within,
            surroundings,
            pointers: RefCell::default(),
            sums: RefCell::default(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path_of(&self, file: &str) -> PathBuf {
        self.root.join(file)
    }

    pub fn file_of(&self, path: &Path) -> Option<String> {
        inside(&self.root, path).ok()
    }

    pub fn head(&self) -> Result<Head> {
        let head = self.git.head().doing(Doing::ReadingTheHead)?;

        Ok(match (head.referent_name(), head.id()) {
            (Some(name), _) if head.is_unborn() => Head::Unborn(short(name.as_bstr())),
            (Some(name), _) => Head::Branch(short(name.as_bstr())),
            (None, Some(id)) => Head::Detached(Id(id.detach())),
            (None, None) => return Err(Error::OnNoBranch),
        })
    }

    pub fn looked(&self) -> Result<Look> {
        let head = self.head()?;
        let tracking = match &head {
            Head::Branch(branch) => self.tracking(branch)?,
            Head::Unborn(_) | Head::Detached(_) => None,
        };

        let (changes, large) = self.changes_and_large_files()?;

        Ok(Look {
            head,
            branches: self.branches()?,
            changes,
            tracking,
            merging: self.merging()?,
            large,
            aside: self.aside()?,
        })
    }

    fn head_commit(&self) -> Result<Option<ObjectId>> {
        let head = self.git.head().doing(Doing::ReadingTheHead)?;

        if head.is_unborn() {
            return Ok(None);
        }

        let id = self.git.head_id().doing(Doing::ReadingTheHead)?;

        Ok(Some(id.detach()))
    }

    fn head_tree(&self) -> Result<ObjectId> {
        self.git
            .head_tree_id_or_empty()
            .doing(Doing::ReadingTheHead)
            .map(gix::Id::detach)
    }
}

fn carries_large_files_itself(git: &mut gix::Repository) -> Result<()> {
    let mut config = git.config_snapshot_mut();
    let mut is_another_program_asked = false;

    while config
        .remove_section("filter", Some("lfs".into()))
        .is_some()
    {
        is_another_program_asked = true;
    }

    if is_another_program_asked {
        config.commit().doing(Doing::ReadingTheConfiguration)?;
    } else {
        config.forget();
    }

    Ok(())
}

fn is_under(within: &str, file: &str) -> bool {
    within.is_empty()
        || file
            .strip_prefix(within)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn short(name: &gix::bstr::BStr) -> String {
    let name = name.to_str_lossy();

    name.strip_prefix(BRANCHES).unwrap_or(&name).to_owned()
}
