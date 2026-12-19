use std::{ffi::CStr, time::Duration};

use laurus_color::ImageDescription;
use laurus_platform::{Size, Window};
use laurus_vk::{
    Acquired, Complaints, Device, Graph, Instance, Pipeline, Presented, Recorder, Surface,
    Swapchain, Validation,
};

use crate::{
    display::display_for,
    encoding::encoding_for,
    error::{Error, Result},
    shaders::{Display, pattern},
};

const LONGEST_WAIT_FOR_AN_IMAGE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Presented,
    Skipped,
}

pub struct Renderer {
    recorder: Recorder,
    pattern: Pipeline,
    display: Display,
    swapchain: Swapchain,
    wanted: Size,
    stale: bool,
    pixels: ImageDescription,
    instance: Instance,
}

impl Renderer {
    pub fn new<W: Window + ?Sized>(
        window: &W,
        application: &CStr,
        validation: Validation,
    ) -> Result<Self> {
        let instance = Instance::new(application, validation)?;
        let surface = Surface::of(window.presented_through(), &instance)?;

        let device = Device::open_to_present(&instance, &surface)?;
        let wanted = window.size();

        let swapchain = Swapchain::new(&device, &surface, wanted)?;

        Ok(Self {
            recorder: Recorder::new(&device)?,
            pattern: pattern_into(&swapchain)?,
            display: display_for(&ImageDescription::UNDESCRIBED).ok_or(Error::NoDisplay)?,
            swapchain,
            wanted,
            stale: false,
            pixels: ImageDescription::UNDESCRIBED,
            instance,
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

    pub fn complaints(&self) -> Complaints {
        self.instance.complaints()
    }

    pub fn draw(&mut self) -> Result<Drawn> {
        if self.wanted.width == 0 || self.wanted.height == 0 {
            return Ok(Drawn::Skipped);
        }

        if self.stale || self.wanted != self.swapchain.size() {
            self.swapchain.resize(self.wanted)?;
            self.stale = false;

            if !self.pattern.fits(&self.swapchain.canvas()) {
                self.pattern = pattern_into(&self.swapchain)?;
            }
        }

        match self.swapchain.acquire(LONGEST_WAIT_FOR_AN_IMAGE)? {
            Acquired::Frame(frame) => {
                let (mut graph, shown) = Graph::presenting(frame);

                graph.fill(shown, &self.pattern, &self.display.bytes());

                self.stale = self.recorder.run(graph)?.presented() == Some(Presented::Stale);

                Ok(Drawn::Presented)
            }

            Acquired::NotReady => Ok(Drawn::Skipped),

            Acquired::OutOfDate => {
                self.stale = true;

                Ok(Drawn::Skipped)
            }
        }
    }
}

fn pattern_into(swapchain: &Swapchain) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        &swapchain.canvas(),
        &pattern::PROGRAM,
        &pattern::VERTEX_MAIN,
        &pattern::FRAGMENT_MAIN,
    )?)
}
