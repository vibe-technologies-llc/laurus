use std::{
    ffi::{CStr, CString, c_char},
    sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use crate::thunk;

const FLOAT_ARGUMENTS: [&str; 4] = [
    "vkCmdSetLineWidth",
    "vkCmdSetDepthBias",
    "vkCmdSetDepthBounds",
    "vkCmdSetExtraPrimitiveOverestimationSizeEXT",
];

const SYSTEM_LOADER: &CStr = c"libvulkan.so.1";

pub type GetProcAddr = unsafe extern "sysv64" fn(usize, *const c_char) -> usize;

#[derive(Debug, thiserror::Error)]
pub enum VulkanError {
    #[error("the system's Vulkan loader would not open")]
    Unopened,

    #[error("the system's Vulkan loader exports no {name:?}")]
    Missing { name: &'static CStr },
}

struct Vulkan {
    library: usize,
    device: GetProcAddr,
    instance: GetProcAddr,
}

static HOST_DEVICE_PROC_ADDR: AtomicUsize = AtomicUsize::new(0);

static VULKAN: LazyLock<Result<Vulkan, VulkanError>> = LazyLock::new(|| {
    let library =
        unsafe { libc::dlopen(SYSTEM_LOADER.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) } as usize;

    if library == 0 {
        return Err(VulkanError::Unopened);
    }

    let lookup = |name: &'static CStr| {
        exported(library, name)
            .map(|address| unsafe { std::mem::transmute::<usize, GetProcAddr>(address) })
            .ok_or(VulkanError::Missing { name })
    };

    let device = lookup(c"vkGetDeviceProcAddr")?;
    let instance = lookup(c"vkGetInstanceProcAddr")?;

    Ok(Vulkan {
        library,
        device,
        instance,
    })
});

fn exported(library: usize, name: &CStr) -> Option<usize> {
    let address = unsafe { libc::dlsym(library as *mut libc::c_void, name.as_ptr()) } as usize;

    (address != 0).then_some(address)
}

fn bridge(name: &str, target: usize) -> usize {
    if target == 0 {
        return 0;
    }

    if FLOAT_ARGUMENTS.contains(&name) {
        tracing::warn!("{name} takes floating-point arguments the Win64 bridge cannot carry");
        return 0;
    }

    match thunk::win64(name, target) {
        Ok(thunk) => thunk,

        Err(error) => {
            tracing::error!("{name}: {error}");
            0
        }
    }
}

fn own(name: &str) -> Option<usize> {
    match name {
        "vkGetDeviceProcAddr" => Some(get_device_proc_addr as *const () as usize),
        "vkGetInstanceProcAddr" => Some(get_instance_proc_addr as *const () as usize),
        _ => None,
    }
}

unsafe extern "win64" fn get_device_proc_addr(device: usize, name: *const c_char) -> usize {
    let Ok(vulkan) = VULKAN.as_ref() else {
        return 0;
    };

    let text = unsafe { CStr::from_ptr(name) }.to_string_lossy();

    if let Some(own) = own(&text) {
        return own;
    }

    let resolver = match HOST_DEVICE_PROC_ADDR.load(Ordering::Acquire) {
        0 => vulkan.device,
        host => unsafe { std::mem::transmute::<usize, GetProcAddr>(host) },
    };

    bridge(&text, unsafe { resolver(device, name) })
}

unsafe extern "win64" fn get_instance_proc_addr(instance: usize, name: *const c_char) -> usize {
    let Ok(vulkan) = VULKAN.as_ref() else {
        return 0;
    };

    let text = unsafe { CStr::from_ptr(name) }.to_string_lossy();

    if let Some(own) = own(&text) {
        return own;
    }

    bridge(&text, unsafe { (vulkan.instance)(instance, name) })
}

pub fn resolve(name: &str) -> Option<usize> {
    let vulkan = VULKAN.as_ref().ok()?;

    if let Some(own) = own(name) {
        return Some(own);
    }

    let target = exported(vulkan.library, &CString::new(name).ok()?)?;

    Some(bridge(name, target)).filter(|&thunk| thunk != 0)
}

pub fn device_proc_addr(host: GetProcAddr) -> Result<usize, &'static VulkanError> {
    VULKAN.as_ref()?;

    HOST_DEVICE_PROC_ADDR.store(host as usize, Ordering::Release);

    Ok(get_device_proc_addr as *const () as usize)
}
