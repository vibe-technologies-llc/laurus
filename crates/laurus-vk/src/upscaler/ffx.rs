use std::{
    ffi::{c_char, c_void},
    ptr,
};

use ash::vk::{self, Handle};
use laurus_platform::Size;

pub type Code = u32;
pub type Context = *mut c_void;
pub type Told = unsafe extern "win64" fn(kind: u32, message: *const u16);
pub type CreateContext = unsafe extern "win64" fn(*mut Context, *mut Header, *const c_void) -> Code;
pub type DestroyContext = unsafe extern "win64" fn(*mut Context, *const c_void) -> Code;
pub type Configure = unsafe extern "win64" fn(*mut Context, *const Header) -> Code;
pub type Query = unsafe extern "win64" fn(*mut Context, *mut Header) -> Code;
pub type Dispatch = unsafe extern "win64" fn(*mut Context, *const Header) -> Code;

pub const DONE: Code = 0;

const ASK_FOR_VERSIONS: u64 = 4;
pub const TAKE_A_VERSION: u64 = 5;
const UPSCALE: u64 = 0x0001_0000;
const DISPATCH_AN_UPSCALE: u64 = 0x0001_0001;
const WRITTEN_AGAINST: u64 = 0x0001_000b;
pub const THROUGH_VULKAN: u64 = 0x0100_0003;

const API_WRITTEN_AGAINST: u32 = (4 << 22) | (1 << 12) | 2;

const LIGHT_HAS_NO_CEILING: u32 = 1;
const DEPTH_IS_REVERSED: u32 = 1 << 3;
const DEPTH_HAS_NO_END: u32 = 1 << 4;
const EXPOSES_BY_ITSELF: u32 = 1 << 5;
const RENDERED_SIZE_CHANGES: u32 = 1 << 6;

const A_PICTURE: u32 = 2;
const IN_GENERAL_LAYOUT: u32 = 1 << 1;
const USED_IN_A_STORAGE_IMAGE: u32 = 1 << 1;

const MOST_VERSIONS: usize = 8;

#[repr(C)]
pub struct Header {
    kind: u64,
    next: *mut Header,
}

impl Header {
    pub const fn of(kind: u64) -> Self {
        Self {
            kind,
            next: ptr::null_mut(),
        }
    }

    pub const fn before(kind: u64, next: *mut Self) -> Self {
        Self { kind, next }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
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

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DeviceContext {
    pub device: vk::Device,
    pub physical: vk::PhysicalDevice,
    pub functions: usize,
}

#[repr(C)]
pub struct Backend {
    pub header: Header,
    pub context: DeviceContext,
}

#[repr(C)]
pub struct ApiVersion {
    pub header: Header,
    pub version: u32,
}

#[repr(C)]
pub struct TakenVersion {
    pub header: Header,
    pub id: u64,
}

#[repr(C)]
struct Created {
    header: Header,
    flags: u32,
    most_rendered: Across,
    most_shown: Across,
    told: Option<Told>,
}

#[repr(C)]
struct Versions {
    header: Header,
    of: u64,
    device: *mut c_void,
    count: *mut u64,
    ids: *mut u64,
    names: *mut *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Described {
    kind: u32,
    format: u32,
    width: u32,
    height: u32,
    depth: u32,
    levels: u32,
    flags: u32,
    usage: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Resource {
    raw: *mut c_void,
    described: Described,
    state: u32,
}

impl Resource {
    pub const NONE: Self = Self {
        raw: ptr::null_mut(),
        described: Described {
            kind: 0,
            format: 0,
            width: 0,
            height: 0,
            depth: 0,
            levels: 0,
            flags: 0,
            usage: 0,
        },
        state: 0,
    };

    pub fn of(image: vk::Image, format: Coded, size: Size) -> Self {
        Self {
            raw: ptr::with_exposed_provenance_mut(image.as_raw() as usize),
            described: Described {
                kind: A_PICTURE,
                format: format as u32,
                width: size.width,
                height: size.height,
                depth: 1,
                levels: 1,
                flags: 0,
                usage: USED_IN_A_STORAGE_IMAGE,
            },
            state: IN_GENERAL_LAYOUT,
        }
    }

    pub fn light(image: vk::Image, size: Size) -> Self {
        Self::of(image, Coded::FourHalves, size)
    }

    pub fn depth(image: vk::Image, size: Size) -> Self {
        Self::of(image, Coded::OneFloat, size)
    }

    pub fn motion(image: vk::Image, size: Size) -> Self {
        Self::of(image, Coded::TwoHalves, size)
    }
}

#[derive(Clone, Copy)]
pub enum Coded {
    FourHalves = 4,
    TwoHalves = 18,
    OneFloat = 28,
}

#[repr(C)]
struct Dispatched {
    header: Header,
    commands: *mut c_void,
    light: Resource,
    depth: Resource,
    motion: Resource,
    exposure: Resource,
    reactive: Resource,
    transparency: Resource,
    output: Resource,
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    rendered: Across,
    shown: Across,
    is_sharpened: bool,
    sharpness: f32,
    milliseconds_since_the_last: f32,
    exposed: f32,
    starts_over: bool,
    near: f32,
    far: f32,
    field_of_view_down: f32,
    metres_a_unit: f32,
    flags: u32,
}

const _: () = {
    assert!(size_of::<Header>() == 16);
    assert!(size_of::<Backend>() == 40);
    assert!(size_of::<ApiVersion>() == 24);
    assert!(size_of::<TakenVersion>() == 24);
    assert!(size_of::<Created>() == 48);
    assert!(size_of::<Versions>() == 56);
    assert!(size_of::<Resource>() == 48);
    assert!(size_of::<Dispatched>() == 432);
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub id: u64,
    pub name: String,
}

pub fn versions_of_upscaling(query: Query, device: DeviceContext) -> Result<Vec<Version>, Code> {
    versions_of(query, UPSCALE, device)
}

pub fn versions_of(
    query: Query,
    effect: u64,
    mut device: DeviceContext,
) -> Result<Vec<Version>, Code> {
    let mut count = MOST_VERSIONS as u64;
    let mut ids = [0; MOST_VERSIONS];
    let mut names = [ptr::null::<c_char>(); MOST_VERSIONS];

    let mut asked = Versions {
        header: Header::of(ASK_FOR_VERSIONS),
        of: effect,
        device: ptr::from_mut(&mut device).cast(),
        count: &raw mut count,
        ids: ids.as_mut_ptr(),
        names: names.as_mut_ptr(),
    };

    done(unsafe { query(ptr::null_mut(), &raw mut asked.header) })?;

    Ok(ids
        .into_iter()
        .zip(names)
        .take(usize::try_from(count).unwrap_or(MOST_VERSIONS))
        .filter(|(_, name)| !name.is_null())
        .map(|(id, name)| Version {
            id,
            name: unsafe { std::ffi::CStr::from_ptr(name) }
                .to_string_lossy()
                .into_owned(),
        })
        .collect())
}

pub fn created(
    create: CreateContext,
    device: DeviceContext,
    version: u64,
    most: Size,
    told: Told,
) -> Result<Context, Code> {
    let mut backend = Backend {
        header: Header::of(THROUGH_VULKAN),
        context: device,
    };

    let mut taken = TakenVersion {
        header: Header::before(TAKE_A_VERSION, &raw mut backend.header),
        id: version,
    };

    let mut written_against = ApiVersion {
        header: Header::before(WRITTEN_AGAINST, &raw mut taken.header),
        version: API_WRITTEN_AGAINST,
    };

    let mut asked = Created {
        header: Header::before(UPSCALE, &raw mut written_against.header),
        flags: LIGHT_HAS_NO_CEILING
            | DEPTH_IS_REVERSED
            | DEPTH_HAS_NO_END
            | EXPOSES_BY_ITSELF
            | RENDERED_SIZE_CHANGES,
        most_rendered: most.into(),
        most_shown: most.into(),
        told: Some(told),
    };

    let mut context = ptr::null_mut();

    done(unsafe { create(&raw mut context, &raw mut asked.header, ptr::null()) })?;

    Ok(context)
}

pub struct Frame {
    pub commands: vk::CommandBuffer,
    pub light: Resource,
    pub depth: Resource,
    pub motion: Resource,
    pub output: Resource,
    pub rendered: Size,
    pub shown: Size,
    pub jitter: [f32; 2],
    pub milliseconds_since_the_last: f32,
    pub exposed: f32,
    pub starts_over: bool,
    pub near: f32,
    pub field_of_view_down: f32,
}

pub fn dispatched(dispatch: Dispatch, context: &mut Context, frame: &Frame) -> Result<(), Code> {
    let asked = Dispatched {
        header: Header::of(DISPATCH_AN_UPSCALE),
        commands: ptr::with_exposed_provenance_mut(frame.commands.as_raw() as usize),
        light: frame.light,
        depth: frame.depth,
        motion: frame.motion,
        exposure: Resource::NONE,
        reactive: Resource::NONE,
        transparency: Resource::NONE,
        output: frame.output,
        jitter: frame.jitter,
        motion_scale: [1.0; 2],
        rendered: frame.rendered.into(),
        shown: frame.shown.into(),
        is_sharpened: false,
        sharpness: 0.0,
        milliseconds_since_the_last: frame.milliseconds_since_the_last,
        exposed: frame.exposed,
        starts_over: frame.starts_over,
        near: frame.near,
        far: f32::MAX,
        field_of_view_down: frame.field_of_view_down,
        metres_a_unit: 1.0,
        flags: 0,
    };

    done(unsafe { dispatch(context, &raw const asked.header) })
}

pub const fn done(code: Code) -> Result<(), Code> {
    match code {
        DONE => Ok(()),
        failed => Err(failed),
    }
}
