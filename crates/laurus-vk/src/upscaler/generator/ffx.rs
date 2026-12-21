use std::{ffi::c_void, ptr};

use ash::vk::{self, Handle};
use laurus_platform::Size;

use super::super::ffx::{
    Across, ApiVersion, Backend, Code, Coded, Configure, Context, CreateContext, DeviceContext,
    Dispatch, Header, Resource, TAKE_A_VERSION, THROUGH_VULKAN, TakenVersion, done,
};

pub const GENERATE: u64 = 0x0002_0001;
const CONFIGURE_GENERATION: u64 = 0x0002_0002;
const DISPATCH_A_GENERATION: u64 = 0x0002_0003;
const PREPARE_A_GENERATION: u64 = 0x0002_000c;
const GENERATION_WRITTEN_AGAINST: u64 = 0x0002_000e;

const API_WRITTEN_AGAINST: u32 = 4 << 22 | 2;

const DEPTH_IS_REVERSED: u32 = 1 << 3;
const DEPTH_HAS_NO_END: u32 = 1 << 4;
const LIGHT_HAS_NO_CEILING: u32 = 1 << 5;
const LEAVES_THE_SWAPCHAIN_ALONE: u32 = 1 << 3;

const ONE_GENERATED: u32 = 1;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
}

impl From<Size> for Rect {
    fn from(size: Size) -> Self {
        Self {
            left: 0,
            top: 0,
            width: size.width,
            height: size.height,
        }
    }
}

#[repr(C)]
struct Created {
    header: Header,
    flags: u32,
    shown: Across,
    most_rendered: Across,
    format: u32,
}

#[repr(C)]
struct Configured {
    header: Header,
    swapchain: *mut c_void,
    present: *mut c_void,
    present_context: *mut c_void,
    generate: *mut c_void,
    generate_context: *mut c_void,
    enabled: bool,
    asynchronous: bool,
    without_the_interface: Resource,
    flags: u32,
    only_generated: bool,
    rect: Rect,
    frame: u64,
}

#[repr(C)]
struct Prepared {
    header: Header,
    frame: u64,
    flags: u32,
    commands: *mut c_void,
    rendered: Across,
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    milliseconds_since_the_last: f32,
    starts_over: bool,
    near: f32,
    far: f32,
    field_of_view_down: f32,
    metres_a_unit: f32,
    depth: Resource,
    motion: Resource,
    position: [f32; 3],
    up: [f32; 3],
    right: [f32; 3],
    forward: [f32; 3],
}

#[repr(C)]
struct Generated {
    header: Header,
    commands: *mut c_void,
    shown: Resource,
    outputs: [Resource; 4],
    count: u32,
    starts_over: bool,
    transfer: u32,
    luminance: [f32; 2],
    rect: Rect,
    frame: u64,
}

const _: () = {
    assert!(size_of::<Created>() == 40);
    assert!(size_of::<Configured>() == 144);
    assert!(size_of::<Prepared>() == 232);
    assert!(size_of::<Generated>() == 312);
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transfer {
    LinearFromEighty = 2,
}

pub fn created(
    create: CreateContext,
    device: DeviceContext,
    version: u64,
    shown: Size,
    most_rendered: Size,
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
        header: Header::before(GENERATION_WRITTEN_AGAINST, &raw mut taken.header),
        version: API_WRITTEN_AGAINST,
    };

    let mut asked = Created {
        header: Header::before(GENERATE, &raw mut written_against.header),
        flags: DEPTH_IS_REVERSED | DEPTH_HAS_NO_END | LIGHT_HAS_NO_CEILING,
        shown: shown.into(),
        most_rendered: most_rendered.into(),
        format: Coded::FourHalves as u32,
    };

    let mut context = ptr::null_mut();

    done(unsafe { create(&raw mut context, &raw mut asked.header, ptr::null()) })?;

    Ok(context)
}

pub fn configured(
    configure: Configure,
    context: &mut Context,
    frame: u64,
    shown: Size,
) -> Result<(), Code> {
    let asked = Configured {
        header: Header::of(CONFIGURE_GENERATION),
        swapchain: ptr::null_mut(),
        present: ptr::null_mut(),
        present_context: ptr::null_mut(),
        generate: ptr::null_mut(),
        generate_context: ptr::null_mut(),
        enabled: true,
        asynchronous: false,
        without_the_interface: Resource::NONE,
        flags: LEAVES_THE_SWAPCHAIN_ALONE,
        only_generated: false,
        rect: shown.into(),
        frame,
    };

    done(unsafe { configure(context, &raw const asked.header) })
}

pub struct Preparing {
    pub commands: vk::CommandBuffer,
    pub frame: u64,
    pub rendered: Size,
    pub jitter: [f32; 2],
    pub milliseconds_since_the_last: f32,
    pub starts_over: bool,
    pub near: f32,
    pub field_of_view_down: f32,
    pub depth: Resource,
    pub motion: Resource,
    pub up: [f32; 3],
    pub right: [f32; 3],
    pub forward: [f32; 3],
}

pub fn prepared(dispatch: Dispatch, context: &mut Context, asked: &Preparing) -> Result<(), Code> {
    let asked = Prepared {
        header: Header::of(PREPARE_A_GENERATION),
        frame: asked.frame,
        flags: 0,
        commands: ptr::with_exposed_provenance_mut(asked.commands.as_raw() as usize),
        rendered: asked.rendered.into(),
        jitter: asked.jitter,
        motion_scale: [1.0; 2],
        milliseconds_since_the_last: asked.milliseconds_since_the_last,
        starts_over: asked.starts_over,
        near: asked.near,
        far: f32::MAX,
        field_of_view_down: asked.field_of_view_down,
        metres_a_unit: 1.0,
        depth: asked.depth,
        motion: asked.motion,
        position: [0.0; 3],
        up: asked.up,
        right: asked.right,
        forward: asked.forward,
    };

    done(unsafe { dispatch(context, &raw const asked.header) })
}

pub struct Generating {
    pub commands: vk::CommandBuffer,
    pub frame: u64,
    pub shown: Resource,
    pub output: Resource,
    pub size: Size,
    pub starts_over: bool,
    pub transfer: Transfer,
    pub luminance: [f32; 2],
}

pub fn generated(
    dispatch: Dispatch,
    context: &mut Context,
    asked: &Generating,
) -> Result<(), Code> {
    let asked = Generated {
        header: Header::of(DISPATCH_A_GENERATION),
        commands: ptr::with_exposed_provenance_mut(asked.commands.as_raw() as usize),
        shown: asked.shown,
        outputs: [asked.output, Resource::NONE, Resource::NONE, Resource::NONE],
        count: ONE_GENERATED,
        starts_over: asked.starts_over,
        transfer: asked.transfer as u32,
        luminance: asked.luminance,
        rect: asked.size.into(),
        frame: asked.frame,
    };

    done(unsafe { dispatch(context, &raw const asked.header) })
}
