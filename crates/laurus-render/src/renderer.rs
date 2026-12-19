use std::{ffi::CStr, time::Duration};

use laurus_platform::{Size, Window};
use laurus_vk::{
    Acquired, Complaints, Device, Instance, Presented, Surface, Swapchain, Validation,
};

use crate::error::Result;

const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const LONGEST_WAIT_FOR_AN_IMAGE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Presented,
    Skipped,
}

pub struct Renderer {
    swapchain: Swapchain,
    wanted: Size,
    stale: bool,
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

        Ok(Self {
            swapchain: Swapchain::new(&device, &surface, wanted)?,
            wanted,
            stale: false,
            instance,
        })
    }

    pub const fn resize(&mut self, size: Size) {
        self.wanted = size;
    }

    pub const fn size(&self) -> Size {
        self.swapchain.size()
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
        }

        match self.swapchain.acquire(LONGEST_WAIT_FOR_AN_IMAGE)? {
            Acquired::Frame(frame) => {
                self.stale = frame.clear(BLACK)? == Presented::Stale;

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
