use std::{ffi::CStr, time::Duration};

use laurus_color::ImageDescription;
use laurus_platform::{Size, Window};
use laurus_vk::{
    Acquired, Canvas, Complaints, Format, Graph, Pipeline, Presented, Recorder, Sampler, Swapchain,
    Validation,
};

use crate::{
    display::{display_for, display_seen_under},
    encoding::encoding_for,
    error::{Error, Result},
    eye::{Eye, Shot},
    gpu::Gpu,
    painter::Painter,
    shaders::{Display, Pattern, Waiting, developed, pattern, shown, waiting},
    world::World,
};

const WORKING: Format = Format::FourHalves;
const LONGEST_WAIT_FOR_AN_IMAGE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Presented,
    Skipped,
}

pub struct Seen<'a> {
    pub world: &'a World,
    pub eye: &'a mut Eye,
    pub shot: Shot<'a>,
}

pub enum Showing<'a> {
    Pattern,
    Waiting { since: Duration },
    World(Box<Seen<'a>>),
}

enum Backdrop {
    Pattern,
    Waiting { since: Duration },
}

pub struct Renderer {
    recorder: Recorder,
    pattern: Pipeline,
    waiting: Pipeline,
    shown: Pipeline,
    painter: Painter,
    developed: Pipeline,
    display: Display,
    swapchain: Swapchain,
    wanted: Size,
    stale: bool,
    pixels: ImageDescription,
    gpu: Gpu,
}

impl Renderer {
    pub fn new<W: Window + ?Sized>(
        window: &W,
        application: &CStr,
        validation: Validation,
    ) -> Result<Self> {
        let (gpu, surface) = Gpu::for_a_window(window, application, validation)?;
        let wanted = window.size();

        let swapchain = Swapchain::new(gpu.device(), &surface, wanted)?;

        Ok(Self {
            recorder: Recorder::new(gpu.device())?,
            pattern: pattern_into(&Canvas::of_pictures(gpu.device(), WORKING))?,
            waiting: waiting_into(&Canvas::of_pictures(gpu.device(), WORKING))?,
            shown: shown_into(&swapchain.canvas())?,
            painter: Painter::new(&gpu)?,
            developed: developed_into(&swapchain.canvas())?,
            display: display_for(&ImageDescription::UNDESCRIBED).ok_or(Error::NoDisplay)?,
            swapchain,
            wanted,
            stale: false,
            pixels: ImageDescription::UNDESCRIBED,
            gpu,
        })
    }

    pub const fn resize(&mut self, size: Size) {
        self.wanted = size;
    }

    pub const fn size(&self) -> Size {
        self.swapchain.size()
    }

    pub const fn pixels(&self) -> &ImageDescription {
        &self.pixels
    }

    pub fn would_encode_for(&self, preferred: &ImageDescription) -> ImageDescription {
        encoding_for(preferred, self.swapchain.passes_pixels_through())
    }

    pub fn encode_as(&mut self, pixels: ImageDescription) -> Result<()> {
        self.display = display_for(&pixels).ok_or(Error::NoDisplay)?;
        self.pixels = pixels;

        Ok(())
    }

    pub fn device_took(&self) -> Option<Duration> {
        let timed = self.recorder.timed();

        (!timed.is_empty()).then(|| timed.iter().map(|one| one.took).sum())
    }

    pub fn complaints(&self) -> Complaints {
        self.gpu.complaints()
    }

    pub const fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    fn fit(&mut self) -> Result<()> {
        if !self.stale && self.wanted == self.swapchain.size() {
            return Ok(());
        }

        self.swapchain.resize(self.wanted)?;
        self.stale = false;

        let canvas = self.swapchain.canvas();

        if !self.shown.fits(&canvas) {
            self.shown = shown_into(&canvas)?;
            self.developed = developed_into(&canvas)?;
        }

        Ok(())
    }

    pub fn draw(&mut self, showing: Showing<'_>) -> Result<Drawn> {
        if self.wanted.width == 0 || self.wanted.height == 0 {
            return Ok(Drawn::Skipped);
        }

        self.fit()?;

        let size = self.swapchain.size();
        let (mut seen, backdrop) = match showing {
            Showing::World(seen) => {
                let Seen { world, eye, shot } = *seen;

                let readied = eye.readied(world, &Shot { size, ..shot })?;

                (Some((world, eye, readied)), Backdrop::Pattern)
            }

            Showing::Pattern => (None, Backdrop::Pattern),
            Showing::Waiting { since } => (None, Backdrop::Waiting { since }),
        };

        let frame = match self.swapchain.acquire(LONGEST_WAIT_FOR_AN_IMAGE)? {
            Acquired::Frame(frame) => frame,
            Acquired::NotReady => return Ok(Drawn::Skipped),

            Acquired::OutOfDate => {
                self.stale = true;

                return Ok(Drawn::Skipped);
            }
        };
        let (mut graph, screen) = Graph::presenting(frame);

        match &seen {
            Some((world, eye, readied)) => {
                let display =
                    display_seen_under(&self.pixels, readied.view().white).unwrap_or(self.display);
                let painted = self.painter.painted(&mut graph, world, eye, readied)?;

                graph
                    .fill(screen, &self.developed, &display.bytes())
                    .reads(developed::bound::WORKING, painted.light)
                    .reads(developed::bound::METERED, painted.metered)
                    .reads(developed::bound::GLARE, painted.glare)
                    .samples_with(developed::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);
            }

            None => {
                let blank = graph.picture(size, WORKING);

                let working = match backdrop {
                    Backdrop::Pattern => {
                        let pattern = Pattern {
                            headroom: self.display.headroom,
                        };

                        graph.fill(blank, &self.pattern, &pattern.bytes())
                    }

                    Backdrop::Waiting { since } => {
                        let waiting = Waiting {
                            seconds: since.as_secs_f32(),
                            across_over_down: size.width as f32 / size.height as f32,
                        };

                        graph.fill(blank, &self.waiting, &waiting.bytes())
                    }
                }
                .picture();

                graph
                    .fill(screen, &self.shown, &self.display.bytes())
                    .reads(shown::bound::WORKING, working);
            }
        }

        self.stale = self.recorder.run(graph)?.presented() == Some(Presented::Stale);

        if let Some((_, eye, readied)) = seen.take() {
            eye.saw(readied);
        }

        Ok(Drawn::Presented)
    }
}

pub fn pattern_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &pattern::PROGRAM,
        &pattern::VERTEX_MAIN,
        &pattern::FRAGMENT_MAIN,
    )?)
}

pub fn waiting_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &waiting::PROGRAM,
        &waiting::VERTEX_MAIN,
        &waiting::FRAGMENT_MAIN,
    )?)
}

pub fn shown_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &shown::PROGRAM,
        &shown::VERTEX_MAIN,
        &shown::FRAGMENT_MAIN,
    )?)
}

pub fn developed_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &developed::PROGRAM,
        &developed::VERTEX_MAIN,
        &developed::FRAGMENT_MAIN,
    )?)
}
