use std::{
    fs, io,
    path::{Path, PathBuf, absolute},
    sync::Arc,
};

use laurus_runtime::{Folders, Uses, files_named_in};
use parking_lot::Mutex;
use tracing::Level;

use super::Document;
use crate::{
    error::Result,
    filing::Shelves,
    trash::{Thrown, Trash},
};

#[derive(Debug)]
struct Making {
    file: String,
    path: PathBuf,
    bytes: Vec<u8>,
    thrown: Option<Thrown>,
}

#[derive(Clone, Debug)]
pub struct Made(Arc<Mutex<Making>>);

impl PartialEq for Made {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unmade {
    Thrown(String),
    Changed(String),
    Named(String),
    Gone(String),
}

impl Unmade {
    pub fn said(&self) -> (Level, String) {
        match self {
            Self::Thrown(file) => (Level::INFO, format!("{file} is in the trash")),
            Self::Changed(file) => (
                Level::WARN,
                format!("{file} stays, since it was changed after it was made"),
            ),
            Self::Named(file) => (
                Level::WARN,
                format!("{file} stays, since something else in the project names it"),
            ),
            Self::Gone(file) => (Level::WARN, format!("{file} is not where it was made")),
        }
    }
}

impl Made {
    pub fn of(file: String, path: PathBuf, bytes: Vec<u8>) -> Self {
        Self(Arc::new(Mutex::new(Making {
            file,
            path,
            bytes,
            thrown: None,
        })))
    }

    pub fn path(&self) -> PathBuf {
        self.0.lock().path.clone()
    }

    pub fn unmakes(
        &self,
        trash: &Trash,
        is_named: impl FnOnce(&str, &Path) -> bool,
    ) -> Result<Unmade> {
        let mut making = self.0.lock();

        let file = making.file.clone();

        match fs::read(&making.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Unmade::Gone(file)),
            Ok(bytes) if bytes == making.bytes => {}
            _ => return Ok(Unmade::Changed(file)),
        }

        if is_named(&file, &making.path) {
            return Ok(Unmade::Named(file));
        }

        making.thrown = Some(trash.takes(&making.path)?);

        Ok(Unmade::Thrown(file))
    }

    pub fn remakes(&self) -> Result<Option<String>> {
        let mut making = self.0.lock();

        let Some(thrown) = &making.thrown else {
            return Ok(None);
        };

        Trash::gives_back(thrown)?;
        making.thrown = None;

        Ok(Some(format!("{} is back", making.file)))
    }

    pub fn discards(&self) -> io::Result<()> {
        fs::remove_file(&self.0.lock().path)
    }
}

pub fn is_named_elsewhere(
    document: &Document,
    (project, folders): (&Path, &Folders),
    (file, path): (&str, &Path),
) -> bool {
    let shelves = Shelves::of(document, project);
    let scene = document.scene();
    let is_it = |named: &str| {
        shelves
            .path_of(named)
            .is_some_and(|found| absolute(found).ok() == absolute(path).ok())
    };

    let is_named_as_it_stands = files_named_in(&scene.whole).any(|named| is_it(&named.file))
        || scene.entities.values().any(|written| {
            files_named_in(&written.parts).any(|named| is_it(&named.file))
                || written.from.as_deref().is_some_and(is_it)
        });

    is_named_as_it_stands
        || Uses::of(project, folders).map_or(true, |uses| !uses.who_names(&[file]).is_empty())
}

#[cfg(test)]
mod tests;
