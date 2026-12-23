use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

use laurus_asset::{Shipped, as_small_webp, decoded, files, write_whole};
use laurus_platform::Size;
use laurus_scene::Project;
use rayon::iter::{IntoParallelRefIterator as _, ParallelIterator as _};

use crate::{
    capture::{
        Capture, Filming, GRAIN_TOO_FINE_TO_SEE, MOST_FRAMES_UNTIL_CLEAN, captured_as_png,
        without_a_window_beside,
    },
    error::{Error, Result},
    game::Game,
    gathered::{Gathered, named_within},
    project::{FILE, Opened},
    scripts::definitions_written,
    stage::{Folders, Stage},
};

mod listed;

pub use listed::{SAMPLES, Sample};

pub const PICTURES_OF_SAMPLES: &str = "pictures";

const SHIPPED_AT: &str = "/shipped with laurus/scenes";
const NOT_YET_COPIED: &str = "its copy";
const PICTURE: &str = "webp";
const MOST_COPIES: usize = 1000;
const SIZE_OF_A_PICTURE: Size = Size {
    width: 480,
    height: 272,
};
const QUALITY_OF_A_PICTURE: u8 = 82;

#[derive(Debug)]
pub struct Samples {
    at: PathBuf,
    names: BTreeSet<String>,
    needs: BTreeMap<&'static str, OnceLock<Needs>>,
}

#[derive(Debug, Default)]
struct Needs {
    shipped: BTreeMap<String, PathBuf>,
    not_shipped: BTreeSet<String>,
}

fn picture_named(sample: &Sample) -> PathBuf {
    Path::new(PICTURES_OF_SAMPLES)
        .join(sample.name)
        .with_extension(PICTURE)
}

fn made_free_within(within: &Path, sample: &'static Sample) -> Result<PathBuf> {
    let making = |path: &Path, source| Error::MakingAFolderForASample {
        path: path.to_owned(),
        source,
    };

    fs::create_dir_all(within).map_err(|source| making(within, source))?;

    for copy in 1..=MOST_COPIES {
        let folder = within.join(named_as_the_copy(sample, copy));

        match fs::create_dir(&folder) {
            Ok(()) => return Ok(folder),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(source) => return Err(making(&folder, source)),
        }
    }

    Err(Error::NoFolderForASample {
        sample: sample.called,
        within: within.to_owned(),
    })
}

fn named_as_the_copy(sample: &Sample, copy: usize) -> String {
    match copy {
        1 => sample.name.to_owned(),
        _ => format!("{}-{copy}", sample.name),
    }
}

impl Samples {
    pub fn shipped(all: impl IntoIterator<Item = Shipped>) -> Self {
        let at = PathBuf::from(SHIPPED_AT);
        let all: Vec<Shipped> = all.into_iter().collect();
        let names = all.iter().map(|file| file.name.to_owned()).collect();
        let needs = SAMPLES
            .iter()
            .map(|sample| (sample.name, OnceLock::new()))
            .collect();

        files::carry(&at, all);

        Self { at, names, needs }
    }

    pub fn picture_of(&self, sample: &Sample) -> Result<Vec<u8>> {
        read(&self.at.join(picture_named(sample)))
    }

    pub fn missing(&self, sample: &Sample, sources: &Path) -> Result<Vec<String>> {
        let missing = self
            .needs_of(sample)?
            .not_shipped
            .iter()
            .filter(|file| !sources.join(file).is_file())
            .cloned()
            .collect();

        Ok(missing)
    }

    pub fn copied(&self, sample: &'static Sample, within: &Path, sources: &Path) -> Result<Opened> {
        let missing = self.missing(sample, sources)?;

        if !missing.is_empty() {
            return Err(Error::SampleWithoutItsFiles {
                sample: sample.called,
                missing,
                sources: sources.to_owned(),
            });
        }

        let folder = made_free_within(within, sample)?;

        self.copied_into(sample, &folder)
            .inspect_err(|_| drop(fs::remove_dir_all(&folder)))
    }

    fn copied_into(&self, sample: &Sample, folder: &Path) -> Result<Opened> {
        let needs = self.needs_of(sample)?;
        let writing = |source| Error::Asset { source };

        needs
            .shipped
            .par_iter()
            .filter(|(name, _)| *name != FILE)
            .try_for_each(|(name, path)| {
                write_whole(&folder.join(name), &[&read(path)?]).map_err(writing)
            })?;

        let opened = Opened {
            folder: folder.to_owned(),
            project: self.opened(sample)?.project,
        };

        definitions_written(&Game::default().scripting(), &opened.definitions())?;
        opened.save()?;

        Ok(opened)
    }

    fn project_of(&self, sample: &Sample) -> Option<PathBuf> {
        let folder = self.at.join(sample.name);

        files::is_file(&folder.join(FILE)).then_some(folder)
    }

    fn opened(&self, sample: &Sample) -> Result<Opened> {
        match self.project_of(sample) {
            Some(folder) => Opened::at(&folder),

            None => Ok(Opened {
                folder: self.at.join(NOT_YET_COPIED),
                project: Project::named(sample.called, &sample.scene()),
            }),
        }
    }

    fn needs_of(&self, sample: &Sample) -> Result<&Needs> {
        let known = &self.needs[sample.name];

        if let Some(needs) = known.get() {
            return Ok(needs);
        }

        let needs = self.gathered(sample)?;

        Ok(known.get_or_init(|| needs))
    }

    fn gathered(&self, sample: &Sample) -> Result<Needs> {
        let opened = self.opened(sample)?;
        let root = self.project_of(sample).unwrap_or_else(|| self.at.clone());

        let begins_with: Vec<(String, PathBuf)> = if root == self.at {
            let scene = sample.scene();
            let path = self.at.join(&scene);

            vec![(scene, path)]
        } else {
            self.names
                .iter()
                .map(|name| self.at.join(name))
                .filter_map(|path| Some((named_within(&root, &path)?, path)))
                .collect()
        };

        if let Some((_, path)) = begins_with.iter().find(|(_, path)| !files::is_file(path)) {
            return Err(Error::NoSuchFile { path: path.clone() });
        }

        let Gathered {
            plain,
            models,
            missing,
            ..
        } = Gathered::begun_with(begins_with, &opened, &self.at);

        let shipped = plain
            .into_iter()
            .chain(models)
            .map(|(name, path)| (named_within(&root, &path).unwrap_or(name), path))
            .collect();

        Ok(Needs {
            shipped,
            not_shipped: missing,
        })
    }
}

fn read(path: &Path) -> Result<Vec<u8>> {
    files::read(path).map_err(|source| Error::ReadingASample {
        path: path.to_owned(),
        source,
    })
}

pub fn sample_pictured(sample: &Sample, scenes: &Path, folders: &Folders) -> Result<PathBuf> {
    let gpu = without_a_window_beside(folders, laurus_render::Validation::of_this_build())?;
    let project = scenes.join(sample.name);

    let scene = if Opened::is_at(&project) {
        Opened::at(&project)?.first_scene()?
    } else {
        scenes.join(sample.scene())
    };
    let into = scenes.join(picture_named(sample));

    let mut game = Game::default();

    game.shows_sketches(true);

    let mut stage = Stage::open(&gpu, &scene, folders, game)?;

    stage.play_for(Duration::from_secs_f32(sample.pictured_after));

    let png = captured_as_png(
        &gpu,
        &mut stage,
        &Capture {
            view: sample.pictured_from,
            size: SIZE_OF_A_PICTURE,
            frames: MOST_FRAMES_UNTIL_CLEAN,
            filming: Filming::UntilClean {
                grain: GRAIN_TOO_FINE_TO_SEE,
            },
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        },
    )?;

    let small = decoded(&png)
        .and_then(|picture| as_small_webp(&picture, QUALITY_OF_A_PICTURE))
        .and_then(|webp| write_whole(&into, &[&webp]));

    small.map_err(|source| Error::Asset { source })?;

    Ok(into)
}

#[cfg(test)]
mod tests;
