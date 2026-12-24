use std::{
    fs::{self, File},
    io::{self, BufWriter},
    panic::resume_unwind,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread::{Builder, JoinHandle},
};

use laurus_asset::{write_a_folder_through, write_through, write_whole};
use laurus_audio::Taping;
use laurus_color::{Curve, Transfer, Volume};
use laurus_core::span;
use laurus_platform::Size;
use laurus_video::{Coder, Colours, Rate, Writing, is_taken_by_a_film};
use rayon::prelude::*;

use super::{FRAMES_A_SECOND, Shooting, wave::Wave};
use crate::{
    capture::{HDR, as_png},
    error::{Error, Result},
};

const REEL: &str = "laurus-reel";
const A_FILM: &str = "webm";
const SOUND: &str = "sound.wav";
const PICTURES_AHEAD: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Onto {
    AFilm(PathBuf),
    Pictures(PathBuf),
}

pub struct Developed {
    pub pixels: Vec<[f32; 4]>,
    pub heard: Vec<f32>,
}

enum Coming {
    Picture(Developed),
    Ends,
}

struct Shape {
    size: Size,
    rate: Rate,
    hdr: bool,
}

pub struct Reel {
    into: Option<SyncSender<Coming>>,
    rolls: Option<JoinHandle<Result<()>>>,
}

const fn writing(source: laurus_video::Error) -> Error {
    Error::WritingAFilm { source }
}

fn signal_of(pixels: &[[f32; 4]], hdr: bool) -> Vec<[f32; 3]> {
    let _span = span("give a picture a film's curve");
    let as_a_film_has_it = |part: f32| {
        if hdr {
            part
        } else {
            Curve::Bt1886.signal(Transfer::Srgb.decoded(f64::from(part))) as f32
        }
    };

    pixels
        .par_iter()
        .map(|[red, green, blue, _]| [*red, *green, *blue].map(as_a_film_has_it))
        .collect()
}

fn is_free(folder: &Path) -> Result<()> {
    let reading = |source| Error::ReadingAFolder {
        path: folder.to_owned(),
        source,
    };

    match fs::read_dir(folder) {
        Ok(mut held) => match held.next() {
            None => Ok(()),
            Some(Ok(_)) => Err(Error::AlreadyThere {
                path: folder.to_owned(),
            }),
            Some(Err(source)) => Err(reading(source)),
        },

        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(reading(source)),
    }
}

impl Onto {
    pub fn of(path: &Path) -> Result<Self> {
        let is_a_film = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(A_FILM));

        if is_a_film {
            return Ok(Self::AFilm(path.to_owned()));
        }

        if path.extension().is_some() && !path.is_dir() {
            return Err(Error::NoFilmByItsName {
                path: path.to_owned(),
            });
        }

        is_free(path)?;

        Ok(Self::Pictures(path.to_owned()))
    }
}

impl Shape {
    const fn colours(&self) -> Colours {
        if self.hdr {
            Colours::Hdr10 {
                mastered: Volume {
                    primaries: HDR.primaries,
                    minimum: HDR.luminances.minimum,
                    maximum: HDR.luminances.maximum,
                },
            }
        } else {
            Colours::Bt709
        }
    }
}

fn next(coming: &Receiver<Coming>) -> Result<Option<Developed>> {
    match coming.recv() {
        Ok(Coming::Picture(developed)) => Ok(Some(developed)),
        Ok(Coming::Ends) => Ok(None),
        Err(_) => Err(Error::FilmStopped),
    }
}

fn into_a_film(file: &mut File, shape: &Shape, coming: &Receiver<Coming>) -> Result<()> {
    let size = [shape.size.width, shape.size.height];
    let coder = Coder::of(shape.colours()).map_err(writing)?;

    let mut film = Writing::begins(BufWriter::new(file), size, shape.rate, shape.colours())
        .map_err(writing)?;

    while let Some(Developed { pixels, heard }) = next(coming)? {
        let planes = coder.planes(size, &signal_of(&pixels, shape.hdr));

        film.hears(&heard).map_err(writing)?;
        film.takes(&planes).map_err(writing)?;
    }

    film.ends().map_err(writing)?;

    Ok(())
}

fn into_pictures(folder: &Path, shape: &Shape, coming: &Receiver<Coming>) -> Result<()> {
    let path = folder.join(SOUND);
    let writing_sound = |source| Error::WritingTheSoundOfAFilm {
        path: path.clone(),
        source,
    };

    let file = File::create_new(&path).map_err(writing_sound)?;
    let mut sound = Wave::begins(
        BufWriter::new(file),
        Taping::SPEAKERS as u16,
        FRAMES_A_SECOND as u32,
    )
    .map_err(writing_sound)?;
    let mut number = 0_u64;

    while let Some(Developed { pixels, heard }) = next(coming)? {
        let png = as_png(&pixels, shape.size, shape.hdr)?;

        write_whole(&folder.join(format!("{number:06}.png")), &[&png])
            .map_err(|source| Error::Asset { source })?;
        sound.hears(&heard).map_err(writing_sound)?;
        number += 1;
    }

    sound
        .ends()
        .and_then(|sound| sound.into_inner().map_err(io::IntoInnerError::into_error))
        .and_then(|sound| sound.sync_all())
        .map_err(writing_sound)
}

fn rolls(onto: &Onto, shape: &Shape, coming: &Receiver<Coming>) -> Result<()> {
    let mut broke = None;

    let mut tried = |tried: Result<()>| {
        tried.map_err(|error| {
            broke = Some(error);

            io::ErrorKind::Interrupted.into()
        })
    };

    let written = match onto {
        Onto::AFilm(path) => write_through(path, |file| tried(into_a_film(file, shape, coming))),

        Onto::Pictures(path) => {
            write_a_folder_through(path, |folder| tried(into_pictures(folder, shape, coming)))
        }
    };

    match broke {
        Some(error) => Err(error),
        None => written.map_err(|source| Error::Asset { source }),
    }
}

impl Reel {
    pub fn begins(onto: Onto, asked: &Shooting) -> Result<Self> {
        let shape = Shape {
            size: asked.size,
            rate: asked.rate,
            hdr: asked.hdr,
        };

        if matches!(onto, Onto::AFilm(_)) {
            is_taken_by_a_film([shape.size.width, shape.size.height]).map_err(writing)?;
        }

        let (into, coming) = sync_channel(PICTURES_AHEAD);
        let rolls = Builder::new()
            .name(REEL.to_owned())
            .spawn(move || rolls(&onto, &shape, &coming))
            .map_err(|source| Error::NoThreadToFilmOn { source })?;

        Ok(Self {
            into: Some(into),
            rolls: Some(rolls),
        })
    }

    fn how_it_went(&mut self) -> Result<()> {
        self.into = None;

        self.rolls
            .take()
            .map_or(Err(Error::FilmStopped), |rolls| match rolls.join() {
                Ok(went) => went,
                Err(panicked) => resume_unwind(panicked),
            })
    }

    fn says(&mut self, coming: Coming) -> Result<()> {
        let is_heard = self
            .into
            .as_ref()
            .is_some_and(|into| into.send(coming).is_ok());

        if is_heard {
            Ok(())
        } else {
            self.how_it_went().and(Err(Error::FilmStopped))
        }
    }

    pub fn takes(&mut self, developed: Developed) -> Result<()> {
        self.says(Coming::Picture(developed))
    }

    pub fn ends(mut self) -> Result<()> {
        self.says(Coming::Ends)?;
        self.how_it_went()
    }
}

impl Drop for Reel {
    fn drop(&mut self) {
        self.into = None;

        if let Some(rolls) = self.rolls.take() {
            rolls.join().ok();
        }
    }
}
