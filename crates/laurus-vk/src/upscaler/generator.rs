mod ffx;

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use ash::vk;
use laurus_pe::{Digest, Library, Pin};
use laurus_platform::Size;
use parking_lot::Mutex;

use self::ffx::{Generating, Preparing, Transfer};
use super::{
    Context as Retiring, entered,
    ffx::{self as shared, DeviceContext, Resource, Version},
    fsr, views,
};
use crate::{
    brand::Brand,
    device::{self, Device},
    error::{Call, Crash, Error, Result},
    retired::Retired,
    upscaled::{Between, Generated},
};

pub(super) const GENERATES: Pin = Pin {
    name: "amd_fidelityfx_framegeneration_vk.dll",
    digest: Digest::written("f99433525534220b1ee1e49259e42c253f084cd01af2cff33f74356a1d20e1bc"),
};
const BRAND: Brand = Brand::Fsr;
const NITS_OF_ONE_IN_LINEAR_LIGHT: f32 = 80.0;
const CRASHES_RADV: &[&str] = &["4.0.2"];
const FIRST_FRAME: u64 = 1;

pub fn parts_that_generate_frames() -> impl Iterator<Item = &'static str> {
    [GENERATES.name].into_iter()
}

pub fn part_that_generates_frames(digest: &Digest) -> Option<&'static str> {
    (GENERATES.digest == *digest).then_some(GENERATES.name)
}

struct Entry {
    create: shared::CreateContext,
    destroy: shared::DestroyContext,
    configure: shared::Configure,
    dispatch: shared::Dispatch,
    functions: usize,
    version: Version,
    _library: Library,
}

impl Entry {
    fn open(device: &Arc<device::Shared>, folder: &Path) -> Result<Self> {
        let [loader, ..] = fsr::FAMILY;
        let within = entered()?;
        let library =
            Library::pinned(&folder.join(loader.name), &fsr::FAMILY).map_err(|source| {
                Error::UpscalerNotLoaded {
                    brand: BRAND,
                    source: Box::new(source),
                }
            })?;
        let export = |name: &'static str| {
            library.export(name).ok_or(Error::UpscalerLacks {
                brand: BRAND,
                function: name,
            })
        };

        let functions = laurus_pe::device_functions_through(views::looks_after(device))
            .map_err(|source| Error::UpscalerNotBridged { source })?;
        let (create, destroy, configure, query, dispatch) = unsafe {
            (
                std::mem::transmute::<usize, shared::CreateContext>(export("ffxCreateContext")?),
                std::mem::transmute::<usize, shared::DestroyContext>(export("ffxDestroyContext")?),
                std::mem::transmute::<usize, shared::Configure>(export("ffxConfigure")?),
                std::mem::transmute::<usize, shared::Query>(export("ffxQuery")?),
                std::mem::transmute::<usize, shared::Dispatch>(export("ffxDispatch")?),
            )
        };

        let offered = shared::versions_of(query, ffx::GENERATE, context_of(device, functions))
            .map_err(failed(Call::AskingForVersions))?;

        drop(within);

        Ok(Self {
            create,
            destroy,
            configure,
            dispatch,
            functions,
            version: newest_not_refused(offered, driver_of(device))?,
            _library: library,
        })
    }
}

pub struct Context {
    raw: shared::Context,
    entry: Arc<Entry>,
}

unsafe impl Send for Context {}

impl Context {
    pub fn destroy(mut self) {
        let code = unsafe { (self.entry.destroy)(&raw mut self.raw, std::ptr::null()) };

        if code != shared::DONE {
            tracing::error!(code, "a frame generation would not be let go");
        }
    }
}

#[derive(Clone)]
pub struct Generator {
    entry: Arc<Entry>,
    device: Arc<device::Shared>,
}

impl Generator {
    pub fn open(device: &Device, folder: &Path) -> Result<Self> {
        let device = device.shared();

        if !device.takes(BRAND) {
            return Err(Error::DeviceCannotUpscale { brand: BRAND });
        }

        let entry = Entry::open(device, folder)?;

        tracing::info!(
            version = entry.version.name,
            "opened AMD's FSR frame generation"
        );

        Ok(Self {
            entry: Arc::new(entry),
            device: Arc::clone(device),
        })
    }

    pub fn version(&self) -> &str {
        &self.entry.version.name
    }
}

pub struct Generation {
    context: Mutex<Option<Context>>,
    frame: AtomicU64,
    shown: Size,
    most_rendered: Size,
    device: Arc<device::Shared>,
}

impl Generation {
    pub fn new(generator: &Generator, shown: Size, most_rendered: Size) -> Result<Self> {
        let _within = entered()?;
        let Generator { entry, device } = generator;

        let raw = ffx::created(
            entry.create,
            context_of(device, entry.functions),
            entry.version.id,
            shown,
            most_rendered,
        )
        .map_err(failed(Call::CreatingAContext))?;

        Ok(Self {
            context: Mutex::new(Some(Context {
                raw,
                entry: Arc::clone(entry),
            })),
            frame: AtomicU64::new(FIRST_FRAME),
            shown,
            most_rendered,
            device: Arc::clone(device),
        })
    }

    pub const fn shown(&self) -> Size {
        self.shown
    }

    pub const fn most_rendered(&self) -> Size {
        self.most_rendered
    }

    pub fn frames_generated(&self) -> u64 {
        self.frame.load(Ordering::Relaxed) - FIRST_FRAME
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    pub(crate) fn record(
        &self,
        commands: vk::CommandBuffer,
        between: &Between,
        generated: &Generated,
    ) -> Result<()> {
        let Between {
            shown,
            depth,
            motion,
            output,
            rendered,
            size,
        } = *between;

        let fits = size == self.shown
            && rendered.width <= self.most_rendered.width
            && rendered.height <= self.most_rendered.height;

        if !fits {
            return Err(Error::GeneratedAtAnotherSize {
                shown: size,
                made_for: self.shown,
            });
        }

        let upscaled = &generated.upscaled;
        let _within = entered()?;
        let mut context = self.context.lock();

        let Some(Context { raw, entry }) = context.as_mut() else {
            return Ok(());
        };

        let frame = self.frame.fetch_add(1, Ordering::Relaxed);

        ffx::configured(entry.configure, raw, frame, size)
            .map_err(failed(Call::ConfiguringAGeneration))?;

        let preparing = Preparing {
            commands,
            frame,
            rendered,
            jitter: upscaled.jitter,
            milliseconds_since_the_last: upscaled.since_the_last.as_secs_f32() * 1000.0,
            starts_over: upscaled.starts_over,
            near: upscaled.near,
            field_of_view_down: upscaled.field_of_view_down,
            depth: Resource::depth(depth, rendered),
            motion: Resource::motion(motion, rendered),
            up: generated.up,
            right: generated.right,
            forward: generated.forward,
        };

        ffx::prepared(entry.dispatch, raw, &preparing)
            .map_err(failed(Call::PreparingAGeneration))?;

        let generating = Generating {
            commands,
            frame,
            shown: Resource::light(shown, size),
            output: Resource::light(output, size),
            size,
            starts_over: upscaled.starts_over,
            transfer: Transfer::LinearFromEighty,
            luminance: [0.0, NITS_OF_ONE_IN_LINEAR_LIGHT * generated.brightest],
        };

        ffx::generated(entry.dispatch, raw, &generating).map_err(failed(Call::Generating))
    }
}

impl Drop for Generation {
    fn drop(&mut self) {
        if let Some(context) = self.context.get_mut().take() {
            self.device
                .retire(Retired::Upscaling(Retiring::Generation(context)), None);
        }
    }
}

fn failed(call: Call) -> impl FnOnce(u32) -> Error {
    move |code| call.failed(BRAND)(i64::from(code))
}

fn context_of(device: &device::Shared, functions: usize) -> DeviceContext {
    DeviceContext {
        device: device.raw().handle(),
        physical: device.physical(),
        functions,
    }
}

fn numbers_in(name: &str) -> Vec<u32> {
    name.split('.')
        .map_while(|part| part.trim().parse().ok())
        .collect()
}

fn driver_of(device: &device::Shared) -> vk::DriverId {
    let mut told = vk::PhysicalDeviceDriverProperties::default();

    let mut asked = vk::PhysicalDeviceProperties2::default().push_next(&mut told);

    unsafe {
        device
            .instance()
            .raw()
            .get_physical_device_properties2(device.physical(), &mut asked);
    }

    told.driver_id
}

fn crash_of(version: &Version, driver: vk::DriverId) -> Option<Crash> {
    (driver == vk::DriverId::MESA_RADV && CRASHES_RADV.contains(&version.name.as_str()))
        .then_some(Crash::RadvOnHalfFloatImages)
}

fn newest_not_refused(offered: Vec<Version>, driver: vk::DriverId) -> Result<Version> {
    let mut newest_first: Vec<(Vec<u32>, Version)> = offered
        .into_iter()
        .map(|version| (numbers_in(&version.name), version))
        .collect();

    newest_first.sort_by(|(one, _), (other, _)| other.cmp(one));

    let mut refused = None;

    for (_, version) in newest_first {
        match crash_of(&version, driver) {
            None => return Ok(version),

            Some(crash) => {
                tracing::info!(
                    version = version.name,
                    %crash,
                    "passed over a version of AMD's FSR frame generation"
                );

                refused.get_or_insert(Error::GenerationRefused {
                    version: version.name,
                    crash,
                });
            }
        }
    }

    Err(refused.unwrap_or(Error::NoGenerator))
}

#[cfg(test)]
mod tests;
