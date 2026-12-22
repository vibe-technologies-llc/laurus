use std::ptr;

use ash::vk;
use laurus_core::av1::{REFERENCES, SLOTS, Sequence, Subsampled};

use super::Films;
use crate::error::{Error, Op, Result, Undecoded};

pub const SLOTS_NEEDED: u32 = SLOTS as u32 + 1;
pub const WHAT_IS_SHOWN_IS_FOR: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::VIDEO_DECODE_DST_KHR.as_raw()
        | vk::ImageUsageFlags::SAMPLED.as_raw()
        | vk::ImageUsageFlags::TRANSFER_SRC.as_raw(),
);

const SEEN_BY_ITS_PLANES: vk::ImageCreateFlags = vk::ImageCreateFlags::from_raw(
    vk::ImageCreateFlags::MUTABLE_FORMAT.as_raw() | vk::ImageCreateFlags::EXTENDED_USAGE.as_raw(),
);

pub struct Offered {
    pub alignment_of_bytes: u64,
    pub granularity: vk::Extent2D,
    pub least: vk::Extent2D,
    pub header: vk::ExtensionProperties,
    pub format: vk::Format,
    pub flags: vk::ImageCreateFlags,
}

const fn format_of(bits: u32) -> Option<vk::Format> {
    match bits {
        8 => Some(vk::Format::G8_B8R8_2PLANE_420_UNORM),
        10 => Some(vk::Format::G10X6_B10X6R10X6_2PLANE_420_UNORM_3PACK16),
        _ => None,
    }
}

pub fn profiled<T>(sequence: &Sequence, work: impl FnOnce(&vk::VideoProfileInfoKHR<'_>) -> T) -> T {
    let deep = if sequence.bits > 8 {
        vk::VideoComponentBitDepthFlagsKHR::TYPE_10
    } else {
        vk::VideoComponentBitDepthFlagsKHR::TYPE_8
    };
    let mut coded = vk::VideoDecodeAV1ProfileInfoKHR::default()
        .std_profile(sequence.profile)
        .film_grain_support(sequence.tools.film_grain);

    work(
        &vk::VideoProfileInfoKHR::default()
            .video_codec_operation(vk::VideoCodecOperationFlagsKHR::DECODE_AV1)
            .chroma_subsampling(vk::VideoChromaSubsamplingFlagsKHR::TYPE_420)
            .luma_bit_depth(deep)
            .chroma_bit_depth(deep)
            .push_next(&mut coded),
    )
}

pub const fn not_decoded(why: Undecoded) -> Error {
    Error::FilmNotDecodedHere { why }
}

impl Offered {
    pub fn of(films: &Films, physical: vk::PhysicalDevice, sequence: &Sequence) -> Result<Self> {
        if sequence.subsampled != Subsampled::Both {
            return Err(not_decoded(Undecoded::Subsampling));
        }

        let format = format_of(sequence.bits).ok_or(not_decoded(Undecoded::Depth {
            bits: sequence.bits,
        }))?;

        let mut coded = vk::VideoDecodeAV1CapabilitiesKHR::default();
        let mut decoding = vk::VideoDecodeCapabilitiesKHR::default();

        let mut able = vk::VideoCapabilitiesKHR::default()
            .push_next(&mut decoding)
            .push_next(&mut coded);

        profiled(sequence, |profile| unsafe {
            (films.offers.fp().get_physical_device_video_capabilities_khr)(
                physical, profile, &mut able,
            )
        })
        .result()
        .map_err(|_| not_decoded(Undecoded::Kind))?;

        let vk::VideoCapabilitiesKHR {
            min_bitstream_buffer_size_alignment,
            picture_access_granularity,
            min_coded_extent,
            max_coded_extent,
            max_dpb_slots,
            max_active_reference_pictures,
            std_header_version,
            ..
        } = able;
        let [width, height] = sequence.most;

        if width > max_coded_extent.width || height > max_coded_extent.height {
            return Err(not_decoded(Undecoded::Size { width, height }));
        }

        if max_dpb_slots < SLOTS_NEEDED || (max_active_reference_pictures as usize) < REFERENCES {
            return Err(not_decoded(Undecoded::Slots {
                offered: max_dpb_slots,
            }));
        }

        if !decoding
            .flags
            .contains(vk::VideoDecodeCapabilityFlagsKHR::DPB_AND_OUTPUT_DISTINCT)
        {
            return Err(not_decoded(Undecoded::Together));
        }

        let shown = films
            .formats(physical, sequence, WHAT_IS_SHOWN_IS_FOR)?
            .into_iter()
            .find(|offered| {
                offered.format == format
                    && offered.image_tiling == vk::ImageTiling::OPTIMAL
                    && offered.image_create_flags.contains(SEEN_BY_ITS_PLANES)
                    && offered.image_usage_flags.contains(WHAT_IS_SHOWN_IS_FOR)
            });
        let is_referred_to = films
            .formats(
                physical,
                sequence,
                vk::ImageUsageFlags::VIDEO_DECODE_DPB_KHR,
            )?
            .iter()
            .any(|offered| {
                offered.format == format && offered.image_tiling == vk::ImageTiling::OPTIMAL
            });

        if shown.is_none() || !is_referred_to {
            return Err(not_decoded(Undecoded::Laid));
        }

        Ok(Self {
            alignment_of_bytes: min_bitstream_buffer_size_alignment.max(1),
            granularity: vk::Extent2D {
                width: picture_access_granularity.width.max(1),
                height: picture_access_granularity.height.max(1),
            },
            least: min_coded_extent,
            header: std_header_version,
            format,
            flags: SEEN_BY_ITS_PLANES,
        })
    }

    pub const fn holding(&self, [width, height]: [u32; 2]) -> vk::Extent2D {
        vk::Extent2D {
            width: width.next_multiple_of(self.granularity.width),
            height: height.next_multiple_of(self.granularity.height),
        }
    }
}

impl Films {
    fn formats(
        &self,
        physical: vk::PhysicalDevice,
        sequence: &Sequence,
        usage: vk::ImageUsageFlags,
    ) -> Result<Vec<vk::VideoFormatPropertiesKHR<'static>>> {
        profiled(sequence, |profile| {
            let mut listed =
                vk::VideoProfileListInfoKHR::default().profiles(std::slice::from_ref(profile));

            let asked = vk::PhysicalDeviceVideoFormatInfoKHR::default()
                .image_usage(usage)
                .push_next(&mut listed);
            let call = self
                .offers
                .fp()
                .get_physical_device_video_format_properties_khr;
            let mut count = 0;

            let asked_how_many = unsafe { call(physical, &asked, &mut count, ptr::null_mut()) };

            if asked_how_many != vk::Result::SUCCESS {
                return Err(not_decoded(Undecoded::Laid));
            }

            let mut offered = vec![vk::VideoFormatPropertiesKHR::default(); count as usize];

            unsafe { call(physical, &asked, &mut count, offered.as_mut_ptr()) }
                .result()
                .map_err(Op::AskingWhatIsDecoded.failed())?;
            offered.truncate(count as usize);

            Ok(offered)
        })
    }
}
