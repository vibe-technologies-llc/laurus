mod ffx;
mod views;

use std::{path::Path, sync::Arc};

use ash::vk;
use laurus_pe::{Digest, Library, Pin};
use laurus_platform::Size;
use parking_lot::Mutex;

use self::ffx::{DeviceContext, Frame, Resource, Version};
use crate::{
    device::{self, Device},
    error::{Call, Error, Result},
    instance::{Within, within_the_upscaler},
    retired::Retired,
    upscaled::{Handed, Upscaled},
};

const PINS: [Pin; 2] = [
    Pin {
        name: "amd_fidelityfx_loader_vk.dll",
        digest: Digest::written("32f2101da3660120b06030d57479f01515421e6dd36b3228498a9dc9869cf090"),
    },
    Pin {
        name: "amd_fidelityfx_upscaler_vk.dll",
        digest: Digest::written("e3f11bb4dd1f87dd300caafb62e0b15d033e40dfeeac0369f022547ae60dd428"),
    },
];
const LEARNED: u32 = 4;

pub fn name_of_the_upscalers_part(bytes: &[u8]) -> Option<&'static str> {
    let digest = Digest::of(bytes);

    PINS.iter()
        .find(|pin| pin.digest == digest)
        .map(|pin| pin.name)
}

pub fn parts_of_the_upscaler() -> impl Iterator<Item = &'static str> {
    PINS.iter().map(|pin| pin.name)
}

struct Entry {
    create: ffx::CreateContext,
    destroy: ffx::DestroyContext,
    dispatch: ffx::Dispatch,
    functions: usize,
    version: Version,
    _library: Library,
}

#[derive(Clone)]
pub struct Upscaler {
    entry: Arc<Entry>,
    device: Arc<device::Shared>,
}

impl Upscaler {
    pub fn open(device: &Device, folder: &Path) -> Result<Self> {
        let device = device.shared();

        if !device.takes_an_upscaler() || !has_memory_the_host_never_sees(device) {
            return Err(Error::DeviceCannotUpscale);
        }

        let [loader, _] = PINS;
        let within = entered()?;
        let library = Library::pinned(&folder.join(loader.name), &PINS).map_err(|source| {
            Error::UpscalerNotLoaded {
                source: Box::new(source),
            }
        })?;
        let export = |name: &'static str| {
            library
                .export(name)
                .ok_or(Error::UpscalerLacks { function: name })
        };

        let functions = laurus_pe::device_functions_through(views::looks_after(device))
            .map_err(|source| Error::UpscalerNotBridged { source })?;
        let (create, destroy, query, dispatch) = unsafe {
            (
                std::mem::transmute::<usize, ffx::CreateContext>(export("ffxCreateContext")?),
                std::mem::transmute::<usize, ffx::DestroyContext>(export("ffxDestroyContext")?),
                std::mem::transmute::<usize, ffx::Query>(export("ffxQuery")?),
                std::mem::transmute::<usize, ffx::Dispatch>(export("ffxDispatch")?),
            )
        };

        let offered = ffx::versions_of_upscaling(query, context_of(device, functions))
            .map_err(Call::AskingForVersions.failed())?;

        drop(within);

        let version = newest_that_learned(offered).ok_or(Error::NoUpscalerThatLearned)?;

        tracing::info!(version = version.name, "opened AMD's FSR upscaler");

        Ok(Self {
            entry: Arc::new(Entry {
                create,
                destroy,
                dispatch,
                functions,
                version,
                _library: library,
            }),
            device: Arc::clone(device),
        })
    }

    pub fn version(&self) -> &str {
        &self.entry.version.name
    }
}

pub struct Context {
    raw: ffx::Context,
    entry: Arc<Entry>,
}

unsafe impl Send for Context {}

impl Context {
    pub fn destroy(mut self) {
        match entered() {
            Ok(_within) => {
                let code = unsafe { (self.entry.destroy)(&raw mut self.raw, std::ptr::null()) };

                if code != ffx::DONE {
                    tracing::error!(code, "an upscaler would not be let go");
                }
            }

            Err(wrong) => tracing::error!(%wrong, "an upscaler was left behind"),
        }
    }
}

pub struct Upscaling {
    context: Mutex<Option<Context>>,
    most: Size,
    device: Arc<device::Shared>,
}

impl Upscaling {
    pub fn new(upscaler: &Upscaler, most: Size) -> Result<Self> {
        let _within = entered()?;
        let Upscaler { entry, device } = upscaler;

        let raw = ffx::created(
            entry.create,
            context_of(device, entry.functions),
            entry.version.id,
            most,
            told,
        )
        .map_err(Call::CreatingAContext.failed())?;

        Ok(Self {
            context: Mutex::new(Some(Context {
                raw,
                entry: Arc::clone(entry),
            })),
            most,
            device: Arc::clone(device),
        })
    }

    pub const fn most(&self) -> Size {
        self.most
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
        let Handed {
            light,
            depth,
            motion,
            output,
            rendered,
            shown,
        } = *handed;

        let fits = shown.width <= self.most.width
            && shown.height <= self.most.height
            && rendered.width <= shown.width
            && rendered.height <= shown.height;

        if !fits {
            return Err(Error::UpscaledPastItsSize {
                rendered,
                shown,
                most: self.most,
            });
        }

        let frame = Frame {
            commands,
            light: Resource::light(light, rendered),
            depth: Resource::depth(depth, rendered),
            motion: Resource::motion(motion, rendered),
            output: Resource::light(output, shown),
            rendered,
            shown,
            jitter: upscaled.jitter,
            milliseconds_since_the_last: upscaled.since_the_last.as_secs_f32() * 1000.0,
            exposed: upscaled.exposed,
            starts_over: upscaled.starts_over,
            near: upscaled.near,
            field_of_view_down: upscaled.field_of_view_down,
        };

        let _within = entered()?;
        let mut context = self.context.lock();

        match context.as_mut() {
            Some(Context { raw, entry }) => {
                ffx::dispatched(entry.dispatch, raw, &frame).map_err(Call::Upscaling.failed())
            }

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

fn context_of(device: &device::Shared, functions: usize) -> DeviceContext {
    DeviceContext {
        device: device.raw().handle(),
        physical: device.physical(),
        functions,
    }
}

fn entered() -> Result<Within> {
    laurus_pe::enter().map_err(|source| Error::UpscalerNotEntered { source })?;

    Ok(within_the_upscaler())
}

fn newest_that_learned(offered: Vec<Version>) -> Option<Version> {
    offered
        .into_iter()
        .map(|version| (numbers_in(&version.name), version))
        .filter(|(numbers, _)| numbers.first() >= Some(&LEARNED))
        .max_by(|(one, _), (other, _)| one.cmp(other))
        .map(|(_, version)| version)
}

fn numbers_in(name: &str) -> Vec<u32> {
    name.split('.')
        .map_while(|part| part.trim().parse().ok())
        .collect()
}

unsafe extern "win64" fn told(kind: u32, message: *const u16) {
    let Some(message) = (unsafe { read_wide(message) }) else {
        return;
    };

    tracing::warn!(kind, message, "FSR");
}

const MOST_OF_A_MESSAGE: usize = 4096;

unsafe fn read_wide(text: *const u16) -> Option<String> {
    if text.is_null() {
        return None;
    }

    let units: Vec<u16> = (0..MOST_OF_A_MESSAGE)
        .map(|at| unsafe { text.add(at).read_unaligned() })
        .take_while(|unit| *unit != 0)
        .collect();

    Some(String::from_utf16_lossy(&units))
}

#[cfg(test)]
mod tests {
    use super::{Version, name_of_the_upscalers_part, newest_that_learned};

    fn offered(names: &[&str]) -> Vec<Version> {
        (1..)
            .zip(names)
            .map(|(id, name)| Version {
                id,
                name: (*name).to_owned(),
            })
            .collect()
    }

    #[test]
    fn the_newest_version_is_taken_by_its_numbers_and_not_by_its_letters() {
        let newest = newest_that_learned(offered(&["3.1.6", "4.1.2", "4.0.10", "4.0.9"]));

        assert_eq!(newest.expect("a version").name, "4.1.2");
    }

    #[test]
    fn a_device_offered_no_version_that_learned_is_given_none() {
        assert_eq!(newest_that_learned(offered(&["3.1.6", "2.3.4", ""])), None);
        assert_eq!(newest_that_learned(Vec::new()), None);
    }

    #[test]
    fn a_file_that_is_no_part_of_the_upscaler_is_told_from_one() {
        assert_eq!(name_of_the_upscalers_part(b"MZ"), None);
    }
}
