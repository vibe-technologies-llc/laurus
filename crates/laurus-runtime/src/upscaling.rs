use std::{
    env, fs,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_render::{Renderer, name_of_the_upscalers_part, parts_of_the_upscaler};

use crate::{
    error::{Error, Result},
    preferences::Preferences,
    stage::Folders,
};

pub(crate) const FOLDER: &str = "fsr";
const MOST_BYTES_OF_A_PART: u64 = 64 << 20;
const EXTENSION_OF_A_PART: &str = "dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscaledBy {
    Fsr,
    Laurus,
}

impl UpscaledBy {
    pub const ALL: [Self; 2] = [Self::Fsr, Self::Laurus];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Fsr => "fsr",
            Self::Laurus => "laurus",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.name() == word)
    }
}

pub fn upscaler_for(asked: Option<UpscaledBy>, folders: &Folders) -> Result<Option<PathBuf>> {
    let preferred =
        || Preferences::of_this_person(&folders.settings).upscaled_by() != Some(UpscaledBy::Laurus);

    match asked {
        Some(UpscaledBy::Laurus) => Ok(None),

        Some(UpscaledBy::Fsr) => found(folders)
            .map(Some)
            .ok_or_else(|| Error::NoUpscalerTakenIn {
                folder: folders.upscaler.clone(),
            }),

        None => Ok(found(folders).filter(|_| preferred())),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unavailable {
    Missing,
    Refused,
    Size,
}

impl Unavailable {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Missing => "FSR unavailable · Libraries missing",
            Self::Refused => "FSR unavailable · Device or library error",
            Self::Size => "FSR unavailable · Unsupported frame size",
        }
    }
}

pub(crate) struct Upscaling {
    pub requested: Option<UpscaledBy>,
    pub uses_fsr: bool,
    pub failure: Option<Unavailable>,
    folder: Option<PathBuf>,
}

impl Upscaling {
    pub fn within(folders: &Folders, preferences: &Preferences) -> Self {
        let folder = upscaler_for(Some(UpscaledBy::Fsr), folders).ok().flatten();

        Self {
            requested: None,
            uses_fsr: folder.is_some() && preferences.upscaled_by() != Some(UpscaledBy::Laurus),
            failure: folder.is_none().then_some(Unavailable::Missing),
            folder,
        }
    }

    pub fn follow(&mut self, renderer: &mut Renderer) -> bool {
        let before = (self.uses_fsr, self.failure);

        match self.requested.take() {
            Some(UpscaledBy::Laurus) => renderer.upscale_without_fsr(),

            Some(UpscaledBy::Fsr) if renderer.upscaled_by().is_none() && self.failure.is_none() => {
                if let Some(folder) = &self.folder
                    && let Err(error) = renderer.upscale_with(folder)
                {
                    tracing::warn!(
                        error = &error as &dyn std::error::Error,
                        "FSR could not be started"
                    );
                    self.failure = Some(Unavailable::Refused);
                }
            }

            None if self.uses_fsr && renderer.upscaled_by().is_none() => {
                self.failure = Some(Unavailable::Size)
            }

            _ => {}
        }

        self.uses_fsr = renderer.upscaled_by().is_some();

        before != (self.uses_fsr, self.failure)
    }
}

fn found(folders: &Folders) -> Option<PathBuf> {
    let beside = env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(FOLDER)));

    beside
        .into_iter()
        .chain([folders.upscaler.clone()])
        .find(|folder| parts_of_the_upscaler().all(|part| folder.join(part).is_file()))
}

fn read_up_to_a_part(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();

    File::open(path)?
        .take(MOST_BYTES_OF_A_PART + 1)
        .read_to_end(&mut bytes)?;

    Ok((bytes.len() as u64 <= MOST_BYTES_OF_A_PART).then_some(bytes))
}

pub fn upscaler_taken_in(from: &Path, folders: &Folders) -> Result<PathBuf> {
    let reading = |path: &Path| {
        let path = path.to_owned();

        move |source| Error::ReadingTheUpscaler { path, source }
    };
    let into = &folders.upscaler;
    let mut missing: Vec<&'static str> = parts_of_the_upscaler().collect();
    let mut parts = Vec::new();

    for entry in fs::read_dir(from).map_err(reading(from))? {
        let path = entry.map_err(reading(from))?.path();
        let may_be_a_part = path.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION_OF_A_PART));

        if !may_be_a_part {
            continue;
        }

        let Some(bytes) = read_up_to_a_part(&path).map_err(reading(&path))? else {
            continue;
        };
        let Some(name) = name_of_the_upscalers_part(&bytes) else {
            continue;
        };

        if missing.contains(&name) {
            missing.retain(|one| *one != name);
            parts.push((name, bytes));
        }
    }

    if !missing.is_empty() {
        return Err(Error::PartsOfTheUpscalerMissing {
            from: from.to_owned(),
            missing,
        });
    }

    for (name, bytes) in parts {
        write_whole(&into.join(name), &[&bytes]).map_err(|source| Error::Asset { source })?;
    }

    Ok(into.clone())
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::{Path, PathBuf},
        process,
    };

    use laurus_render::parts_of_the_upscaler;

    use super::{UpscaledBy, upscaler_for, upscaler_taken_in};
    use crate::{error::Error, stage::Folders};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(named: &str) -> Self {
            let folder = env::temp_dir().join(format!("laurus-{named}-{}", process::id()));

            fs::create_dir_all(&folder).expect("a folder");

            Self(folder)
        }

        fn folders(&self) -> Folders {
            Folders {
                sources: self.0.join("sources"),
                library: self.0.join("library"),
                settings: self.0.join("settings"),
                saves: self.0.join("saves"),
                upscaler: self.0.join("fsr"),
                packs: self.0.join("packs"),
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    fn stands_in_for_the_parts(folder: &Path) {
        fs::create_dir_all(folder).expect("a folder");

        for part in parts_of_the_upscaler() {
            fs::write(folder.join(part), "MZ").expect("a file");
        }
    }

    #[test]
    fn fsr_is_used_where_it_was_taken_in_unless_one_is_asked_not_to() {
        let scratch = Scratch::new("upscaler-used");
        let folders = scratch.folders();

        assert_eq!(upscaler_for(None, &folders).expect("a choice"), None);
        assert!(matches!(
            upscaler_for(Some(UpscaledBy::Fsr), &folders),
            Err(Error::NoUpscalerTakenIn { .. })
        ));

        stands_in_for_the_parts(&folders.upscaler);

        let here = Some(folders.upscaler.clone());

        assert_eq!(upscaler_for(None, &folders).expect("a choice"), here);
        assert_eq!(
            upscaler_for(Some(UpscaledBy::Laurus), &folders).expect("a choice"),
            None
        );

        fs::create_dir_all(&folders.settings).expect("a folder");
        fs::write(
            folders.settings.join("preferences.toml"),
            "laurus = \"preferences\"\nversion = 1\nupscaler = \"laurus\"\n",
        )
        .expect("a file");

        assert_eq!(upscaler_for(None, &folders).expect("a choice"), None);
        assert_eq!(
            upscaler_for(Some(UpscaledBy::Fsr), &folders).expect("a choice"),
            here
        );
    }

    #[test]
    fn files_that_only_bear_the_names_of_the_upscaler_are_not_taken_in() {
        let scratch = Scratch::new("upscaler-taken");
        let folders = scratch.folders();
        let from = scratch.0.join("downloads");

        stands_in_for_the_parts(&from);

        let refused = upscaler_taken_in(&from, &folders);

        assert!(matches!(
            refused,
            Err(Error::PartsOfTheUpscalerMissing { missing, .. })
                if missing == parts_of_the_upscaler().collect::<Vec<_>>()
        ));
        assert!(!folders.upscaler.exists());
    }
}
