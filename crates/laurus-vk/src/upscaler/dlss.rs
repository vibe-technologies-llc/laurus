use std::{
    ffi::{CStr, c_char},
    fs,
    path::Path,
    sync::Arc,
};

use ash::{ext, khr, vk};
use laurus_pe::{Digest, Pin};
use laurus_platform::Size;
use parking_lot::Mutex;

use super::ngx::{
    self, Code, Core, Handle, Introduced, Mapped, Named, Owner, Parameters, Picture, Value,
};
use crate::{
    brand::Brand,
    device,
    error::{Call, Error, Result, Unfit},
    load::Commands,
    queue::Lane,
    require::EXTENSIONS,
    runs::{Mode, Model},
    upscaled::{Handed, Upscaled},
};

const VERSION: &str = "310.9.16";
pub const PINS: [Pin; 1] = [Pin {
    name: "libnvidia-ngx-dlss.so.310.9.16",
    digest: Digest::written("3054dd7aa2f0a25d94d9de7ab179842d0658b3354e62e3ea765bee6878085551"),
}];
const BRAND: Brand = Brand::Dlss;
const MOST_EXTENSIONS_ASKED: usize = 64;
const WHAT_THIS_PROCESS_MAPS: &str = "/proc/self/maps";
const SERVES_AS_WELL: (&CStr, &CStr) = (
    ext::buffer_device_address::NAME,
    khr::buffer_device_address::NAME,
);
const TRIED_AT: Size = Size {
    width: 1280,
    height: 720,
};

const LIGHT_IS_LINEAR: i32 = 1;
const MOTION_IS_AS_TRACED: i32 = 1 << 1;
const DEPTH_IS_REVERSED: i32 = 1 << 3;
const EXPOSES_BY_ITSELF: i32 = 1 << 6;
const FLAGS: i32 = LIGHT_IS_LINEAR | MOTION_IS_AS_TRACED | DEPTH_IS_REVERSED | EXPOSES_BY_ITSELF;

const fn quality_of(mode: Mode) -> i32 {
    match mode {
        Mode::Performance => 0,
        Mode::Balanced => 1,
        Mode::Quality => 2,
        Mode::UltraPerformance => 3,
        Mode::Dlaa => 5,
    }
}

const fn hint_of(mode: Mode) -> &'static CStr {
    match mode {
        Mode::Dlaa => c"DLSS.Hint.Render.Preset.DLAA",
        Mode::Quality => c"DLSS.Hint.Render.Preset.Quality",
        Mode::Balanced => c"DLSS.Hint.Render.Preset.Balanced",
        Mode::Performance => c"DLSS.Hint.Render.Preset.Performance",
        Mode::UltraPerformance => c"DLSS.Hint.Render.Preset.UltraPerformance",
    }
}

const fn number_of(model: Model) -> u32 {
    match model {
        Model::K => 11,
        Model::L => 12,
        Model::M => 13,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asked {
    pub shown: Size,
    pub rendered: Size,
    pub mode: Mode,
    pub model: Model,
}

fn told_to_be_made(asked: &Asked) -> [Named; 11] {
    let Asked {
        shown,
        rendered,
        mode,
        model,
    } = *asked;

    [
        (c"CreationNodeMask", Value::Count(1)),
        (c"VisibilityNodeMask", Value::Count(1)),
        (c"Width", Value::Count(rendered.width)),
        (c"Height", Value::Count(rendered.height)),
        (c"OutWidth", Value::Count(shown.width)),
        (c"OutHeight", Value::Count(shown.height)),
        (c"PerfQualityValue", Value::Whole(quality_of(mode))),
        (c"DLSS.Feature.Create.Flags", Value::Whole(FLAGS)),
        (c"DLSS.Enable.Output.Subrects", Value::Whole(0)),
        (hint_of(mode), Value::Count(number_of(model))),
        (c"FreeMemOnReleaseFeature", Value::Whole(1)),
    ]
}

struct Pictures {
    light: Picture,
    depth: Picture,
    motion: Picture,
    output: Picture,
}

impl Pictures {
    fn of(handed: &Handed) -> Self {
        let Handed {
            light,
            depth,
            motion,
            output,
            rendered,
            shown,
        } = *handed;

        const HALVES: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

        Self {
            light: Picture::of(light.image, light.view, HALVES, rendered),
            depth: Picture::of(depth.image, depth.view, vk::Format::R32_SFLOAT, rendered),
            motion: Picture::of(
                motion.image,
                motion.view,
                vk::Format::R16G16_SFLOAT,
                rendered,
            ),
            output: Picture::of(output.image, output.view, HALVES, shown).written(),
        }
    }
}

fn told_of_a_frame(pictures: &Pictures, rendered: Size, upscaled: &Upscaled) -> [Named; 32] {
    let picture = |picture: &Picture| Value::Picture(&raw const *picture);
    let nothing = Value::Picture(std::ptr::null());
    let [across, down] = upscaled.jitter;
    let milliseconds = upscaled.since_the_last.as_secs_f32() * 1000.0;

    [
        (c"Color", picture(&pictures.light)),
        (c"Depth", picture(&pictures.depth)),
        (c"MotionVectors", picture(&pictures.motion)),
        (c"Output", picture(&pictures.output)),
        (c"TransparencyMask", nothing),
        (c"ExposureTexture", nothing),
        (c"DLSS.Input.Bias.Current.Color.Mask", nothing),
        (c"Jitter.Offset.X", Value::Real(across)),
        (c"Jitter.Offset.Y", Value::Real(down)),
        (c"MV.Scale.X", Value::Real(1.0)),
        (c"MV.Scale.Y", Value::Real(1.0)),
        (c"Sharpness", Value::Real(0.0)),
        (c"Reset", Value::Whole(i32::from(upscaled.starts_over))),
        (c"FrameTimeDeltaInMsec", Value::Real(milliseconds)),
        (c"DLSS.Pre.Exposure", Value::Real(upscaled.exposed)),
        (c"DLSS.Exposure.Scale", Value::Real(1.0)),
        (
            c"DLSS.Render.Subrect.Dimensions.Width",
            Value::Count(rendered.width),
        ),
        (
            c"DLSS.Render.Subrect.Dimensions.Height",
            Value::Count(rendered.height),
        ),
        (c"DLSS.Input.Color.Subrect.Base.X", Value::Count(0)),
        (c"DLSS.Input.Color.Subrect.Base.Y", Value::Count(0)),
        (c"DLSS.Input.Depth.Subrect.Base.X", Value::Count(0)),
        (c"DLSS.Input.Depth.Subrect.Base.Y", Value::Count(0)),
        (c"DLSS.Input.MV.Subrect.Base.X", Value::Count(0)),
        (c"DLSS.Input.MV.Subrect.Base.Y", Value::Count(0)),
        (c"DLSS.Input.Translucency.Subrect.Base.X", Value::Count(0)),
        (c"DLSS.Input.Translucency.Subrect.Base.Y", Value::Count(0)),
        (
            c"DLSS.Input.Bias.Current.Color.Subrect.Base.X",
            Value::Count(0),
        ),
        (
            c"DLSS.Input.Bias.Current.Color.Subrect.Base.Y",
            Value::Count(0),
        ),
        (c"DLSS.Output.Subrect.Base.X", Value::Count(0)),
        (c"DLSS.Output.Subrect.Base.Y", Value::Count(0)),
        (c"DLSS.Indicator.Invert.X.Axis", Value::Whole(0)),
        (c"DLSS.Indicator.Invert.Y.Axis", Value::Whole(0)),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sizes {
    best: Size,
    least: Size,
    most: Size,
}

impl Sizes {
    const fn take(&self, rendered: Size) -> bool {
        self.least.width <= rendered.width
            && self.least.height <= rendered.height
            && rendered.width <= self.most.width
            && rendered.height <= self.most.height
    }

    const fn strays(&self, rendered: Size) -> u64 {
        self.best.width.abs_diff(rendered.width) as u64
            + self.best.height.abs_diff(rendered.height) as u64
    }
}

fn mode_for(shown: Size, rendered: Size, modes: &[(Mode, Sizes)]) -> Option<Mode> {
    if rendered == shown {
        return Some(Mode::Dlaa);
    }

    if rendered.width > shown.width || rendered.height > shown.height {
        return None;
    }

    modes
        .iter()
        .filter(|(_, sizes)| sizes.take(rendered))
        .min_by_key(|(_, sizes)| sizes.strays(rendered))
        .map(|(mode, _)| *mode)
}

fn sizes_of(mode: Mode, shown: Size, parameters: &Parameters) -> Result<Option<Sizes>> {
    let tells = parameters
        .tells_the_sizes_of_a_mode()
        .ok_or(Error::UpscalerLacks {
            brand: BRAND,
            function: "DLSSOptimalSettingsCallback",
        })?;

    for named in [
        (c"Width", Value::Count(shown.width)),
        (c"Height", Value::Count(shown.height)),
        (c"PerfQualityValue", Value::Whole(quality_of(mode))),
        (c"RTXValue", Value::Whole(0)),
    ] {
        parameters.set(named);
    }

    ngx::done(unsafe { tells(parameters.raw()) }).map_err(failed(Call::AskingForSizes))?;

    let size = |across: &CStr, down: &CStr| {
        let width = parameters.count(across).filter(|width| *width > 0)?;
        let height = parameters.count(down).filter(|height| *height > 0)?;

        Some(Size { width, height })
    };
    let Some(best) = size(c"OutWidth", c"OutHeight") else {
        return Ok(None);
    };

    let least = size(
        c"DLSS.Get.Dynamic.Min.Render.Width",
        c"DLSS.Get.Dynamic.Min.Render.Height",
    );
    let most = size(
        c"DLSS.Get.Dynamic.Max.Render.Width",
        c"DLSS.Get.Dynamic.Max.Render.Height",
    );

    Ok(Some(Sizes {
        best,
        least: least.unwrap_or(best),
        most: most.unwrap_or(best),
    }))
}

static STARTED: Mutex<Vec<(vk::Device, u32)>> = Mutex::new(Vec::new());

fn alone<T>(calls: impl FnOnce() -> T) -> T {
    let _started = STARTED.lock();

    calls()
}

struct Started {
    core: &'static Core,
    device: vk::Device,
}

impl Started {
    fn on(core: &'static Core, owner: &Owner, introduced: &Introduced) -> Result<Self> {
        let mut started = STARTED.lock();

        match started
            .iter_mut()
            .find(|(device, _)| *device == owner.device)
        {
            Some((_, times)) => *times += 1,

            None => {
                core.init(owner, introduced)
                    .map_err(failed(Call::CreatingAContext))?;

                started.push((owner.device, 1));
            }
        }

        Ok(Self {
            core,
            device: owner.device,
        })
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        let mut started = STARTED.lock();

        let Some(at) = started
            .iter()
            .position(|(device, _)| *device == self.device)
        else {
            return;
        };

        started[at].1 -= 1;

        if started[at].1 > 0 {
            return;
        }

        started.swap_remove(at);

        if let Err(code) = self.core.shutdown(self.device) {
            tracing::warn!(code, "NVIDIA's NGX would not be let go");
        }
    }
}

pub struct Entry {
    started: Started,
    version: Option<&'static str>,
}

impl Entry {
    pub fn open(device: &Arc<device::Shared>, folder: &Path) -> Result<Self> {
        let [library] = PINS;
        let vouched_for =
            laurus_pe::vouched(&folder.join(library.name), &PINS).map_err(|source| {
                Error::UpscalerNotLoaded {
                    brand: BRAND,
                    source: Box::new(source),
                }
            })?;
        let folder = vouched_for.parent().unwrap_or(folder);
        let introduced = Introduced::looking_in(folder, told)?;

        Self::through(Core::of_the_driver()?, device, &introduced, &vouched_for)
    }

    pub(super) fn through(
        core: &'static Core,
        device: &Arc<device::Shared>,
        introduced: &Introduced,
        vouched_for: &Path,
    ) -> Result<Self> {
        let owner = owner_of(device);

        alone(|| grants_what_it_asks(core, &owner, introduced))?;

        let started = Started::on(core, &owner, introduced)?;

        alone(|| is_available(core))?;

        let tried = Feature::made(
            core,
            device,
            &Asked {
                shown: TRIED_AT,
                rendered: TRIED_AT,
                mode: Mode::Dlaa,
                model: Mode::Dlaa.model(),
            },
        )?;

        let version = version_mapped(vouched_for);

        tried.destroy(core);

        let version = version?;

        tracing::info!(
            version = version.unwrap_or("not told"),
            "opened NVIDIA's DLSS upscaler"
        );

        Ok(Self { started, version })
    }

    pub const fn version(&self) -> Option<&'static str> {
        self.version
    }

    fn mode_for(&self, shown: Size, rendered: Size) -> Result<Mode> {
        let mut modes = Vec::new();

        if rendered != shown {
            alone(|| {
                let capabilities = self
                    .started
                    .core
                    .capabilities()
                    .map_err(failed(Call::AskingForSizes))?;

                for mode in Mode::BEST_FIRST {
                    if mode != Mode::Dlaa
                        && let Some(sizes) = sizes_of(mode, shown, &capabilities)?
                    {
                        modes.push((mode, sizes));
                    }
                }

                Ok(())
            })?;
        }

        mode_for(shown, rendered, &modes).ok_or(Error::UpscaledTooFar {
            brand: BRAND,
            rendered,
            shown,
        })
    }
}

fn owner_of(device: &device::Shared) -> Owner {
    let instance = device.instance();

    Owner {
        instance: instance.raw().handle(),
        physical: device.physical(),
        device: device.raw().handle(),
        instance_functions: instance.loader().static_fn().get_instance_proc_addr,
        device_functions: instance.raw().fp_v1_0().get_device_proc_addr,
    }
}

fn grants_what_it_asks(core: &Core, owner: &Owner, introduced: &Introduced) -> Result<()> {
    let lacks = core
        .lacks(owner, introduced)
        .map_err(failed(Call::AskingWhatItNeeds))?;

    if let Some(unfit) = Unfit::told_by(lacks) {
        return Err(Error::NotFitForDlss { unfit });
    }

    let asked = core
        .extensions(owner, introduced, MOST_EXTENSIONS_ASKED)
        .map_err(failed(Call::AskingWhatItNeeds))?;

    asked
        .iter()
        .filter_map(|asked| asked.extension_name_as_c_str().ok())
        .find(|name| !is_granted(name))
        .map_or(Ok(()), |name| {
            Err(Error::UpscalerWantsAnExtension {
                brand: BRAND,
                name: name.to_owned(),
            })
        })
}

fn is_granted(name: &CStr) -> bool {
    let (asked, serves) = SERVES_AS_WELL;

    let name = if name == asked { serves } else { name };

    EXTENSIONS.contains(&name) || BRAND.extensions().contains(&name)
}

fn is_available(core: &Core) -> Result<()> {
    let capabilities = core
        .capabilities()
        .map_err(failed(Call::AskingWhatItNeeds))?;
    let is = |name| capabilities.whole(name).is_some_and(|said| said != 0);

    if is(c"SuperSampling.Available") {
        return Ok(());
    }

    if is(c"SuperSampling.NeedsUpdatedDriver") {
        let least = |name| capabilities.count(name).unwrap_or_default();

        return Err(Error::DriverTooOldForDlss {
            major: least(c"SuperSampling.MinDriverVersionMajor"),
            minor: least(c"SuperSampling.MinDriverVersionMinor"),
        });
    }

    let code = capabilities
        .whole(c"SuperSampling.FeatureInitResult")
        .map_or(ngx::FAILED, i32::cast_unsigned);

    Err(failed(Call::CreatingAContext)(code))
}

fn version_mapped(vouched_for: &Path) -> Result<Option<&'static str>> {
    let maps = fs::read(WHAT_THIS_PROCESS_MAPS).unwrap_or_default();

    match ngx::mapped_among(&String::from_utf8_lossy(&maps), vouched_for) {
        Mapped::TheOneVouchedFor => Ok(Some(VERSION)),
        Mapped::Another(path) => Err(Error::AnotherLibraryInItsPlace { brand: BRAND, path }),
        Mapped::NoneSeen => Ok(None),
    }
}

struct Feature {
    handle: Handle,
    parameters: Parameters,
}

impl Feature {
    fn made(core: &Core, device: &Arc<device::Shared>, asked: &Asked) -> Result<Self> {
        let commands = Commands::begun_on(device, Lane::Frames)?;

        let feature = alone(|| {
            let parameters = core.parameters()?;

            for named in told_to_be_made(asked) {
                parameters.set(named);
            }

            let handle = core.create(device.raw().handle(), commands.buffer, &parameters)?;

            Ok(Self { handle, parameters })
        })
        .map_err(failed(Call::Initialising))?;

        let landed = commands
            .submitted()
            .and_then(|submission| device.wait_for(submission));

        match landed {
            Ok(()) => Ok(feature),

            Err(wrong) => {
                feature.destroy(core);

                Err(wrong)
            }
        }
    }

    fn destroy(self, core: &Core) {
        alone(|| {
            if let Err(code) = core.release(self.handle) {
                tracing::error!(code, "an upscaler would not be let go");
            }

            drop(self.parameters);
        });
    }
}

pub struct Context {
    feature: Feature,
    entry: Arc<Entry>,
}

unsafe impl Send for Context {}

impl Context {
    pub fn new(
        entry: &Arc<Entry>,
        device: &Arc<device::Shared>,
        (shown, rendered): (Size, Size),
        model: Option<Model>,
    ) -> Result<(Self, Asked)> {
        let mode = entry.mode_for(shown, rendered)?;
        let asked = Asked {
            shown,
            rendered,
            mode,
            model: model.unwrap_or(mode.model()),
        };

        Ok((
            Self {
                feature: Feature::made(entry.started.core, device, &asked)?,
                entry: Arc::clone(entry),
            },
            asked,
        ))
    }

    pub fn destroy(self) {
        self.feature.destroy(self.entry.started.core);
    }

    pub fn record(
        &mut self,
        commands: vk::CommandBuffer,
        handed: &Handed,
        upscaled: &Upscaled,
    ) -> Result<()> {
        let pictures = Pictures::of(handed);
        let Feature { handle, parameters } = &self.feature;

        alone(|| {
            for named in told_of_a_frame(&pictures, handed.rendered, upscaled) {
                parameters.set(named);
            }

            self.entry
                .started
                .core
                .evaluate(commands, *handle, parameters)
        })
        .map_err(failed(Call::Upscaling))
    }
}

fn failed(call: Call) -> impl FnOnce(Code) -> Error {
    move |code| call.failed(BRAND)(i64::from(code))
}

unsafe extern "C" fn told(message: *const c_char, _: i32, source: i32) {
    if message.is_null() {
        return;
    }

    let message = unsafe { CStr::from_ptr(message) }.to_string_lossy();

    tracing::debug!(message = message.trim_end(), source, "NGX");
}

#[cfg(test)]
mod tests;
