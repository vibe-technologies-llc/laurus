mod decoder;
mod offered;
mod told;

use std::{
    collections::BTreeSet,
    ffi::{CStr, CString},
    ptr,
    sync::Arc,
};

use ash::{khr, vk};

pub use self::decoder::{FilmDecoder, FilmPicture};
use crate::{error::Result, instance, queue::Queue};

pub struct Films {
    queue: Arc<Queue>,
    offers: khr::video_queue::Instance,
    sessions: khr::video_queue::Device,
    decodes: khr::video_decode_queue::Device,
}

pub fn decodes_films(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    extensions: &BTreeSet<CString>,
) -> Option<u32> {
    if !Films::EXTENSIONS
        .into_iter()
        .all(|extension| extensions.contains(extension))
    {
        return None;
    }

    let count = unsafe { instance.get_physical_device_queue_family_properties2_len(physical) };

    let mut coded = vec![vk::QueueFamilyVideoPropertiesKHR::default(); count];
    let mut families: Vec<_> = coded
        .iter_mut()
        .map(|coded| vk::QueueFamilyProperties2::default().push_next(coded))
        .collect();

    unsafe { instance.get_physical_device_queue_family_properties2(physical, &mut families) };

    let decode: Vec<bool> = families
        .iter()
        .map(|family| {
            let family = family.queue_family_properties;

            family.queue_count > 0
                && family
                    .queue_flags
                    .contains(vk::QueueFlags::VIDEO_DECODE_KHR)
                && !family.queue_flags.contains(vk::QueueFlags::COMPUTE)
        })
        .collect();

    (0..)
        .zip(&coded)
        .zip(decode)
        .find(|((_, coded), decodes)| {
            *decodes
                && coded
                    .video_codec_operations
                    .contains(vk::VideoCodecOperationFlagsKHR::DECODE_AV1)
        })
        .map(|((index, _), _)| index)
}

impl Films {
    pub const EXTENSIONS: [&'static CStr; 3] = [
        khr::video_queue::NAME,
        khr::video_decode_queue::NAME,
        khr::video_decode_av1::NAME,
    ];

    pub fn of(instance: &instance::Shared, device: &ash::Device, family: u32) -> Result<Self> {
        let raw = instance.raw();

        Ok(Self {
            queue: Queue::of(device, family)?,
            offers: khr::video_queue::Instance::new(instance.loader(), raw),
            sessions: khr::video_queue::Device::new(raw, device),
            decodes: khr::video_decode_queue::Device::new(raw, device),
        })
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    pub fn destroy(
        &self,
        device: &ash::Device,
        session: vk::VideoSessionKHR,
        told: vk::VideoSessionParametersKHR,
    ) {
        let calls = self.sessions.fp();

        unsafe {
            (calls.destroy_video_session_parameters_khr)(device.handle(), told, ptr::null());
            (calls.destroy_video_session_khr)(device.handle(), session, ptr::null());
        }
    }
}
