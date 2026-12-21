mod ffx;
mod fsr;
mod generator;
mod intel;
mod views;
mod xess;

use std::{path::Path, sync::Arc};

use ash::vk;
use laurus_pe::{Digest, Pin};
use laurus_platform::Size;
use parking_lot::Mutex;

pub use self::generator::{Generation, Generator, parts_that_generate_frames};
use crate::{
    brand::Brand,
    device::{self, Device},
    error::{Error, Result},
    instance::{Within, within_the_upscaler},
    retired::Retired,
    upscaled::{Handed, Takes, Upscaled},
};

const fn pins_of(brand: Brand) -> &'static [Pin] {
    match brand {
        Brand::Fsr => &fsr::PINS,
        Brand::Xess => &xess::PINS,
    }
}

pub fn name_of_the_upscalers_part(bytes: &[u8]) -> Option<(Brand, &'static str)> {
    let digest = Digest::of(bytes);

    Brand::ALL
        .into_iter()
        .find_map(|brand| {
            pins_of(brand)
                .iter()
                .find(|pin| pin.digest == digest)
                .map(|pin| (brand, pin.name))
        })
        .or_else(|| generator::part_that_generates_frames(&digest).map(|name| (Brand::Fsr, name)))
}

pub fn parts_of(brand: Brand) -> impl Iterator<Item = &'static str> {
    pins_of(brand).iter().map(|pin| pin.name)
}

#[derive(Clone)]
enum By {
    Fsr(Arc<fsr::Entry>),
    Xess(Arc<xess::Entry>),
}

#[derive(Clone)]
pub struct Upscaler {
    by: By,
    device: Arc<device::Shared>,
}

impl Upscaler {
    pub fn open(device: &Device, brand: Brand, folder: &Path) -> Result<Self> {
        let device = device.shared();

        if !device.takes(brand) || !has_memory_the_host_never_sees(device) {
            return Err(Error::DeviceCannotUpscale { brand });
        }

        let _within = entered()?;

        let by = match brand {
            Brand::Fsr => By::Fsr(Arc::new(fsr::Entry::open(device, folder)?)),
            Brand::Xess => By::Xess(Arc::new(xess::Entry::open(device, folder)?)),
        };

        Ok(Self {
            by,
            device: Arc::clone(device),
        })
    }

    pub const fn brand(&self) -> Brand {
        match self.by {
            By::Fsr(_) => Brand::Fsr,
            By::Xess(_) => Brand::Xess,
        }
    }

    pub fn version(&self) -> &str {
        match &self.by {
            By::Fsr(entry) => entry.version(),
            By::Xess(entry) => entry.version(),
        }
    }
}

pub enum Context {
    Fsr(fsr::Context),
    Xess(xess::Context),
    Generation(generator::Context),
}

impl Context {
    pub fn destroy(self) {
        match entered() {
            Ok(_within) => match self {
                Self::Fsr(context) => context.destroy(),
                Self::Xess(context) => context.destroy(),
                Self::Generation(context) => context.destroy(),
            },

            Err(wrong) => tracing::error!(%wrong, "an upscaler was left behind"),
        }
    }

    fn record(
        &mut self,
        commands: vk::CommandBuffer,
        handed: &Handed,
        upscaled: &Upscaled,
    ) -> Result<()> {
        match self {
            Self::Fsr(context) => context.record(commands, handed, upscaled),
            Self::Xess(context) => context.record(commands, handed, upscaled),
            Self::Generation(_) => Err(Error::NotUpscaledFrom),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    UpTo {
        most: Size,
    },
    Preset {
        presets: xess::Presets,
        chosen: xess::Preset,
    },
}

impl Fit {
    fn suits(&self, shown: Size, rendered: Size) -> bool {
        match self {
            Self::UpTo { most } => *most == shown,

            Self::Preset { presets, chosen } => {
                presets.shown() == shown && presets.for_rendered(rendered) == Some(*chosen)
            }
        }
    }

    fn takes(&self, shown: Size, rendered: Size) -> bool {
        let below = rendered.width <= shown.width && rendered.height <= shown.height;

        match self {
            Self::UpTo { most } => {
                below && shown.width <= most.width && shown.height <= most.height
            }

            Self::Preset { presets, .. } => {
                presets.shown() == shown && presets.for_rendered(rendered).is_some()
            }
        }
    }

    const fn most(&self) -> Size {
        match self {
            Self::UpTo { most } => *most,
            Self::Preset { presets, .. } => presets.shown(),
        }
    }
}

pub struct Upscaling {
    context: Mutex<Option<Context>>,
    made_by: By,
    fit: Fit,
    takes: Takes,
    device: Arc<device::Shared>,
}

impl Upscaling {
    pub fn new(upscaler: &Upscaler, shown: Size, rendered: Size) -> Result<Self> {
        let _within = entered()?;
        let Upscaler { by, device } = upscaler;

        let (context, fit, takes) = match by {
            By::Fsr(entry) => (
                Context::Fsr(fsr::Context::new(entry, device, shown)?),
                Fit::UpTo { most: shown },
                Takes::InGeneral,
            ),

            By::Xess(entry) => {
                let (context, presets, chosen) =
                    xess::Context::new(entry, device, shown, rendered)?;

                (
                    Context::Xess(context),
                    Fit::Preset { presets, chosen },
                    Takes::ToBeSampled,
                )
            }
        };

        Ok(Self {
            context: Mutex::new(Some(context)),
            made_by: by.clone(),
            fit,
            takes,
            device: Arc::clone(device),
        })
    }

    pub fn suits(&self, upscaler: &Upscaler, shown: Size, rendered: Size) -> bool {
        let is_made_by = match (&self.made_by, &upscaler.by) {
            (By::Fsr(made), By::Fsr(asked)) => Arc::ptr_eq(made, asked),
            (By::Xess(made), By::Xess(asked)) => Arc::ptr_eq(made, asked),
            _ => false,
        };

        is_made_by && self.fit.suits(shown, rendered)
    }

    pub(crate) const fn takes(&self) -> Takes {
        self.takes
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    pub(crate) fn record(
        &self,
        commands: vk::CommandBuffer,
        handed: &Handed,
        upscaled: &Upscaled,
    ) -> Result<()> {
        let (rendered, shown) = (handed.rendered, handed.shown);

        if !self.fit.takes(shown, rendered) {
            return Err(Error::UpscaledPastItsSize {
                rendered,
                shown,
                most: self.fit.most(),
            });
        }

        let _within = entered()?;
        let mut context = self.context.lock();

        match context.as_mut() {
            Some(context) => context.record(commands, handed, upscaled),
            None => Ok(()),
        }
    }
}

impl Drop for Upscaling {
    fn drop(&mut self) {
        if let Some(context) = self.context.get_mut().take() {
            self.device.retire(Retired::Upscaling(context), None);
        }
    }
}

fn has_memory_the_host_never_sees(device: &device::Shared) -> bool {
    let offered = unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_memory_properties(device.physical())
    };
    let unsuited = vk::MemoryPropertyFlags::HOST_VISIBLE
        | vk::MemoryPropertyFlags::LAZILY_ALLOCATED
        | vk::MemoryPropertyFlags::PROTECTED;

    offered.memory_types_as_slice().iter().any(|kind| {
        kind.property_flags
            .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            && !kind.property_flags.intersects(unsuited)
    })
}

fn entered() -> Result<Within> {
    laurus_pe::enter().map_err(|source| Error::UpscalerNotEntered { source })?;

    Ok(within_the_upscaler())
}

#[cfg(test)]
mod tests {
    use super::{Brand, name_of_the_upscalers_part, parts_of};

    #[test]
    fn a_file_that_is_no_part_of_the_upscaler_is_told_from_one() {
        assert_eq!(name_of_the_upscalers_part(b"MZ"), None);
    }

    #[test]
    fn each_upscaler_has_parts_of_its_own() {
        let fsr: Vec<_> = parts_of(Brand::Fsr).collect();
        let xess: Vec<_> = parts_of(Brand::Xess).collect();

        assert!(!fsr.is_empty());
        assert!(!xess.is_empty());
        assert!(fsr.iter().all(|part| !xess.contains(part)));
    }
}
