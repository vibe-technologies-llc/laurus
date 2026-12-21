use std::{iter, path::Path, sync::Arc};

use ash::vk;
use laurus_platform::Size;

use crate::{
    brand::Brand,
    device::{self, Device},
    error::{Error, Result},
    runs::{Model, Runs},
    upscaled::{Between, Generated, Handed, Takes, Upscaled},
};

pub fn name_of_the_upscalers_part(_: &[u8]) -> Option<(Brand, &'static str)> {
    None
}

pub fn parts_of(_: Brand) -> impl Iterator<Item = &'static str> {
    iter::empty()
}

pub fn parts_that_generate_frames() -> impl Iterator<Item = &'static str> {
    iter::empty()
}

#[derive(Clone)]
pub enum Upscaler {}

impl Upscaler {
    pub fn open(_: &Device, brand: Brand, _: &Path) -> Result<Self> {
        Err(Error::DeviceCannotUpscale { brand })
    }

    pub const fn ask_for(&mut self, _: Option<Model>) {
        match *self {}
    }

    pub const fn brand(&self) -> Brand {
        match *self {}
    }

    pub fn version(&self) -> Option<&str> {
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
    pub fn new(upscaler: &Upscaler, _: Size, _: Size) -> Result<Self> {
        match *upscaler {}
    }

    pub fn suits(&self, _: &Upscaler, _: Size, _: Size) -> bool {
        match *self {}
    }

    pub const fn runs(&self) -> &Runs {
        match *self {}
    }

    pub fn has_failed(&self) -> bool {
        match *self {}
    }

    pub(crate) const fn takes(&self) -> Takes {
        match *self {}
    }

    pub(crate) fn is_of(&self, _: &Arc<device::Shared>) -> bool {
        match *self {}
    }

    pub(crate) fn record(&self, _: vk::CommandBuffer, _: &Handed, _: &Upscaled) -> Result<()> {
        match *self {}
    }
}

#[derive(Clone)]
pub enum Generator {}

impl Generator {
    pub fn open(_: &Device, _: &Path) -> Result<Self> {
        Err(Error::NoGenerator)
    }

    pub fn version(&self) -> &str {
        match *self {}
    }
}

pub enum Generation {}

impl Generation {
    pub fn new(generator: &Generator, _: Size, _: Size) -> Result<Self> {
        match *generator {}
    }

    pub const fn shown(&self) -> Size {
        match *self {}
    }

    pub const fn most_rendered(&self) -> Size {
        match *self {}
    }

    pub fn frames_generated(&self) -> u64 {
        match *self {}
    }

    pub(crate) fn is_of(&self, _: &Arc<device::Shared>) -> bool {
        match *self {}
    }

    pub(crate) fn record(&self, _: vk::CommandBuffer, _: &Between, _: &Generated) -> Result<()> {
        match *self {}
    }
}
