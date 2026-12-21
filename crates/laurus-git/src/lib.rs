mod branches;
mod changes;
mod committing;
mod diff;
mod error;
#[cfg(test)]
mod fuzzed;
mod history;
mod merging;
mod moving;
mod progress;
mod pulling;
mod pushing;

use std::{
    fmt,
    path::{Path, PathBuf},
};

use gix::{ObjectId, bstr::ByteSlice};

use crate::error::Done;
pub use crate::{
    changes::{Change, Kind},
    diff::{Diff, Hunk, Line},
    error::{Doing, Error, Refusal, Result},
    history::{Commit, Person},
    merging::{Merged, Merging, Side, Sides},
    progress::{Progress, Step},
    pushing::Pushed,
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
}

pub struct Repository {
    git: gix::Repository,
    root: PathBuf,
    within: String,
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
        let Some(root) = repository_around(folder) else {
            return Ok(None);
        };

        let git = gix::open(&root).doing(Doing::Opening)?;
        let within = inside(&root, folder)?;

        Ok(Some(Self { git, root, within }))
    }

    pub fn made(folder: &Path) -> Result<Self> {
        let git = gix::init(folder).doing(Doing::Making)?;
        let root = std::path::absolute(folder).map_err(|source| Error::Read {
            path: folder.to_owned(),
            source,
        })?;

        Ok(Self {
            git,
            root,
            within: String::new(),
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

        Ok(Look {
            head,
            branches: self.branches()?,
            changes: self.changes()?,
            tracking,
            merging: self.merging()?,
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
