use std::{
    ffi::{CStr, c_char},
    sync::{Arc, Weak},
};

use ash::vk::{self, Handle};
use laurus_pe::GetProcAddr;
use parking_lot::Mutex;

use crate::{device, retired::Retired};

const DESTROYS_A_VIEW: &CStr = c"vkDestroyImageView";

struct Known {
    raw: vk::Device,
    resolve: vk::PFN_vkGetDeviceProcAddr,
    destroy: vk::PFN_vkDestroyImageView,
    shared: Weak<device::Shared>,
}

static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());

pub fn looks_after(device: &Arc<device::Shared>) -> GetProcAddr {
    let raw = device.raw().handle();
    let mut known = KNOWN.lock();

    known.retain(|one| one.raw != raw);
    known.push(Known {
        raw,
        resolve: device.instance().raw().fp_v1_0().get_device_proc_addr,
        destroy: device.raw().fp_v1_0().destroy_image_view,
        shared: Arc::downgrade(device),
    });

    function_of_a_device
}

unsafe extern "sysv64" fn function_of_a_device(device: usize, name: *const c_char) -> usize {
    if unsafe { CStr::from_ptr(name) } == DESTROYS_A_VIEW {
        return destroyed_once_its_frame_has_landed as *const () as usize;
    }

    let device = vk::Device::from_raw(device as u64);
    let resolve = KNOWN
        .lock()
        .iter()
        .find(|known| known.raw == device)
        .map(|known| known.resolve);

    resolve
        .and_then(|resolve| unsafe { resolve(device, name) })
        .map_or(0, |found| found as *const () as usize)
}

unsafe extern "system" fn destroyed_once_its_frame_has_landed(
    device: vk::Device,
    view: vk::ImageView,
    _: *const vk::AllocationCallbacks<'_>,
) {
    let found = KNOWN
        .lock()
        .iter()
        .find(|known| known.raw == device)
        .map(|known| (known.shared.upgrade(), known.destroy));

    match found {
        Some((Some(shared), _)) if !view.is_null() => {
            shared.retire_past_the_next_submission(Retired::View(view));
        }

        Some((None, destroy)) => unsafe { destroy(device, view, std::ptr::null()) },
        _ => {}
    }
}
