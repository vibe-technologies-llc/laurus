mod dlss;
mod ffx;
mod fsr;
mod generator;
mod intel;
mod ngx;
mod traced;
mod views;
mod xess;

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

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
    runs::{Model, Preset, Runs},
    upscaled::{Handed, Takes, Upscaled},
};

const fn pins_of(brand: Brand) -> &'static [Pin] {
    match brand {
        Brand::Fsr => &fsr::PINS,
        Brand::Xess => &xess::PINS,
        Brand::Dlss => &dlss::PINS,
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
    Dlss(Arc<dlss::Entry>),
}

impl By {
    fn which(&self) -> usize {
        match self {
            Self::Fsr(entry) => Arc::as_ptr(entry).addr(),
            Self::Xess(entry) => Arc::as_ptr(entry).addr(),
            Self::Dlss(entry) => Arc::as_ptr(entry).addr(),
        }
    }
}

#[derive(Clone)]
pub struct Upscaler {
    by: By,
    model: Option<Model>,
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
            Brand::Dlss => By::Dlss(Arc::new(dlss::Entry::open(device, folder)?)),
        };

        Ok(Self {
            by,
            model: None,
            device: Arc::clone(device),
        })
    }

    pub const fn ask_for(&mut self, model: Option<Model>) {
        self.model = model;
    }

    pub const fn brand(&self) -> Brand {
        match self.by {
            By::Fsr(_) => Brand::Fsr,
            By::Xess(_) => Brand::Xess,
            By::Dlss(_) => Brand::Dlss,
        }
    }

    pub fn version(&self) -> Option<&str> {
        match &self.by {
            By::Fsr(entry) => Some(entry.version()),
            By::Xess(entry) => Some(entry.version()),
            By::Dlss(entry) => entry.version(),
        }
    }
}

pub enum Context {
    Fsr(fsr::Context),
    Xess(xess::Context),
    Dlss(dlss::Context),
    Generation(generator::Context),
}

impl Context {
    pub fn destroy(self) {
        match entered() {
            Ok(_within) => match self {
                Self::Fsr(context) => context.destroy(),
                Self::Xess(context) => context.destroy(),
                Self::Dlss(context) => context.destroy(),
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
            Self::Dlss(context) => context.record(commands, handed, upscaled),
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
        chosen: Preset,
    },
    Mode {
        asked: dlss::Asked,
    },
}

impl Fit {
    fn suits(&self, shown: Size, rendered: Size, model: Option<Model>) -> bool {
        match self {
            Self::UpTo { most } => *most == shown,

            Self::Preset { presets, chosen } => {
                presets.shown() == shown && presets.for_rendered(rendered) == Some(*chosen)
            }

            Self::Mode { asked } => {
                asked.shown == shown
                    && asked.rendered == rendered
                    && asked.model == model.unwrap_or(asked.mode.model())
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

            Self::Mode { asked } => asked.shown == shown && asked.rendered == rendered,
        }
    }

    const fn most(&self) -> Size {
        match self {
            Self::UpTo { most } => *most,
            Self::Preset { presets, .. } => presets.shown(),
            Self::Mode { asked } => asked.shown,
        }
    }
}

pub struct Upscaling {
    context: Mutex<Option<Context>>,
    made_by: usize,
    fit: Fit,
    takes: Takes,
    runs: Runs,
    has_failed: AtomicBool,
    device: Arc<device::Shared>,
}

impl Upscaling {
    pub fn new(upscaler: &Upscaler, shown: Size, rendered: Size) -> Result<Self> {
        let _within = entered()?;
        let Upscaler { by, model, device } = upscaler;

        let (context, fit, takes, runs) = match by {
            By::Fsr(entry) => (
                Context::Fsr(fsr::Context::new(entry, device, shown)?),
                Fit::UpTo { most: shown },
                Takes::InGeneral,
                Runs::Fsr {
                    version: entry.version().to_owned(),
                },
            ),

            By::Xess(entry) => {
                let (context, presets, chosen) =
                    xess::Context::new(entry, device, shown, rendered)?;

                (
                    Context::Xess(context),
                    Fit::Preset { presets, chosen },
                    Takes::ToBeSampled,
                    Runs::Xess {
                        preset: chosen,
                        version: entry.version().to_owned(),
                    },
                )
            }

            By::Dlss(entry) => {
                let (context, asked) =
                    dlss::Context::new(entry, device, (shown, rendered), *model)?;

                (
                    Context::Dlss(context),
                    Fit::Mode { asked },
                    Takes::ToBeSampled,
                    Runs::Dlss {
                        mode: asked.mode,
                        asked_for: asked.model,
                        version: entry.version(),
                    },
                )
            }
        };

        Ok(Self {
            context: Mutex::new(Some(context)),
            made_by: by.which(),
            fit,
            takes,
            runs,
            has_failed: AtomicBool::new(false),
            device: Arc::clone(device),
        })
    }

    pub fn suits(&self, upscaler: &Upscaler, shown: Size, rendered: Size) -> bool {
        self.made_by == upscaler.by.which() && self.fit.suits(shown, rendered, upscaler.model)
    }

    pub const fn runs(&self) -> &Runs {
        &self.runs
    }

    pub fn has_failed(&self) -> bool {
        self.has_failed.load(Ordering::Relaxed)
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

        let Some(context) = context.as_mut() else {
            return Ok(());
        };

        if let Err(wrong) = context.record(commands, handed, upscaled) {
            tracing::error!(%wrong, "a frame is shown as it was traced");

            self.has_failed.store(true, Ordering::Relaxed);

            traced::shown_as_it_was_traced(self.device.raw(), commands, handed, self.takes);
        }

        Ok(())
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
mod tests;
