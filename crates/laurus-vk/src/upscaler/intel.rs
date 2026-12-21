use std::{
    ffi::{c_char, c_void},
    ptr,
};

use ash::vk;
use laurus_platform::Size;

pub type Code = i32;
pub type Context = *mut c_void;
pub type Told = unsafe extern "win64" fn(message: *const c_char, level: i32);
pub type GetVersion = unsafe extern "win64" fn(*mut Version) -> Code;
pub type RequiredExtensions = unsafe extern "win64" fn(
    vk::Instance,
    vk::PhysicalDevice,
    *mut u32,
    *mut *const *const c_char,
) -> Code;
pub type RequiredFeatures =
    unsafe extern "win64" fn(vk::Instance, vk::PhysicalDevice, *mut *mut c_void) -> Code;
pub type CreateContext =
    unsafe extern "win64" fn(vk::Instance, vk::PhysicalDevice, vk::Device, *mut Context) -> Code;
pub type DestroyContext = unsafe extern "win64" fn(Context) -> Code;
pub type SetLoggingCallback = unsafe extern "win64" fn(Context, i32, Option<Told>) -> Code;
pub type OptimalInput = unsafe extern "win64" fn(
    Context,
    *const Across,
    i32,
    *mut Across,
    *mut Across,
    *mut Across,
) -> Code;
pub type Init = unsafe extern "win64" fn(Context, *const Initialised) -> Code;
pub type Execute = unsafe extern "win64" fn(Context, vk::CommandBuffer, *const Executed) -> Code;

pub const DONE: Code = 0;
pub const TELLS_WARNINGS: i32 = 2;
pub const TELLS_ERRORS: i32 = 3;

const DEPTH_IS_REVERSED: u32 = 1 << 1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
    reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Across {
    width: u32,
    height: u32,
}

impl From<Size> for Across {
    fn from(size: Size) -> Self {
        Self {
            width: size.width,
            height: size.height,
        }
    }
}

impl From<Across> for Size {
    fn from(across: Across) -> Self {
        Self {
            width: across.width,
            height: across.height,
        }
    }
}

#[repr(C, packed(8))]
pub struct Initialised {
    shown: Across,
    quality: i32,
    flags: u32,
    created_on: u32,
    seen_on: u32,
    buffers: vk::DeviceMemory,
    buffers_at: u64,
    textures: vk::DeviceMemory,
    textures_at: u64,
    pipelines: vk::PipelineCache,
}

impl Initialised {
    pub fn of(shown: Size, quality: i32) -> Self {
        Self {
            shown: shown.into(),
            quality,
            flags: DEPTH_IS_REVERSED,
            created_on: 1,
            seen_on: 1,
            buffers: vk::DeviceMemory::null(),
            buffers_at: 0,
            textures: vk::DeviceMemory::null(),
            textures_at: 0,
            pipelines: vk::PipelineCache::null(),
        }
    }
}

#[repr(C, packed(8))]
#[derive(Clone, Copy)]
pub struct Picture {
    view: vk::ImageView,
    image: vk::Image,
    range: vk::ImageSubresourceRange,
    format: vk::Format,
    width: u32,
    height: u32,
}

impl Picture {
    const NONE: Self = Self {
        view: vk::ImageView::null(),
        image: vk::Image::null(),
        range: vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::empty(),
            base_mip_level: 0,
            level_count: 0,
            base_array_layer: 0,
            layer_count: 0,
        },
        format: vk::Format::UNDEFINED,
        width: 0,
        height: 0,
    };

    pub const fn of(image: vk::Image, view: vk::ImageView, format: vk::Format, size: Size) -> Self {
        Self {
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
        }
    }
}

#[repr(C, packed(8))]
pub struct Executed {
    light: Picture,
    motion: Picture,
    depth: Picture,
    exposure: Picture,
    responsive: Picture,
    output: Picture,
    jitter: [f32; 2],
    exposure_scale: f32,
    starts_over: u32,
    rendered: Across,
    light_at: Across,
    motion_at: Across,
    depth_at: Across,
    responsive_at: Across,
    reserved: Across,
    output_at: Across,
}

pub struct Frame {
    pub light: Picture,
    pub motion: Picture,
    pub depth: Picture,
    pub output: Picture,
    pub jitter: [f32; 2],
    pub starts_over: bool,
    pub rendered: Size,
}

impl Executed {
    pub fn of(frame: &Frame) -> Self {
        Self {
            light: frame.light,
            motion: frame.motion,
            depth: frame.depth,
            exposure: Picture::NONE,
            responsive: Picture::NONE,
            output: frame.output,
            jitter: frame.jitter,
            exposure_scale: 1.0,
            starts_over: u32::from(frame.starts_over),
            rendered: frame.rendered.into(),
            light_at: Across::default(),
            motion_at: Across::default(),
            depth_at: Across::default(),
            responsive_at: Across::default(),
            reserved: Across::default(),
            output_at: Across::default(),
        }
    }
}

const _: () = {
    assert!(size_of::<Version>() == 8);
    assert!(size_of::<Across>() == 8);
    assert!(size_of::<Initialised>() == 64);
    assert!(size_of::<Picture>() == 48);
    assert!(size_of::<Executed>() == 360);
};

pub const fn done(code: Code) -> Result<(), Code> {
    if code >= DONE { Ok(()) } else { Err(code) }
}

pub const fn no_context() -> Context {
    ptr::null_mut()
}
