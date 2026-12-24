use std::{
    io, mem,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};

use laurus_runtime::{
    Folders, GRAIN_TOO_FINE_TO_SEE, Game, MOST_FRAMES_UNTIL_CLEAN, Makes, Rate, Reached, Shooting,
    Size, Subject, Validation, Wrapped, shoots_a_film, without_a_window_beside,
};
use laurus_scene::Id;
use parking_lot::Mutex;

use crate::error::{Error, Result};

const FILMER: &str = "laurus-filmer";
pub const SIZES: [Size; 4] = [
    Size {
        width: 1280,
        height: 720,
    },
    Size {
        width: 1920,
        height: 1080,
    },
    Size {
        width: 2560,
        height: 1440,
    },
    Size {
        width: 3840,
        height: 2160,
    },
];

#[derive(Clone, Debug, PartialEq)]
pub struct ToFilm {
    pub cutscene: Id,
    pub into: String,
    pub size: Size,
    pub rate: Rate,
    pub hdr: bool,
}

struct Going {
    into: PathBuf,
    stops: Arc<AtomicBool>,
    reached: Arc<Mutex<Option<Reached>>>,
    came: Receiver<laurus_runtime::Result<Wrapped>>,
    thread: JoinHandle<()>,
}

#[derive(Debug)]
pub struct Finished {
    pub into: PathBuf,
    pub outcome: Result<Wrapped>,
}

#[derive(Default)]
pub struct Filming {
    going: Option<Going>,
}

impl ToFilm {
    pub fn of(cutscene: Id, into: &Path) -> Self {
        Self {
            cutscene,
            into: into.display().to_string(),
            size: SIZES[1],
            rate: Rate::Thirty,
            hdr: false,
        }
    }

    pub fn is_said(&self) -> bool {
        !self.into.trim().is_empty()
    }

    fn shooting(&self) -> Shooting {
        Shooting {
            subject: Subject::Cutscene(Some(self.cutscene.to_string())),
            rate: self.rate,
            size: self.size,
            frames: MOST_FRAMES_UNTIL_CLEAN,
            grain: Some(GRAIN_TOO_FINE_TO_SEE),
            hdr: self.hdr,
            after: Duration::ZERO,
            lasts: None,
            lighting: None,
            into: PathBuf::from(self.into.trim()),
        }
    }
}

fn not_started(source: io::Error) -> Error {
    Error::FilmerNotStarted { source }
}

impl Going {
    fn is_asked_to_stop(&self) {
        self.stops.store(true, Ordering::Relaxed);
    }
}

impl Filming {
    pub fn going_into(&self) -> Option<&Path> {
        self.going.as_ref().map(|going| going.into.as_path())
    }

    pub fn share(&self) -> Option<f32> {
        let Reached { pictures, of } = (*self.going.as_ref()?.reached.lock())?;

        Some(pictures as f32 / of.max(1) as f32)
    }

    pub fn stops(&self) {
        if let Some(going) = &self.going {
            going.is_asked_to_stop();
        }
    }

    pub fn is_stopping(&self) -> bool {
        self.going
            .as_ref()
            .is_some_and(|going| going.stops.load(Ordering::Relaxed))
    }

    pub fn begins(&mut self, asked: &ToFilm, scene: PathBuf, folders: Folders) -> Result<()> {
        if let Some(going) = &self.going {
            return Err(Error::FilmGoes {
                into: going.into.clone(),
            });
        }

        let shooting = asked.shooting();
        let into = shooting.into.clone();
        let stops = Arc::new(AtomicBool::new(false));
        let reached = Arc::new(Mutex::new(None));
        let (says, came) = channel();

        let (heeds, tells) = (Arc::clone(&stops), Arc::clone(&reached));

        let thread = Builder::new()
            .name(FILMER.to_owned())
            .spawn(move || {
                let filmed = without_a_window_beside(&folders, Validation::of_this_build())
                    .and_then(|gpu| {
                        shoots_a_film(
                            (&gpu, &scene),
                            &shooting,
                            (&folders, &Makes::from(|| Ok(Game::default()))),
                            &heeds,
                            &mut |reached| *tells.lock() = Some(reached),
                        )
                    });

                says.send(filmed).ok();
            })
            .map_err(not_started)?;

        self.going = Some(Going {
            into,
            stops,
            reached,
            came,
            thread,
        });

        Ok(())
    }

    pub fn finishes(&mut self) -> Option<Finished> {
        let going = self.going.as_ref()?;

        let outcome = match going.came.try_recv() {
            Ok(done) => done.map_err(|source| Error::Filming {
                into: going.into.clone(),
                source: Box::new(source),
            }),

            Err(TryRecvError::Empty) => return None,

            Err(TryRecvError::Disconnected) => Err(Error::FilmerStopped {
                into: going.into.clone(),
            }),
        };

        let Going { into, thread, .. } = mem::take(&mut self.going)?;

        thread.join().ok();

        Some(Finished { into, outcome })
    }
}

impl Drop for Filming {
    fn drop(&mut self) {
        if let Some(going) = self.going.take() {
            going.is_asked_to_stop();
            going.thread.join().ok();
        }
    }
}
