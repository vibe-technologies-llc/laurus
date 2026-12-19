use std::path::{Component, Path, PathBuf};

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
    pub fn of(scene: &Path, sources: &Path) -> Self {
        Self {
            beside: scene.parent().unwrap_or(Path::new("")).to_owned(),
            project: Opened::around(scene).map(|opened| opened.folder),
            sources: sources.to_owned(),
        }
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
        .find(|path| path.is_file())
        .ok_or_else(|| Error::NoSuchFile {
            path: relative.to_owned(),
        })
    }
}
