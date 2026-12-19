use std::{iter, path::Path, sync::Arc};

use ash::vk;
use laurus_platform::Size;

use crate::{
    device::{self, Device},
    error::{Error, Result},
    upscaled::{Handed, Upscaled},
};

pub fn name_of_the_upscalers_part(_: &[u8]) -> Option<&'static str> {
    None
}

pub fn parts_of_the_upscaler() -> impl Iterator<Item = &'static str> {
    iter::empty()
}

#[derive(Clone)]
pub enum Upscaler {}

impl Upscaler {
    pub fn open(_: &Device, _: &Path) -> Result<Self> {
        Err(Error::DeviceCannotUpscale)
    }

    pub fn version(&self) -> &str {
        match *self {}
    }
}

pub enum Context {}

impl Context {
    pub fn destroy(self) {
        match self {}
    }
}

pub enum Upscaling {}

impl Upscaling {
    pub fn new(upscaler: &Upscaler, _: Size) -> Result<Self> {
        match *upscaler {}
    }

    pub const fn most(&self) -> Size {
        match *self {}
    }

    pub(crate) fn is_of(&self, _: &Arc<device::Shared>) -> bool {
        match *self {}
    }

    pub(crate) fn record(&self, _: vk::CommandBuffer, _: &Handed, _: &Upscaled) -> Result<()> {
        match *self {}
    }
}
