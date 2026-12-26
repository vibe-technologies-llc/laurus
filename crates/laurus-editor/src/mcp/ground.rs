use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use laurus_asset::files;

use super::refusal::{Near, Refusal, Result};
use crate::{
    files::{Files, Kind},
    log::Messages,
};

#[derive(Clone, Debug)]
pub struct Ground {
    pub folder: PathBuf,
    pub messages: Messages,
}

fn within(path: &str) -> Option<String> {
    let mut parts = Vec::new();

    for part in Path::new(path).components() {
        match part {
            Component::CurDir => {}
            Component::Normal(part) => parts.push(part.to_str()?),
            Component::ParentDir | Component::Prefix(_) | Component::RootDir => return None,
        }
    }

    (!parts.is_empty()).then(|| parts.join("/"))
}

fn truly(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|above| fs::symlink_metadata(above).is_ok())
        .and_then(|above| above.canonicalize().ok())
}

impl Ground {
    pub fn files(&self) -> Files {
        Files::within(&[&self.folder])
    }

    pub fn name_of(&self, path: &Path) -> String {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());

        path.strip_prefix(&self.folder)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned()
    }

    pub fn inside(&self, path: &str) -> Result<(String, PathBuf)> {
        let name = within(path).ok_or_else(|| Refusal::OutsideTheProject {
            path: path.to_owned(),
        })?;
        let full = self.folder.join(&name);

        if !truly(&full).is_some_and(|truly| truly.starts_with(&self.folder)) {
            return Err(Refusal::LinkedOutOfTheProject { path: name });
        }

        Ok((name, full))
    }

    pub fn file(&self, path: &str, kind: Kind) -> Result<(String, PathBuf)> {
        let (name, full) = self.inside(path)?;

        if !files::is_file(&full) {
            let files = self.files();
            let near = Near::to(&name, files.of(kind).map(|found| found.file.as_str()));

            return Err(Refusal::NoSuchFile { path: name, near });
        }

        Ok((name, full))
    }

    pub fn found_from(&self, scene: &str, file: &str) -> Result<String> {
        let name = within(file).ok_or_else(|| Refusal::OutsideTheProject {
            path: file.to_owned(),
        })?;
        let beside = Path::new(scene)
            .parent()
            .map(|folder| folder.join(&name).to_string_lossy().into_owned())
            .filter(|beside| files::is_file(&self.folder.join(beside)));

        self.file(beside.as_deref().unwrap_or(&name), Kind::Scene)?;

        Ok(name)
    }

    pub fn table(&self, scene: &str, file: &str) -> Result<(String, PathBuf)> {
        let name = within(file).ok_or_else(|| Refusal::OutsideTheProject {
            path: file.to_owned(),
        })?;
        let beside = Path::new(scene)
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
            .map(|folder| folder.join(&name).to_string_lossy().into_owned())
            .filter(|beside| fs::symlink_metadata(self.folder.join(beside)).is_ok());

        self.file(beside.as_deref().unwrap_or(&name), Kind::Data)
    }

    pub fn leads_to(&self, scene: &str, file: &str) -> Option<PathBuf> {
        [
            self.folder.join(scene).parent()?.join(file),
            self.folder.join(file),
        ]
        .into_iter()
        .find(|path| files::is_file(path))
    }
}
