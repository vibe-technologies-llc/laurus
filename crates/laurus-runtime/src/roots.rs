use std::path::{Component, Path, PathBuf};

use crate::error::{Error, Result};

#[derive(Clone, Debug)]
pub struct Roots {
    beside: PathBuf,
    sources: PathBuf,
}

impl Roots {
    pub fn of(scene: &Path, sources: &Path) -> Self {
        Self {
            beside: scene.parent().unwrap_or(Path::new("")).to_owned(),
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

        [&self.beside, &self.sources]
            .into_iter()
            .map(|root| root.join(relative))
            .find(|path| path.is_file())
            .ok_or_else(|| Error::NoSuchFile {
                path: relative.to_owned(),
            })
    }
}
