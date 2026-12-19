use std::path::{self, Component, Path, PathBuf};

use laurus_asset::files;

use crate::{
    error::{Error, Result},
    project::Opened,
};

#[derive(Clone, Debug)]
pub struct Roots {
    beside: PathBuf,
    project: Option<PathBuf>,
    sources: PathBuf,
}

impl Roots {
    pub fn of(scene: &Path, project: Option<&Opened>, sources: &Path) -> Self {
        Self {
            beside: scene.parent().unwrap_or(Path::new("")).to_owned(),
            project: project.map(|opened| opened.folder.clone()),
            sources: sources.to_owned(),
        }
    }

    pub fn are_packed(&self) -> bool {
        files::pack_around(&self.beside).is_some()
    }

    pub fn named(&self, path: &Path) -> Option<String> {
        let path = path::absolute(path).ok()?;

        [self.project.as_ref(), Some(&self.beside)]
            .into_iter()
            .flatten()
            .find_map(|root| {
                let within = path.strip_prefix(path::absolute(root).ok()?).ok()?;

                within.to_str().map(str::to_owned)
            })
    }

    pub fn found(&self, file: &str) -> Result<PathBuf> {
        let relative = Path::new(file);
        let stays = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));

        if !stays {
            return Err(Error::OutsideItsFolders {
                path: relative.to_owned(),
            });
        }

        [
            Some(&self.beside),
            self.project.as_ref(),
            Some(&self.sources),
        ]
        .into_iter()
        .flatten()
        .map(|root| root.join(relative))
        .find(|path| files::is_file(path))
        .ok_or_else(|| Error::NoSuchFile {
            path: relative.to_owned(),
        })
    }
}
