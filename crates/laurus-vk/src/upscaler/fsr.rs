use std::{path::Path, sync::Arc};

use ash::vk;
use laurus_pe::{Digest, Library, Pin};
use laurus_platform::Size;

use super::{
    entered,
    ffx::{self, DeviceContext, Frame, Resource, Version},
    generator, views,
};
use crate::{
    brand::Brand,
    device,
    error::{Call, Error, Result},
    upscaled::{Handed, Upscaled},
};

pub const PINS: [Pin; 2] = [
    Pin {
        name: "amd_fidelityfx_loader_vk.dll",
        digest: Digest::written("32f2101da3660120b06030d57479f01515421e6dd36b3228498a9dc9869cf090"),
    },
    Pin {
        name: "amd_fidelityfx_upscaler_vk.dll",
        digest: Digest::written("e3f11bb4dd1f87dd300caafb62e0b15d033e40dfeeac0369f022547ae60dd428"),
    },
];
pub(super) const FAMILY: [Pin; 3] = [PINS[0], PINS[1], generator::GENERATES];
const LEARNED: u32 = 4;
const BRAND: Brand = Brand::Fsr;

pub struct Entry {
    create: ffx::CreateContext,
    destroy: ffx::DestroyContext,
    dispatch: ffx::Dispatch,
    functions: usize,
    version: Version,
    _library: Library,
}

impl Entry {
    pub fn open(device: &Arc<device::Shared>, folder: &Path) -> Result<Self> {
        let [loader, _] = PINS;
        let within = entered()?;
        let library = Library::pinned(&folder.join(loader.name), &FAMILY).map_err(|source| {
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
        let (create, destroy, query, dispatch) = unsafe {
            (
                std::mem::transmute::<usize, ffx::CreateContext>(export("ffxCreateContext")?),
                std::mem::transmute::<usize, ffx::DestroyContext>(export("ffxDestroyContext")?),
                std::mem::transmute::<usize, ffx::Query>(export("ffxQuery")?),
                std::mem::transmute::<usize, ffx::Dispatch>(export("ffxDispatch")?),
            )
        };

        let offered = ffx::versions_of_upscaling(query, context_of(device, functions))
            .map_err(failed(Call::AskingForVersions))?;

        drop(within);

        let version = newest_that_learned(offered).ok_or(Error::NoUpscalerThatLearned)?;

        tracing::info!(version = version.name, "opened AMD's FSR upscaler");

        Ok(Self {
            create,
            destroy,
            dispatch,
            functions,
            version,
            _library: library,
        })
    }

    pub fn version(&self) -> &str {
        &self.version.name
    }
}

pub struct Context {
    raw: ffx::Context,
    device: vk::Device,
    entry: Arc<Entry>,
}

unsafe impl Send for Context {}

impl Context {
    pub fn new(entry: &Arc<Entry>, device: &device::Shared, most: Size) -> Result<Self> {
        let _within = entered()?;

        let raw = ffx::created(
            entry.create,
            context_of(device, entry.functions),
            entry.version.id,
            most,
            told,
        )
        .map_err(failed(Call::CreatingAContext))?;

        Ok(Self {
            raw,
            device: device.raw().handle(),
            entry: Arc::clone(entry),
        })
    }

    pub fn destroy(mut self) {
        let code = unsafe { (self.entry.destroy)(&raw mut self.raw, std::ptr::null()) };

        if code != ffx::DONE {
            tracing::error!(code, "an upscaler would not be let go");
        }
    }

    pub fn record(
        &mut self,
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

        let frame = Frame {
            commands,
            light: Resource::light(light.image, rendered),
            depth: Resource::depth(depth.image, rendered),
            motion: Resource::motion(motion.image, rendered),
            output: Resource::light(output.image, shown),
            rendered,
            shown,
            jitter: upscaled.jitter,
            milliseconds_since_the_last: upscaled.since_the_last.as_secs_f32() * 1000.0,
            exposed: upscaled.exposed,
            starts_over: upscaled.starts_over,
            near: upscaled.near,
            field_of_view_down: upscaled.field_of_view_down,
        };

        let _recording = views::recording_for(self.device);

        ffx::dispatched(self.entry.dispatch, &mut self.raw, &frame).map_err(failed(Call::Upscaling))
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
    use super::{Version, newest_that_learned};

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
}
