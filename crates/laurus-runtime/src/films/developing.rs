use std::{
    convert::Infallible,
    mem,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use laurus_color::Tabled;
use laurus_core::av1::{Frame, Sequence};
use laurus_render::{FilmPicture, Gpu, Projected, Projector, Samples};
use laurus_video::{Film, Handover, Screen, Shot};

const LONGEST_WAIT_FOR_WHAT_STILL_ROLLS: Duration = Duration::from_secs(5);

#[derive(Clone, Default)]
pub struct LeftToTheProcessor(Arc<AtomicBool>);

pub struct Developing {
    gpu: Gpu,
    rolls: Sender<Infallible>,
    all_ended: Receiver<Infallible>,
}

pub struct Developer {
    path: PathBuf,
    tabled: Arc<Tabled>,
    left: LeftToTheProcessor,
    projector: Option<Projector>,
    gpu: Gpu,
    _rolls: Sender<Infallible>,
}

impl Developing {
    pub fn on(gpu: &Gpu) -> Self {
        let (rolls, all_ended) = channel();

        Self {
            gpu: gpu.clone(),
            rolls,
            all_ended,
        }
    }

    pub fn developer_of(&self, film: &Film, left: &LeftToTheProcessor) -> Developer {
        Developer {
            path: film.path().to_owned(),
            tabled: Arc::clone(film.tabled()),
            left: left.clone(),
            projector: None,
            gpu: self.gpu.clone(),
            _rolls: self.rolls.clone(),
        }
    }
}

impl Drop for Developing {
    fn drop(&mut self) {
        drop(mem::replace(&mut self.rolls, channel().0));
        self.all_ended
            .recv_timeout(LONGEST_WAIT_FOR_WHAT_STILL_ROLLS)
            .ok();
    }
}

impl Developer {
    fn projector(&mut self) -> laurus_render::Result<&mut Projector> {
        Ok(match &mut self.projector {
            Some(projector) => projector,
            none => none.insert(Projector::new(&self.gpu, Arc::clone(&self.tabled))?),
        })
    }
}

impl Screen for Developer {
    type Texels = Projected;
    type Taken = FilmPicture;
    type Error = laurus_render::Error;

    fn decodes_films(&self) -> bool {
        !self.left.0.load(Ordering::Relaxed)
    }

    fn takes(&mut self, sequence: &Sequence) -> laurus_render::Result<()> {
        self.projector()?.begins(sequence)
    }

    fn decodes(&mut self, frame: &Frame<'_>) -> laurus_render::Result<FilmPicture> {
        self.projector()?.decodes(frame)
    }

    fn develops(&mut self, shot: Shot<'_, FilmPicture>) -> laurus_render::Result<Projected> {
        let projector = self.projector()?;

        match shot {
            Shot::Taken(picture) => projector.projects(picture),

            Shot::Decoded(planes) => projector.projects_samples(&Samples {
                size: planes.size,
                subsampled: planes.subsampled,
                planes: [0, 1, 2].map(|plane| &*planes.samples[plane]),
            }),
        }
    }

    fn hands_over(&mut self, why: Handover<laurus_render::Error>) {
        if let Some(projector) = &mut self.projector {
            projector.lets_the_decoder_go();
        }

        if !self.left.0.swap(true, Ordering::Relaxed) {
            tracing::info!(
                why = &why as &dyn std::error::Error,
                video = %self.path.display(),
                "a video is decoded on the processor and not on the card"
            );
        }
    }
}
