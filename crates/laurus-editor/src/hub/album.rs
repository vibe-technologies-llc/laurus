use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    thread::{Builder, JoinHandle},
};

use egui::ColorImage;
use laurus_asset::{Picture, shown_in_srgb, write_whole};
use laurus_runtime::{Snapshot, as_png};

use crate::{
    error::{Error, Result},
    unsaved::named_after,
};

const FOLDER: &str = "hub";
const ENDING: &str = "png";
const MOST_BYTES: u64 = 8 << 20;
const WRITER: &str = "laurus-album";

#[derive(Clone, Debug)]
pub struct Portrayed {
    pub project: Option<PathBuf>,
    pub scene: PathBuf,
}

#[derive(Debug, Default)]
pub struct Album {
    settings: Option<PathBuf>,
    fresh: BTreeMap<PathBuf, ColorImage>,
    writes: Option<JoinHandle<Result<()>>>,
}

fn in_eight_bits(snapshot: &Snapshot) -> ColorImage {
    let eight_bits = |part: f32| (part.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8;
    let pixels: Vec<u8> = snapshot
        .pixels
        .iter()
        .flat_map(|[red, green, blue, _]| {
            [
                eight_bits(*red),
                eight_bits(*green),
                eight_bits(*blue),
                u8::MAX,
            ]
        })
        .collect();

    ColorImage::from_rgba_unmultiplied(
        [snapshot.size.width as usize, snapshot.size.height as usize],
        &pixels,
    )
}

pub fn image_of(picture: &Picture) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [picture.width as usize, picture.height as usize],
        picture.pixels.as_flattened(),
    )
}

fn written(of: &Path, places: &[PathBuf], snapshot: &Snapshot) -> Result<()> {
    let bytes = as_png(&snapshot.pixels, snapshot.size, false).map_err(|source| {
        Error::PicturingAProject {
            project: of.to_owned(),
            source: Box::new(source),
        }
    })?;

    places.iter().try_for_each(|place| {
        write_whole(place, &[&bytes]).map_err(|source| Error::SavingAPicture {
            path: place.clone(),
            source,
        })
    })
}

fn place_within(settings: &Path, of: &Path) -> PathBuf {
    settings.join(FOLDER).join(named_after(of, ENDING))
}

pub fn picture_of_a_scene(settings: &Path, scene: &Path) -> PathBuf {
    let scene = scene.canonicalize().unwrap_or_else(|_| scene.to_owned());

    place_within(settings, &scene)
}

impl Album {
    pub fn within(settings: &Path) -> Self {
        Self {
            settings: Some(settings.to_owned()),
            fresh: BTreeMap::new(),
            writes: None,
        }
    }

    fn place_of(&self, project: &Path) -> Option<PathBuf> {
        Some(place_within(self.settings.as_ref()?, project))
    }

    pub fn keeps(&mut self, portrayed: &Portrayed, snapshot: Snapshot) -> Result<()> {
        let done = self.waits();
        let Portrayed { project, scene } = portrayed;

        if let Some(project) = project {
            self.fresh.insert(project.clone(), in_eight_bits(&snapshot));
        }

        let Some(settings) = &self.settings else {
            return done;
        };
        let of = project.as_ref().unwrap_or(scene).clone();
        let places: Vec<PathBuf> = project
            .iter()
            .map(|project| place_within(settings, project))
            .chain([picture_of_a_scene(settings, scene)])
            .collect();

        let writes = Builder::new()
            .name(WRITER.to_owned())
            .spawn(move || written(&of, &places, &snapshot))
            .map_err(|source| Error::PictureOfAProjectNotStarted { source })?;

        self.writes = Some(writes);

        done
    }

    pub fn waits(&mut self) -> Result<()> {
        self.writes.take().map_or(Ok(()), |writes| {
            writes
                .join()
                .unwrap_or(Err(Error::PictureOfAProjectStopped))
        })
    }

    pub fn of(&self, project: &Path) -> Result<Option<ColorImage>> {
        if let Some(fresh) = self.fresh.get(project) {
            return Ok(Some(fresh.clone()));
        }

        let Some(place) = self.place_of(project) else {
            return Ok(None);
        };
        let reading = |source| Error::ReadingThePictureOfAProject {
            path: place.clone(),
            source,
        };

        let bytes = match fs::metadata(&place) {
            Ok(found) if found.len() > MOST_BYTES => {
                return Err(reading(io::ErrorKind::FileTooLarge.into()));
            }

            Ok(_) => fs::read(&place).map_err(reading)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(reading(error)),
        };

        shown_in_srgb(&bytes)
            .map(|picture| Some(image_of(&picture)))
            .map_err(|source| Error::ReadingAPicture {
                path: place.clone(),
                source,
            })
    }

    pub fn forgets(&mut self, project: &Path) -> Result<()> {
        let done = self.waits();

        self.fresh.remove(project);

        let Some(place) = self.place_of(project) else {
            return done;
        };

        match fs::remove_file(&place) {
            Err(source) if source.kind() != io::ErrorKind::NotFound => {
                Err(Error::TakingThePictureOfAProjectAway {
                    path: place,
                    source,
                })
            }

            _ => done,
        }
    }
}

impl Drop for Album {
    fn drop(&mut self) {
        if let Err(error) = self.waits() {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the picture of a project was not kept"
            );
        }
    }
}
