use std::{iter, path::Path, sync::Arc};

use ash::vk;
use laurus_platform::Size;

use crate::{
    brand::Brand,
    device::{self, Device},
    error::{Error, Result},
    upscaled::{Handed, Takes, Upscaled},
};

pub fn name_of_the_upscalers_part(_: &[u8]) -> Option<(Brand, &'static str)> {
    None
}

pub fn parts_of(_: Brand) -> impl Iterator<Item = &'static str> {
    iter::empty()
}

#[derive(Clone)]
pub enum Upscaler {}

impl Upscaler {
    pub fn open(_: &Device, brand: Brand, _: &Path) -> Result<Self> {
        Err(Error::DeviceCannotUpscale { brand })
    }

    pub const fn brand(&self) -> Brand {
        match *self {}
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
    pub fn new(upscaler: &Upscaler, _: Size, _: Size) -> Result<Self> {
        match *upscaler {}
    }

    pub fn suits(&self, _: &Upscaler, _: Size, _: Size) -> bool {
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
