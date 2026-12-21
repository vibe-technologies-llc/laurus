use std::{
    ffi::{CStr, c_char, c_void},
    path::{Path, PathBuf},
    ptr,
    sync::OnceLock,
};

use ash::vk;
use laurus_platform::Size;

use crate::{
    brand::Brand,
    error::{Error, Result},
};

const BRAND: Brand = Brand::Dlss;
const CORE: &CStr = c"libnvidia-ngx.so.1";

pub type Code = u32;
pub type Handle = *mut c_void;
pub type Told = unsafe extern "C" fn(message: *const c_char, level: i32, source: i32);
pub type SizesOfAMode = unsafe extern "C" fn(*mut Map) -> Code;

type Init = unsafe extern "C" fn(
    project: *const c_char,
    engine: i32,
    engine_version: *const c_char,
    data: *const Wide,
    vk::Instance,
    vk::PhysicalDevice,
    vk::Device,
    vk::PFN_vkGetInstanceProcAddr,
    vk::PFN_vkGetDeviceProcAddr,
    sdk: i32,
    *const Common,
) -> Code;
type Shutdown = unsafe extern "C" fn(vk::Device, remaining: *mut u32) -> Code;
type HandsOutAMap = unsafe extern "C" fn(*mut *mut Map) -> Code;
type DestroysAMap = unsafe extern "C" fn(*mut Map) -> Code;
type Create = unsafe extern "C" fn(
    vk::Device,
    vk::CommandBuffer,
    feature: i32,
    *mut Map,
    *mut Handle,
) -> Code;
type Release = unsafe extern "C" fn(Handle) -> Code;
type Evaluate = unsafe extern "C" fn(
    vk::CommandBuffer,
    Handle,
    *const Map,
    progress: Option<unsafe extern "C" fn(f32, *mut bool)>,
) -> Code;
type Requirements = unsafe extern "C" fn(
    vk::Instance,
    vk::PhysicalDevice,
    *const Discovery,
    *mut Requirement,
) -> Code;
type Extensions = unsafe extern "C" fn(
    vk::Instance,
    vk::PhysicalDevice,
    *const Discovery,
    count: *mut u32,
    *mut *mut vk::ExtensionProperties,
) -> Code;

pub const FAILED: Code = 0xBAD0_0000;
pub const SUPER_SAMPLING: i32 = 1;
pub const TELLS_WHAT_IT_DOES: i32 = 1;

const FAMILY_OF_A_CODE: Code = 0xFFF0_0000;
const SDK: i32 = 0x15;
const AN_ENGINE_OF_ITS_OWN: i32 = 0;
const BY_ITS_PROJECT: i32 = 1;
const PROJECT_OF_THE_ENGINE: &CStr = c"6f1c2a58-93d4-4b7e-8a05-d27be94c163f";
const VERSION_OF_THE_ENGINE: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
const AN_IMAGE: i32 = 0;

#[cfg(target_os = "linux")]
type Wide = u32;

pub fn done(code: Code) -> std::result::Result<(), Code> {
    match code & FAMILY_OF_A_CODE == FAILED {
        true => Err(code),
        false => Ok(()),
    }
}

#[repr(C)]
pub struct Table {
    set_u64: unsafe extern "C" fn(*mut Map, *const c_char, u64),
    set_f32: unsafe extern "C" fn(*mut Map, *const c_char, f32),
    set_f64: unsafe extern "C" fn(*mut Map, *const c_char, f64),
    set_u32: unsafe extern "C" fn(*mut Map, *const c_char, u32),
    set_i32: unsafe extern "C" fn(*mut Map, *const c_char, i32),
    set_of_direct3d_11: unsafe extern "C" fn(*mut Map, *const c_char, *const c_void),
    set_of_direct3d_12: unsafe extern "C" fn(*mut Map, *const c_char, *const c_void),
    set_pointer: unsafe extern "C" fn(*mut Map, *const c_char, *const c_void),
    get_u64: unsafe extern "C" fn(*const Map, *const c_char, *mut u64) -> Code,
    get_f32: unsafe extern "C" fn(*const Map, *const c_char, *mut f32) -> Code,
    get_f64: unsafe extern "C" fn(*const Map, *const c_char, *mut f64) -> Code,
    get_u32: unsafe extern "C" fn(*const Map, *const c_char, *mut u32) -> Code,
    get_i32: unsafe extern "C" fn(*const Map, *const c_char, *mut i32) -> Code,
    get_of_direct3d_11: unsafe extern "C" fn(*const Map, *const c_char, *mut *mut c_void) -> Code,
    get_of_direct3d_12: unsafe extern "C" fn(*const Map, *const c_char, *mut *mut c_void) -> Code,
    get_pointer: unsafe extern "C" fn(*const Map, *const c_char, *mut *mut c_void) -> Code,
    reset: unsafe extern "C" fn(*mut Map),
}

#[repr(C)]
pub struct Map {
    table: *const Table,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Real(f32),
    Count(u32),
    Whole(i32),
    Picture(*const Picture),
}

pub type Named = (&'static CStr, Value);

pub struct Parameters {
    map: *mut Map,
    destroy: DestroysAMap,
}

impl Parameters {
    pub fn set(&self, (name, value): Named) {
        let (map, name) = (self.map, name.as_ptr());

        unsafe {
            let table = &*(*map).table;

            match value {
                Value::Real(value) => (table.set_f32)(map, name, value),
                Value::Count(value) => (table.set_u32)(map, name, value),
                Value::Whole(value) => (table.set_i32)(map, name, value),
                Value::Picture(value) => (table.set_pointer)(map, name, value.cast()),
            }
        }
    }

    pub fn count(&self, name: &CStr) -> Option<u32> {
        let mut found = 0;

        let asked =
            unsafe { ((*(*self.map).table).get_u32)(self.map, name.as_ptr(), &raw mut found) };

        done(asked).ok().map(|()| found)
    }

    pub fn whole(&self, name: &CStr) -> Option<i32> {
        let mut found = 0;

        let asked =
            unsafe { ((*(*self.map).table).get_i32)(self.map, name.as_ptr(), &raw mut found) };

        done(asked).ok().map(|()| found)
    }

    pub fn tells_the_sizes_of_a_mode(&self) -> Option<SizesOfAMode> {
        const NAME: &CStr = c"DLSSOptimalSettingsCallback";

        let mut found = ptr::null_mut();

        let asked =
            unsafe { ((*(*self.map).table).get_pointer)(self.map, NAME.as_ptr(), &raw mut found) };

        done(asked)
            .ok()
            .filter(|()| !found.is_null())
            .map(|()| unsafe { std::mem::transmute::<*mut c_void, SizesOfAMode>(found) })
    }

    pub const fn raw(&self) -> *mut Map {
        self.map
    }
}

impl Drop for Parameters {
    fn drop(&mut self) {
        if let Err(code) = done(unsafe { (self.destroy)(self.map) }) {
            tracing::warn!(code, "what NVIDIA's DLSS was told would not be let go");
        }
    }
}

#[repr(C)]
struct Paths {
    each: *const *const Wide,
    count: u32,
}

#[repr(C)]
struct Logging {
    told: Option<Told>,
    level: i32,
    nowhere_else: bool,
}

#[repr(C)]
pub struct Common {
    paths: Paths,
    of_its_own: *mut c_void,
    logging: Logging,
}

#[repr(C)]
struct Project {
    id: *const c_char,
    engine: i32,
    engine_version: *const c_char,
}

#[repr(C)]
struct Identifier {
    by: i32,
    project: Project,
}

#[repr(C)]
pub struct Discovery {
    sdk: i32,
    feature: i32,
    identifier: Identifier,
    data: *const Wide,
    common: *const Common,
}

#[repr(C)]
pub struct Requirement {
    pub lacks: u32,
    least_architecture: u32,
    least_system: [c_char; 255],
}

impl Requirement {
    const UNTOLD: Self = Self {
        lacks: 0,
        least_architecture: 0,
        least_system: [0; 255],
    };
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ImageInfo {
    view: vk::ImageView,
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    format: vk::Format,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Picture {
    info: ImageInfo,
    kind: i32,
    is_written: bool,
}

impl Picture {
    pub const fn of(image: vk::Image, view: vk::ImageView, format: vk::Format, size: Size) -> Self {
        Self {
            info: ImageInfo {
                view,
                image,
                range: vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                },
                format,
                width: size.width,
                height: size.height,
            },
            kind: AN_IMAGE,
            is_written: false,
        }
    }

    #[must_use]
    pub const fn written(self) -> Self {
        Self {
            is_written: true,
            ..self
        }
    }
}

pub struct Introduced {
    folder: Vec<Wide>,
    told: Told,
}

impl Introduced {
    pub fn looking_in(folder: &Path, told: Told) -> Result<Self> {
        let written = folder
            .to_str()
            .ok_or_else(|| Error::FolderNotWrittenInUnicode {
                brand: BRAND,
                folder: folder.to_owned(),
            })?;

        Ok(Self {
            folder: written.chars().map(Wide::from).chain([0]).collect(),
            told,
        })
    }

    fn with<T>(&self, asks: impl FnOnce(&Common, &Discovery) -> T) -> T {
        let paths = [self.folder.as_ptr()];
        let common = Common {
            paths: Paths {
                each: paths.as_ptr(),
                count: paths.len() as u32,
            },
            of_its_own: ptr::null_mut(),
            logging: Logging {
                told: Some(self.told),
                level: TELLS_WHAT_IT_DOES,
                nowhere_else: true,
            },
        };
        let discovery = Discovery {
            sdk: SDK,
            feature: SUPER_SAMPLING,
            identifier: Identifier {
                by: BY_ITS_PROJECT,
                project: Project {
                    id: PROJECT_OF_THE_ENGINE.as_ptr(),
                    engine: AN_ENGINE_OF_ITS_OWN,
                    engine_version: VERSION_OF_THE_ENGINE.as_ptr().cast(),
                },
            },
            data: self.folder.as_ptr(),
            common: &raw const common,
        };

        asks(&common, &discovery)
    }
}

#[derive(Clone, Copy)]
pub struct Owner {
    pub instance: vk::Instance,
    pub physical: vk::PhysicalDevice,
    pub device: vk::Device,
    pub instance_functions: vk::PFN_vkGetInstanceProcAddr,
    pub device_functions: vk::PFN_vkGetDeviceProcAddr,
}

pub struct Core {
    init: Init,
    shutdown: Shutdown,
    allocate: HandsOutAMap,
    capabilities: HandsOutAMap,
    destroy: DestroysAMap,
    create: Create,
    release: Release,
    evaluate: Evaluate,
    requirements: Requirements,
    extensions: Extensions,
}

static OF_THE_DRIVER: OnceLock<Core> = OnceLock::new();

impl Core {
    pub fn of_the_driver() -> Result<&'static Self> {
        if let Some(core) = OF_THE_DRIVER.get() {
            return Ok(core);
        }

        let library = unsafe { libc::dlopen(CORE.as_ptr(), libc::RTLD_NOW) };

        if library.is_null() {
            tracing::warn!(said = said_of_loading(), "NVIDIA's NGX could not be loaded");

            return Err(Error::DriverWithoutNgx);
        }

        let core = Self::of(|name| {
            ptr::NonNull::new(unsafe { libc::dlsym(library, name.as_ptr()) })
                .map(ptr::NonNull::as_ptr)
        })?;

        Ok(OF_THE_DRIVER.get_or_init(|| core))
    }

    fn of(find: impl Fn(&'static CStr) -> Option<*mut c_void>) -> Result<Self> {
        let found = |name: &'static CStr| {
            find(name).ok_or(Error::UpscalerLacks {
                brand: BRAND,
                function: name.to_str().unwrap_or_default(),
            })
        };

        unsafe {
            Ok(Self {
                init: std::mem::transmute::<*mut c_void, Init>(found(
                    c"NVSDK_NGX_VULKAN_Init_ProjectID_Ext",
                )?),
                shutdown: std::mem::transmute::<*mut c_void, Shutdown>(found(
                    c"NVSDK_NGX_VULKAN_Shutdown1",
                )?),
                allocate: std::mem::transmute::<*mut c_void, HandsOutAMap>(found(
                    c"NVSDK_NGX_VULKAN_AllocateParameters",
                )?),
                capabilities: std::mem::transmute::<*mut c_void, HandsOutAMap>(found(
                    c"NVSDK_NGX_VULKAN_GetCapabilityParameters",
                )?),
                destroy: std::mem::transmute::<*mut c_void, DestroysAMap>(found(
                    c"NVSDK_NGX_VULKAN_DestroyParameters",
                )?),
                create: std::mem::transmute::<*mut c_void, Create>(found(
                    c"NVSDK_NGX_VULKAN_CreateFeature1",
                )?),
                release: std::mem::transmute::<*mut c_void, Release>(found(
                    c"NVSDK_NGX_VULKAN_ReleaseFeature",
                )?),
                evaluate: std::mem::transmute::<*mut c_void, Evaluate>(found(
                    c"NVSDK_NGX_VULKAN_EvaluateFeature",
                )?),
                requirements: std::mem::transmute::<*mut c_void, Requirements>(found(
                    c"NVSDK_NGX_VULKAN_GetFeatureRequirements",
                )?),
                extensions: std::mem::transmute::<*mut c_void, Extensions>(found(
                    c"NVSDK_NGX_VULKAN_GetFeatureDeviceExtensionRequirements",
                )?),
            })
        }
    }

    pub fn init(&self, owner: &Owner, introduced: &Introduced) -> std::result::Result<(), Code> {
        introduced.with(|common, discovery| {
            done(unsafe {
                (self.init)(
                    PROJECT_OF_THE_ENGINE.as_ptr(),
                    AN_ENGINE_OF_ITS_OWN,
                    VERSION_OF_THE_ENGINE.as_ptr().cast(),
                    discovery.data,
                    owner.instance,
                    owner.physical,
                    owner.device,
                    owner.instance_functions,
                    owner.device_functions,
                    SDK,
                    common,
                )
            })
        })
    }

    pub fn shutdown(&self, device: vk::Device) -> std::result::Result<(), Code> {
        let mut remaining = 0;

        done(unsafe { (self.shutdown)(device, &raw mut remaining) })
    }

    pub fn lacks(&self, owner: &Owner, introduced: &Introduced) -> std::result::Result<u32, Code> {
        let mut requirement = Requirement::UNTOLD;

        introduced.with(|_, discovery| {
            done(unsafe {
                (self.requirements)(
                    owner.instance,
                    owner.physical,
                    discovery,
                    &raw mut requirement,
                )
            })
        })?;

        Ok(requirement.lacks)
    }

    pub fn extensions<'a>(
        &self,
        owner: &Owner,
        introduced: &Introduced,
        most: usize,
    ) -> std::result::Result<&'a [vk::ExtensionProperties], Code> {
        let mut count = 0;
        let mut each = ptr::null_mut();

        introduced.with(|_, discovery| {
            done(unsafe {
                (self.extensions)(
                    owner.instance,
                    owner.physical,
                    discovery,
                    &raw mut count,
                    &raw mut each,
                )
            })
        })?;

        Ok(match each.is_null() {
            true => &[],
            false => unsafe { std::slice::from_raw_parts(each, (count as usize).min(most)) },
        })
    }

    pub fn parameters(&self) -> std::result::Result<Parameters, Code> {
        self.handed_out(self.allocate)
    }

    pub fn capabilities(&self) -> std::result::Result<Parameters, Code> {
        self.handed_out(self.capabilities)
    }

    fn handed_out(&self, by: HandsOutAMap) -> std::result::Result<Parameters, Code> {
        let mut map = ptr::null_mut();

        done(unsafe { by(&raw mut map) })?;

        match map.is_null() {
            true => Err(FAILED),
            false => Ok(Parameters {
                map,
                destroy: self.destroy,
            }),
        }
    }

    pub fn create(
        &self,
        device: vk::Device,
        commands: vk::CommandBuffer,
        parameters: &Parameters,
    ) -> std::result::Result<Handle, Code> {
        let mut handle = ptr::null_mut();

        done(unsafe {
            (self.create)(
                device,
                commands,
                SUPER_SAMPLING,
                parameters.map,
                &raw mut handle,
            )
        })?;

        match handle.is_null() {
            true => Err(FAILED),
            false => Ok(handle),
        }
    }

    pub fn release(&self, handle: Handle) -> std::result::Result<(), Code> {
        done(unsafe { (self.release)(handle) })
    }

    pub fn evaluate(
        &self,
        commands: vk::CommandBuffer,
        handle: Handle,
        parameters: &Parameters,
    ) -> std::result::Result<(), Code> {
        done(unsafe { (self.evaluate)(commands, handle, parameters.map, None) })
    }
}

fn said_of_loading() -> String {
    let said = unsafe { libc::dlerror() };

    match said.is_null() {
        true => String::new(),
        false => unsafe { CStr::from_ptr(said) }
            .to_string_lossy()
            .into_owned(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mapped {
    TheOneVouchedFor,
    Another(PathBuf),
    NoneSeen,
}

const EVERY_VERSION_OF_IT: &str = "libnvidia-ngx-dlss.so";
const GONE_FROM_THE_DISK: &str = " (deleted)";

pub fn mapped_among(maps: &str, vouched_for: &Path) -> Mapped {
    let mut is_mapped = false;

    for line in maps.lines() {
        let Some(at) = line.find('/') else {
            continue;
        };
        let path = &line[at..];
        let path = Path::new(path.strip_suffix(GONE_FROM_THE_DISK).unwrap_or(path));
        let is_a_version_of_it = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(EVERY_VERSION_OF_IT));

        if !is_a_version_of_it {
            continue;
        }

        if path != vouched_for {
            return Mapped::Another(path.to_owned());
        }

        is_mapped = true;
    }

    match is_mapped {
        true => Mapped::TheOneVouchedFor,
        false => Mapped::NoneSeen,
    }
}

#[cfg(test)]
pub mod faked;
#[cfg(test)]
mod tests;
