use std::{
    collections::BTreeSet,
    iter,
    path::{self, Component, Path, PathBuf},
};

use laurus_asset::files;

use crate::{
    error::{Error, Result},
    project::Opened,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roots {
    beside: PathBuf,
    project: Option<PathBuf>,
    sources: PathBuf,
}

fn stays_within(relative: &Path) -> bool {
    relative
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

pub fn roots_around(
    by: &Path,
    within: &Path,
    project: Option<&Opened>,
    sources: &Path,
) -> Vec<Roots> {
    let above = by.ancestors().take_while(|above| *above != within).skip(1);

    iter::once(by)
        .chain(above)
        .map(|by| Roots::of(by, project, sources))
        .collect()
}

impl Roots {
    pub fn of(scene: &Path, project: Option<&Opened>, sources: &Path) -> Self {
        Self {
            beside: scene.parent().unwrap_or(Path::new("")).to_owned(),
            project: project.map(|opened| opened.folder.clone()),
            sources: sources.to_owned(),
        }
    }

    pub(crate) fn project(&self) -> Option<&Path> {
        self.project.as_deref()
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

    pub fn names_of(&self, path: &Path) -> BTreeSet<String> {
        let Ok(path) = path::absolute(path) else {
            return BTreeSet::new();
        };
        let is_it = |file: &String| {
            self.found(file)
                .is_ok_and(|found| path::absolute(found).is_ok_and(|found| found == path))
        };

        self.of_the_game()
            .chain([&self.sources])
            .filter_map(|root| {
                let within = path.strip_prefix(path::absolute(root).ok()?).ok()?;

                within.to_str().map(str::to_owned)
            })
            .filter(is_it)
            .collect()
    }

    pub fn found(&self, file: &str) -> Result<PathBuf> {
        let relative = Path::new(file);

        if !stays_within(relative) {
            return Err(Error::OutsideItsFolders {
                path: relative.to_owned(),
            });
        }

        self.found_where(relative, files::is_file)
            .ok_or_else(|| Error::NoSuchFile {
                path: relative.to_owned(),
            })
    }

    pub fn found_where(&self, file: &Path, is_a_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
        stays_within(file).then_some(())?;

        self.of_the_game()
            .chain([&self.sources])
            .map(|root| root.join(file))
            .find(|path| is_a_file(path))
    }

    pub fn found_in_the_game(&self, file: &str) -> Result<PathBuf> {
        let relative = Path::new(file);

        if !stays_within(relative) {
            return Err(Error::OutsideItsFolders {
                path: relative.to_owned(),
            });
        }

        let path = self.project.as_ref().unwrap_or(&self.beside).join(relative);

        files::is_file(&path)
            .then_some(path)
            .ok_or_else(|| Error::NoSuchFile {
                path: relative.to_owned(),
            })
    }

    pub fn places_of(&self, folder: &str) -> Vec<PathBuf> {
        let relative = Path::new(folder);

        if !stays_within(relative) {
            return Vec::new();
        }

        self.of_the_game()
            .chain([&self.sources])
            .map(|root| root.join(relative))
            .collect()
    }

    fn of_the_game(&self) -> impl Iterator<Item = &PathBuf> {
        [Some(&self.beside), self.project.as_ref()]
            .into_iter()
            .flatten()
    }

    pub fn places_in_the_game_of(&self, file: &str) -> Vec<PathBuf> {
        let mut places: Vec<PathBuf> = Vec::new();

        for root in self.of_the_game() {
            let place = root.join(file);
            let place = path::absolute(&place).unwrap_or(place);

            if !places.contains(&place) {
                places.push(place);
            }
        }

        places
    }
}
