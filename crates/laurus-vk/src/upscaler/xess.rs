use std::{
    ffi::{CStr, c_char, c_void},
    path::Path,
    ptr,
    sync::Arc,
};

use ash::vk;
use laurus_pe::{Digest, Library, Pin};
use laurus_platform::Size;

use super::intel::{self, Across, Executed, Frame, Initialised, Picture};
use crate::{
    brand::Brand,
    device,
    error::{Call, Error, Result},
    features::{self, Unread},
    require::{EXTENSIONS, Features},
    upscaled::{Handed, Upscaled},
};

pub const PINS: [Pin; 1] = [Pin {
    name: "libxess.dll",
    digest: Digest::written("e8162cd6fa810cb09bd9b54827ed692a097ce35f618e7f65c006493bd8e7140f"),
}];
const BRAND: Brand = Brand::Xess;
const MOST_EXTENSIONS_ASKED: u32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    UltraPerformance = 100,
    Performance = 101,
    Balanced = 102,
    Quality = 103,
    UltraQuality = 104,
    UltraQualityPlus = 105,
    NativeAntiAliasing = 106,
}

impl Preset {
    const BEST_FIRST: [Self; 7] = [
        Self::NativeAntiAliasing,
        Self::UltraQualityPlus,
        Self::UltraQuality,
        Self::Quality,
        Self::Balanced,
        Self::Performance,
        Self::UltraPerformance,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presets {
    shown: Size,
    least: [Size; 7],
}

impl Presets {
    pub fn for_rendered(&self, rendered: Size) -> Option<Preset> {
        let within = |least: &Size, most: Size| {
            least.width <= rendered.width
                && least.height <= rendered.height
                && rendered.width <= most.width
                && rendered.height <= most.height
        };

        Preset::BEST_FIRST
            .into_iter()
            .zip(&self.least)
            .find(|(_, least)| within(least, self.shown))
            .map(|(quality, _)| quality)
    }

    pub const fn shown(&self) -> Size {
        self.shown
    }
}

pub struct Entry {
    create: intel::CreateContext,
    destroy: intel::DestroyContext,
    logging: intel::SetLoggingCallback,
    optimal: intel::OptimalInput,
    init: intel::Init,
    execute: intel::Execute,
    version: String,
    _library: Library,
}

impl Entry {
    pub fn open(device: &Arc<device::Shared>, folder: &Path) -> Result<Self> {
        let [library] = PINS;
        let library = Library::pinned(&folder.join(library.name), &PINS).map_err(|source| {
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

        let (get_version, extensions, features) = unsafe {
            (
                std::mem::transmute::<usize, intel::GetVersion>(export("xessGetVersion")?),
                std::mem::transmute::<usize, intel::RequiredExtensions>(export(
                    "xessVKGetRequiredDeviceExtensions",
                )?),
                std::mem::transmute::<usize, intel::RequiredFeatures>(export(
                    "xessVKGetRequiredDeviceFeatures",
                )?),
            )
        };
        let entry = unsafe {
            Self {
                create: std::mem::transmute::<usize, intel::CreateContext>(export(
                    "xessVKCreateContext",
                )?),
                destroy: std::mem::transmute::<usize, intel::DestroyContext>(export(
                    "xessDestroyContext",
                )?),
                logging: std::mem::transmute::<usize, intel::SetLoggingCallback>(export(
                    "xessSetLoggingCallback",
                )?),
                optimal: std::mem::transmute::<usize, intel::OptimalInput>(export(
                    "xessGetOptimalInputResolution",
                )?),
                init: std::mem::transmute::<usize, intel::Init>(export("xessVKInit")?),
                execute: std::mem::transmute::<usize, intel::Execute>(export("xessVKExecute")?),
                version: version_of(get_version)?,
                _library: library,
            }
        };

        grants_what_it_asks(device, extensions, features)?;

        let tried = Raw::created(&entry, device)?;

        tried.destroy(&entry);

        tracing::info!(version = entry.version, "opened Intel's XeSS upscaler");

        Ok(entry)
    }

    pub fn version(&self) -> &str {
        &self.version
    }
}

fn version_of(get_version: intel::GetVersion) -> Result<String> {
    let mut version = intel::Version::default();

    intel::done(unsafe { get_version(&raw mut version) })
        .map_err(failed(Call::AskingForVersions))?;

    Ok(format!(
        "{}.{}.{}",
        version.major, version.minor, version.patch
    ))
}

fn grants_what_it_asks(
    device: &device::Shared,
    extensions: intel::RequiredExtensions,
    features: intel::RequiredFeatures,
) -> Result<()> {
    let instance = device.instance().raw().handle();
    let physical = device.physical();

    let mut count = 0;
    let mut names: *const *const c_char = ptr::null();

    intel::done(unsafe { extensions(instance, physical, &raw mut count, &raw mut names) })
        .map_err(failed(Call::AskingWhatItNeeds))?;

    let count = if names.is_null() {
        0
    } else {
        count.min(MOST_EXTENSIONS_ASKED)
    };

    for at in 0..count as usize {
        let name = unsafe { CStr::from_ptr(*names.add(at)) };
        let is_enabled = EXTENSIONS.contains(&name) || BRAND.extensions().contains(&name);

        if !is_enabled {
            return Err(Error::UpscalerWantsAnExtension {
                brand: BRAND,
                name: name.to_owned(),
            });
        }
    }

    let mut chain: *mut c_void = ptr::null_mut();

    intel::done(unsafe { features(instance, physical, &raw mut chain) })
        .map_err(failed(Call::AskingWhatItNeeds))?;

    let wanted = unsafe { features::wanted_in(chain) }.map_err(|unread| match unread {
        Unread::Structure(structure) => Error::UpscalerWantsAStructure {
            brand: BRAND,
            structure: structure.as_raw(),
        },
        Unread::Endless => Error::UpscalerWantsEndlessly { brand: BRAND },
    })?;
    let granted = Features::required().and(Features::of(BRAND));

    match features::beyond(wanted, granted) {
        Some(feature) => Err(Error::UpscalerWantsAFeature {
            brand: BRAND,
            feature,
        }),

        None => Ok(()),
    }
}

struct Raw(intel::Context);

impl Raw {
    fn created(entry: &Entry, device: &device::Shared) -> Result<Self> {
        let mut context = intel::no_context();

        intel::done(unsafe {
            (entry.create)(
                device.instance().raw().handle(),
                device.physical(),
                device.raw().handle(),
                &raw mut context,
            )
        })
        .map_err(failed(Call::CreatingAContext))?;

        let raw = Self(context);

        if let Err(code) =
            intel::done(unsafe { (entry.logging)(raw.0, intel::TELLS_WARNINGS, Some(told)) })
        {
            tracing::warn!(code, "XeSS will not say what goes wrong");
        }

        Ok(raw)
    }

    fn destroy(self, entry: &Entry) {
        if let Err(code) = intel::done(unsafe { (entry.destroy)(self.0) }) {
            tracing::error!(code, "an upscaler would not be let go");
        }
    }

    fn presets(&self, entry: &Entry, shown: Size) -> Result<Presets> {
        let mut least = [shown; 7];

        for (quality, least) in Preset::BEST_FIRST.into_iter().zip(&mut least) {
            let asked = Across::from(shown);
            let (mut best, mut fewest, mut most) =
                (Across::default(), Across::default(), Across::default());

            intel::done(unsafe {
                (entry.optimal)(
                    self.0,
                    &raw const asked,
                    quality as i32,
                    &raw mut best,
                    &raw mut fewest,
                    &raw mut most,
                )
            })
            .map_err(failed(Call::AskingForSizes))?;

            *least = fewest.into();
        }

        Ok(Presets { shown, least })
    }
}

pub struct Context {
    raw: Raw,
    entry: Arc<Entry>,
}

unsafe impl Send for Context {}

impl Context {
    pub fn new(
        entry: &Arc<Entry>,
        device: &device::Shared,
        shown: Size,
        rendered: Size,
    ) -> Result<(Self, Presets, Preset)> {
        let raw = Raw::created(entry, device)?;

        let made = raw.presets(entry, shown).and_then(|presets| {
            let quality = presets
                .for_rendered(rendered)
                .ok_or(Error::UpscaledTooFar {
                    brand: BRAND,
                    rendered,
                    shown,
                })?;

            let initialised = Initialised::of(shown, quality as i32);

            intel::done(unsafe { (entry.init)(raw.0, &raw const initialised) })
                .map_err(failed(Call::Initialising))?;

            Ok((presets, quality))
        });

        match made {
            Ok((presets, quality)) => Ok((
                Self {
                    raw,
                    entry: Arc::clone(entry),
                },
                presets,
                quality,
            )),

            Err(wrong) => {
                raw.destroy(entry);

                Err(wrong)
            }
        }
    }

    pub fn destroy(self) {
        self.raw.destroy(&self.entry);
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
            light: Picture::of(
                light.image,
                light.view,
                vk::Format::R16G16B16A16_SFLOAT,
                rendered,
            ),
            motion: Picture::of(
                motion.image,
                motion.view,
                vk::Format::R16G16_SFLOAT,
                rendered,
            ),
            depth: Picture::of(depth.image, depth.view, vk::Format::R32_SFLOAT, rendered),
            output: Picture::of(
                output.image,
                output.view,
                vk::Format::R16G16B16A16_SFLOAT,
                shown,
            ),
            jitter: upscaled.jitter,
            starts_over: upscaled.starts_over,
            rendered,
        };

        let executed = Executed::of(&frame);

        intel::done(unsafe { (self.entry.execute)(self.raw.0, commands, &raw const executed) })
            .map_err(failed(Call::Upscaling))
    }
}

fn failed(call: Call) -> impl FnOnce(i32) -> Error {
    move |code| call.failed(BRAND)(i64::from(code))
}

const MOST_OF_A_MESSAGE: usize = 4096;

unsafe extern "win64" fn told(message: *const c_char, level: i32) {
    if message.is_null() {
        return;
    }

    let bytes: Vec<u8> = (0..MOST_OF_A_MESSAGE)
        .map(|at| unsafe { message.add(at).cast::<u8>().read() })
        .take_while(|byte| *byte != 0)
        .collect();
    let message = String::from_utf8_lossy(&bytes);

    if level >= intel::TELLS_ERRORS {
        tracing::error!(%message, "XeSS");
    } else {
        tracing::warn!(%message, "XeSS");
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::{Preset, Presets};

    const SHOWN: Size = Size {
        width: 2560,
        height: 1440,
    };

    fn presets() -> Presets {
        let sized = |width, height| Size { width, height };

        Presets {
            shown: SHOWN,
            least: [
                sized(2560, 1440),
                sized(1970, 1108),
                sized(1707, 960),
                sized(1506, 848),
                sized(1280, 720),
                sized(1114, 627),
                sized(854, 480),
            ],
        }
    }

    #[test]
    fn a_picture_traced_whole_is_antialiased_by_xess_at_its_own_size() {
        assert_eq!(
            presets().for_rendered(SHOWN),
            Some(Preset::NativeAntiAliasing)
        );
    }

    #[test]
    fn the_best_preset_that_still_takes_what_was_traced_is_chosen() {
        let half = Size {
            width: 1280,
            height: 720,
        };
        let a_little_less = Size {
            width: 2400,
            height: 1350,
        };
        let just_under_balanced = Size {
            width: 1279,
            height: 720,
        };

        assert_eq!(presets().for_rendered(half), Some(Preset::Balanced));
        assert_eq!(
            presets().for_rendered(a_little_less),
            Some(Preset::UltraQualityPlus)
        );
        assert_eq!(
            presets().for_rendered(just_under_balanced),
            Some(Preset::Performance)
        );
    }

    #[test]
    fn what_is_traced_too_small_or_larger_than_shown_has_no_preset() {
        let tiny = Size {
            width: 640,
            height: 360,
        };
        let larger = Size {
            width: 3840,
            height: 2160,
        };

        assert_eq!(presets().for_rendered(tiny), None);
        assert_eq!(presets().for_rendered(larger), None);
    }
}
