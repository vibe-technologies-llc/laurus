use std::{
    cell::Cell,
    collections::BTreeSet,
    ffi::{CStr, c_char},
    ptr, slice,
    sync::{Arc, Weak},
};

use ash::vk::{self, Handle};
use laurus_pe::GetProcAddr;
use parking_lot::Mutex;

use crate::{device, retired::Retired};

const DESTROYS_A_VIEW: &CStr = c"vkDestroyImageView";
const MAKES_AN_IMAGE: &CStr = c"vkCreateImage";
const DESTROYS_AN_IMAGE: &CStr = c"vkDestroyImage";
const MOVES_IMAGES: &CStr = c"vkCmdPipelineBarrier";

const CLEARED_TO: vk::ClearColorValue = vk::ClearColorValue { uint32: [0; 4] };

#[derive(Clone, Copy)]
struct Calls {
    destroy_view: vk::PFN_vkDestroyImageView,
    make_image: vk::PFN_vkCreateImage,
    destroy_image: vk::PFN_vkDestroyImage,
    move_images: vk::PFN_vkCmdPipelineBarrier,
    clear_image: vk::PFN_vkCmdClearColorImage,
}

struct Known {
    raw: vk::Device,
    resolve: vk::PFN_vkGetDeviceProcAddr,
    calls: Calls,
    never_moved: BTreeSet<vk::Image>,
    shared: Weak<device::Shared>,
}

static KNOWN: Mutex<Vec<Known>> = Mutex::new(Vec::new());

thread_local! {
    static RECORDING_FOR: Cell<Option<vk::Device>> = const { Cell::new(None) };
}

pub fn looks_after(device: &Arc<device::Shared>) -> GetProcAddr {
    let raw = device.raw().handle();
    let made = device.raw().fp_v1_0();
    let mut known = KNOWN.lock();

    known.retain(|one| one.raw != raw);
    known.push(Known {
        raw,
        resolve: device.instance().raw().fp_v1_0().get_device_proc_addr,
        calls: Calls {
            destroy_view: made.destroy_image_view,
            make_image: made.create_image,
            destroy_image: made.destroy_image,
            move_images: made.cmd_pipeline_barrier,
            clear_image: made.cmd_clear_color_image,
        },
        never_moved: BTreeSet::new(),
        shared: Arc::downgrade(device),
    });

    function_of_a_device
}

#[must_use]
pub struct Recording {
    before: Option<vk::Device>,
}

impl Drop for Recording {
    fn drop(&mut self) {
        RECORDING_FOR.set(self.before);
    }
}

pub fn recording_for(device: vk::Device) -> Recording {
    Recording {
        before: RECORDING_FOR.replace(Some(device)),
    }
}

unsafe extern "sysv64" fn function_of_a_device(device: usize, name: *const c_char) -> usize {
    let device = vk::Device::from_raw(device as u64);
    let name = unsafe { CStr::from_ptr(name) };
    let resolve = KNOWN
        .lock()
        .iter()
        .find(|known| known.raw == device)
        .map(|known| known.resolve);

    let Some(resolve) = resolve else {
        return 0;
    };

    match name {
        _ if name == DESTROYS_A_VIEW => destroyed_once_its_frame_has_landed as *const () as usize,
        _ if name == MAKES_AN_IMAGE => made_to_start_at_nothing as *const () as usize,
        _ if name == DESTROYS_AN_IMAGE => forgotten_once_destroyed as *const () as usize,
        _ if name == MOVES_IMAGES => cleared_on_first_moving as *const () as usize,

        _ => {
            unsafe { resolve(device, name.as_ptr()) }.map_or(0, |found| found as *const () as usize)
        }
    }
}

fn calls_of(device: vk::Device) -> Option<Calls> {
    KNOWN
        .lock()
        .iter()
        .find(|known| known.raw == device)
        .map(|known| known.calls)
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
        .map(|known| (known.shared.upgrade(), known.calls.destroy_view));

    match found {
        Some((Some(shared), _)) if !view.is_null() => {
            shared.retire_past_the_next_submission(Retired::View(view));
        }

        Some((None, destroy)) => unsafe { destroy(device, view, ptr::null()) },
        _ => {}
    }
}

unsafe extern "system" fn made_to_start_at_nothing(
    device: vk::Device,
    asked: *const vk::ImageCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    image: *mut vk::Image,
) -> vk::Result {
    let Some(calls) = calls_of(device) else {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    };

    let made = unsafe { (calls.make_image)(device, asked, allocator, image) };
    let can_be_cleared = unsafe { asked.as_ref() }
        .is_some_and(|asked| asked.usage.contains(vk::ImageUsageFlags::TRANSFER_DST));

    if made == vk::Result::SUCCESS
        && can_be_cleared
        && let Some(known) = KNOWN.lock().iter_mut().find(|known| known.raw == device)
    {
        known.never_moved.insert(unsafe { *image });
    }

    made
}

unsafe extern "system" fn forgotten_once_destroyed(
    device: vk::Device,
    image: vk::Image,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    let destroy = KNOWN
        .lock()
        .iter_mut()
        .find(|known| known.raw == device)
        .map(|known| {
            known.never_moved.remove(&image);
            known.calls.destroy_image
        });

    if let Some(destroy) = destroy {
        unsafe { destroy(device, image, allocator) };
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn cleared_on_first_moving(
    commands: vk::CommandBuffer,
    after: vk::PipelineStageFlags,
    before: vk::PipelineStageFlags,
    dependency: vk::DependencyFlags,
    memory_count: u32,
    memory: *const vk::MemoryBarrier<'_>,
    buffer_count: u32,
    buffers: *const vk::BufferMemoryBarrier<'_>,
    image_count: u32,
    images: *const vk::ImageMemoryBarrier<'_>,
) {
    let given = match images.is_null() {
        true => &[][..],
        false => unsafe { slice::from_raw_parts(images, image_count as usize) },
    };

    let found = {
        let mut known = KNOWN.lock();
        let recording = RECORDING_FOR.get();

        known
            .iter()
            .rposition(|known| Some(known.raw) == recording)
            .or_else(|| known.len().checked_sub(1))
            .map(|at| {
                let known = &mut known[at];

                (known.calls, first_moves(given, &mut known.never_moved))
            })
    };

    let Some((calls, first)) = found else {
        return;
    };

    if first.is_empty() {
        return unsafe {
            (calls.move_images)(
                commands,
                after,
                before,
                dependency,
                memory_count,
                memory,
                buffer_count,
                buffers,
                image_count,
                images,
            )
        };
    }

    let to_be_cleared: Vec<_> = first.iter().map(|at| to_be_cleared(&given[*at])).collect();

    unsafe {
        (calls.move_images)(
            commands,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            0,
            ptr::null(),
            0,
            ptr::null(),
            to_be_cleared.len() as u32,
            to_be_cleared.as_ptr(),
        );
    }

    for cleared in &to_be_cleared {
        unsafe {
            (calls.clear_image)(
                commands,
                cleared.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &CLEARED_TO,
                1,
                &cleared.subresource_range,
            );
        }
    }

    let moved = once_cleared(given, &first);

    unsafe {
        (calls.move_images)(
            commands,
            after | vk::PipelineStageFlags::TRANSFER,
            before,
            dependency,
            memory_count,
            memory,
            buffer_count,
            buffers,
            moved.len() as u32,
            moved.as_ptr(),
        );
    }
}

fn first_moves(
    given: &[vk::ImageMemoryBarrier<'_>],
    never_moved: &mut BTreeSet<vk::Image>,
) -> Vec<usize> {
    given
        .iter()
        .enumerate()
        .filter(|(_, barrier)| {
            barrier.old_layout == vk::ImageLayout::UNDEFINED
                && barrier.subresource_range.aspect_mask == vk::ImageAspectFlags::COLOR
                && never_moved.remove(&barrier.image)
        })
        .map(|(at, _)| at)
        .collect()
}

fn to_be_cleared(first: &vk::ImageMemoryBarrier<'_>) -> vk::ImageMemoryBarrier<'static> {
    vk::ImageMemoryBarrier::default()
        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
        .old_layout(vk::ImageLayout::UNDEFINED)
        .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(first.image)
        .subresource_range(first.subresource_range)
}

fn once_cleared<'a>(
    given: &[vk::ImageMemoryBarrier<'a>],
    first: &[usize],
) -> Vec<vk::ImageMemoryBarrier<'a>> {
    let cleared: BTreeSet<_> = first.iter().map(|at| given[*at].image).collect();

    given
        .iter()
        .enumerate()
        .map(|(at, barrier)| {
            let after_the_clear = barrier.src_access_mask | vk::AccessFlags::TRANSFER_WRITE;

            match (first.contains(&at), cleared.contains(&barrier.image)) {
                (true, _) => barrier
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .src_access_mask(after_the_clear),

                (false, true) => barrier.src_access_mask(after_the_clear),
                (false, false) => *barrier,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
