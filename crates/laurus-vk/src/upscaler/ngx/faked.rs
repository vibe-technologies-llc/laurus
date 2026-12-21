use std::{
    cell::RefCell,
    collections::BTreeMap,
    ffi::{CStr, CString, c_char, c_void},
    ptr,
};

use ash::vk;

use super::{
    Code, Common, Core, Discovery, FAILED, Handle, Map, Owner, Picture, Requirement, Table, Wide,
};

const FINE: Code = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kept {
    Real(f32),
    Count(u32),
    Whole(i32),
    Pointer(usize),
}

pub type Told = BTreeMap<String, Kept>;

#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub lacks: u32,
    pub asks_for: Vec<CString>,
    pub capabilities: Told,
    pub modes: BTreeMap<i32, [[u32; 2]; 3]>,
    pub fails_to_make: bool,
    pub fails_to_upscale: bool,
    pub initialised: u32,
    pub shut_down: u32,
    pub maps_out: i32,
    pub made: Vec<Told>,
    pub released: u32,
    pub upscaled: Vec<Told>,
    pub told_of: Vec<String>,
}

thread_local! {
    static SCENE: RefCell<Scene> = RefCell::default();
    static ASKED_FOR: RefCell<Vec<vk::ExtensionProperties>> = const { RefCell::new(Vec::new()) };
}

pub fn set(scene: Scene) {
    SCENE.replace(scene);
}

pub fn scene() -> Scene {
    SCENE.with_borrow(Clone::clone)
}

pub fn changes(change: impl FnOnce(&mut Scene)) {
    SCENE.with_borrow_mut(change);
}

#[repr(C)]
struct Faked {
    map: Map,
    told: Told,
}

unsafe fn faked<'a>(map: *const Map) -> &'a mut Faked {
    unsafe { &mut *map.cast_mut().cast::<Faked>() }
}

unsafe fn text(of: *const c_char) -> String {
    unsafe { CStr::from_ptr(of) }
        .to_str()
        .expect("a name in Unicode")
        .to_owned()
}

unsafe fn wide(of: *const Wide) -> String {
    (0..)
        .map(|at| unsafe { of.add(at).read() })
        .take_while(|letter| *letter != 0)
        .map(|letter| char::from_u32(letter).expect("a letter"))
        .collect()
}

unsafe fn keeps(map: *mut Map, name: *const c_char, value: Kept) {
    unsafe { faked(map).told.insert(text(name), value) };
}

unsafe fn kept(map: *const Map, name: *const c_char) -> Option<Kept> {
    unsafe { faked(map).told.get(&text(name)).copied() }
}

unsafe extern "C" fn set_f32(map: *mut Map, name: *const c_char, value: f32) {
    unsafe { keeps(map, name, Kept::Real(value)) };
}

unsafe extern "C" fn set_u32(map: *mut Map, name: *const c_char, value: u32) {
    unsafe { keeps(map, name, Kept::Count(value)) };
}

unsafe extern "C" fn set_i32(map: *mut Map, name: *const c_char, value: i32) {
    unsafe { keeps(map, name, Kept::Whole(value)) };
}

unsafe extern "C" fn set_pointer(map: *mut Map, name: *const c_char, value: *const c_void) {
    unsafe { keeps(map, name, Kept::Pointer(value.addr())) };
}

unsafe extern "C" fn get_u32(map: *const Map, name: *const c_char, into: *mut u32) -> Code {
    match unsafe { kept(map, name) } {
        Some(Kept::Count(value)) => {
            unsafe { into.write(value) };

            FINE
        }

        _ => FAILED,
    }
}

unsafe extern "C" fn get_i32(map: *const Map, name: *const c_char, into: *mut i32) -> Code {
    match unsafe { kept(map, name) } {
        Some(Kept::Whole(value)) => {
            unsafe { into.write(value) };

            FINE
        }

        _ => FAILED,
    }
}

unsafe extern "C" fn get_pointer(
    _: *const Map,
    name: *const c_char,
    into: *mut *mut c_void,
) -> Code {
    if unsafe { text(name) } != "DLSSOptimalSettingsCallback" {
        return FAILED;
    }

    let tells: unsafe extern "C" fn(*mut Map) -> Code = sizes_of_a_mode;

    unsafe { into.write(tells as *mut c_void) };

    FINE
}

unsafe extern "C" fn sizes_of_a_mode(map: *mut Map) -> Code {
    let told = unsafe { &mut faked(map).told };
    let Some(Kept::Whole(mode)) = told.get("PerfQualityValue").copied() else {
        return FAILED;
    };
    let [best, least, most] = scene().modes.get(&mode).copied().unwrap_or_default();

    for (named, value) in [
        ("OutWidth", best[0]),
        ("OutHeight", best[1]),
        ("DLSS.Get.Dynamic.Min.Render.Width", least[0]),
        ("DLSS.Get.Dynamic.Min.Render.Height", least[1]),
        ("DLSS.Get.Dynamic.Max.Render.Width", most[0]),
        ("DLSS.Get.Dynamic.Max.Render.Height", most[1]),
    ] {
        told.insert(named.to_owned(), Kept::Count(value));
    }

    FINE
}

unsafe extern "C" fn never_set_u64(_: *mut Map, _: *const c_char, _: u64) {
    unreachable!("no whole number of 64 bits is told");
}

unsafe extern "C" fn never_set_f64(_: *mut Map, _: *const c_char, _: f64) {
    unreachable!("no real number of 64 bits is told");
}

unsafe extern "C" fn never_set_of_direct3d(_: *mut Map, _: *const c_char, _: *const c_void) {
    unreachable!("nothing of Direct3D is told");
}

unsafe extern "C" fn never_get_u64(_: *const Map, _: *const c_char, _: *mut u64) -> Code {
    FAILED
}

unsafe extern "C" fn never_get_f32(_: *const Map, _: *const c_char, _: *mut f32) -> Code {
    FAILED
}

unsafe extern "C" fn never_get_f64(_: *const Map, _: *const c_char, _: *mut f64) -> Code {
    FAILED
}

unsafe extern "C" fn never_get_of_direct3d(
    _: *const Map,
    _: *const c_char,
    _: *mut *mut c_void,
) -> Code {
    FAILED
}

unsafe extern "C" fn reset(map: *mut Map) {
    unsafe { faked(map).told.clear() };
}

static TABLE: Table = Table {
    set_u64: never_set_u64,
    set_f32,
    set_f64: never_set_f64,
    set_u32,
    set_i32,
    set_of_direct3d_11: never_set_of_direct3d,
    set_of_direct3d_12: never_set_of_direct3d,
    set_pointer,
    get_u64: never_get_u64,
    get_f32: never_get_f32,
    get_f64: never_get_f64,
    get_u32,
    get_i32,
    get_of_direct3d_11: never_get_of_direct3d,
    get_of_direct3d_12: never_get_of_direct3d,
    get_pointer,
    reset,
};

unsafe fn hands_out(told: Told, into: *mut *mut Map) -> Code {
    let faked = Box::new(Faked {
        map: Map { table: &TABLE },
        told,
    });

    changes(|scene| scene.maps_out += 1);

    unsafe { into.write(Box::into_raw(faked).cast()) };

    FINE
}

unsafe extern "C" fn init(
    project: *const c_char,
    engine: i32,
    engine_version: *const c_char,
    data: *const Wide,
    _: vk::Instance,
    _: vk::PhysicalDevice,
    _: vk::Device,
    _: vk::PFN_vkGetInstanceProcAddr,
    _: vk::PFN_vkGetDeviceProcAddr,
    sdk: i32,
    common: *const Common,
) -> Code {
    let paths = unsafe { &(*common).paths };
    let told_of = unsafe {
        vec![
            text(project),
            engine.to_string(),
            text(engine_version),
            wide(data),
            sdk.to_string(),
            paths.count.to_string(),
            wide(*paths.each),
        ]
    };

    changes(|scene| {
        scene.initialised += 1;
        scene.told_of = told_of;
    });

    FINE
}

unsafe extern "C" fn shutdown(_: vk::Device, _: *mut u32) -> Code {
    changes(|scene| scene.shut_down += 1);

    FINE
}

unsafe extern "C" fn allocate(into: *mut *mut Map) -> Code {
    unsafe { hands_out(Told::new(), into) }
}

unsafe extern "C" fn capabilities(into: *mut *mut Map) -> Code {
    unsafe { hands_out(scene().capabilities, into) }
}

unsafe extern "C" fn destroy(map: *mut Map) -> Code {
    drop(unsafe { Box::from_raw(map.cast::<Faked>()) });

    changes(|scene| scene.maps_out -= 1);

    FINE
}

unsafe extern "C" fn create(
    _: vk::Device,
    _: vk::CommandBuffer,
    _: i32,
    map: *mut Map,
    into: *mut Handle,
) -> Code {
    if scene().fails_to_make {
        return FAILED;
    }

    let told = unsafe { faked(map).told.clone() };

    changes(|scene| scene.made.push(told));

    unsafe { into.write(ptr::without_provenance_mut(1)) };

    FINE
}

unsafe extern "C" fn release(_: Handle) -> Code {
    changes(|scene| scene.released += 1);

    FINE
}

unsafe extern "C" fn evaluate(
    _: vk::CommandBuffer,
    _: Handle,
    map: *const Map,
    _: Option<unsafe extern "C" fn(f32, *mut bool)>,
) -> Code {
    let told = unsafe { faked(map).told.clone() };

    changes(|scene| scene.upscaled.push(told));

    match scene().fails_to_upscale {
        true => FAILED,
        false => FINE,
    }
}

unsafe extern "C" fn requirements(
    _: vk::Instance,
    _: vk::PhysicalDevice,
    _: *const Discovery,
    into: *mut Requirement,
) -> Code {
    unsafe { (*into).lacks = scene().lacks };

    FINE
}

unsafe extern "C" fn extensions(
    _: vk::Instance,
    _: vk::PhysicalDevice,
    _: *const Discovery,
    count: *mut u32,
    into: *mut *mut vk::ExtensionProperties,
) -> Code {
    let asked_for: Vec<_> = scene()
        .asks_for
        .iter()
        .map(|name| {
            vk::ExtensionProperties::default()
                .extension_name(name)
                .expect("a name that fits")
        })
        .collect();

    ASKED_FOR.with_borrow_mut(|kept| {
        *kept = asked_for;

        unsafe {
            count.write(kept.len() as u32);
            into.write(kept.as_mut_ptr());
        }
    });

    FINE
}

pub fn core() -> &'static Core {
    Box::leak(Box::new(Core {
        init,
        shutdown,
        allocate,
        capabilities,
        destroy,
        create,
        release,
        evaluate,
        requirements,
        extensions,
    }))
}

unsafe extern "system" fn no_function_of_an_instance(
    _: vk::Instance,
    _: *const c_char,
) -> vk::PFN_vkVoidFunction {
    None
}

unsafe extern "system" fn no_function_of_a_device(
    _: vk::Device,
    _: *const c_char,
) -> vk::PFN_vkVoidFunction {
    None
}

pub fn nobody() -> Owner {
    Owner {
        instance: vk::Instance::null(),
        physical: vk::PhysicalDevice::null(),
        device: vk::Device::null(),
        instance_functions: no_function_of_an_instance,
        device_functions: no_function_of_a_device,
    }
}

pub fn pointer_to(picture: &Picture) -> Kept {
    Kept::Pointer((&raw const *picture).addr())
}
