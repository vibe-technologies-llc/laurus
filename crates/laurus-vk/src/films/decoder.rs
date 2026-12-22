use std::{ptr, slice, sync::Arc};

use ash::vk;
use laurus_core::av1::{
    Frame, MOST_POINTS_OF_CHROMA_GRAIN, MOST_POINTS_OF_LUMA_GRAIN, MOST_TILES_A_SIDE, Picture,
    REFERENCES, Sequence,
};

use super::{
    Films,
    offered::{Offered, SLOTS_NEEDED, WHAT_IS_SHOWN_IS_FOR, not_decoded, profiled},
    told,
};
use crate::{
    device::{self, Device},
    error::{Error, Memory, Misdescribed, Op, Result, Undecoded},
    load::Commands,
    memory::{Buffer, Held, HeldFor, Holding, Image, WHOLE_COLOUR_IMAGE},
    queue::{Lane, Submission},
    retired::{Filming, Retired},
};

const MOST_TILES: usize = 128;
const LEAST_BYTES_HELD: u64 = 1 << 18;
const EVERY_BLOCK_CHOOSES_ITS_FILTER: u8 = 4;
const MOST_BITS_OF_DIRECTIONS: u8 = 3;
const MOST_A_SIZE_IS_DOUBLED: u8 = 3;
const NO_SLOT: i32 = -1;
const LUMA: vk::ImageAspectFlags = vk::ImageAspectFlags::PLANE_0;
const CHROMA: vk::ImageAspectFlags = vk::ImageAspectFlags::PLANE_1;
const BITS_BELOW_A_DEEP_SAMPLE: u32 = 6;

struct Shown {
    image: Image,
    decoded: vk::ImageView,
    luma: vk::ImageView,
    chroma: vk::ImageView,
}

#[derive(Clone)]
pub struct FilmPicture {
    shown: Arc<Shown>,
    size: [u32; 2],
    bits: u32,
    by: Submission,
}

struct Session {
    raw: vk::VideoSessionKHR,
    told: vk::VideoSessionParametersKHR,
    memory: Vec<Held>,
    device: Arc<device::Shared>,
}

struct Referred {
    image: Image,
    view: vk::ImageView,
    slots: [Option<Arc<Picture>>; SLOTS_NEEDED as usize],
    is_laid_out: bool,
}

pub struct FilmDecoder {
    sequence: Sequence,
    offered: Offered,
    holds: vk::Extent2D,
    session: Session,
    referred: Referred,
    pool: Vec<Arc<Shown>>,
    bytes: Option<Buffer>,
    last: Option<Submission>,
    device: Arc<device::Shared>,
}

const fn misdescribed(why: Misdescribed) -> Error {
    Error::FilmMisdescribed { why }
}

fn viewed(
    image: &Image,
    format: vk::Format,
    (aspect_mask, layers): (vk::ImageAspectFlags, u32),
    usage: vk::ImageUsageFlags,
) -> Result<vk::ImageView> {
    let mut used = vk::ImageViewUsageCreateInfo::default().usage(usage);

    let asked = vk::ImageViewCreateInfo::default()
        .image(image.raw())
        .view_type(if layers > 1 {
            vk::ImageViewType::TYPE_2D_ARRAY
        } else {
            vk::ImageViewType::TYPE_2D
        })
        .format(format)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask,
            layer_count: layers,
            ..WHOLE_COLOUR_IMAGE
        })
        .push_next(&mut used);

    unsafe { image.device().raw().create_image_view(&asked, None) }
        .map_err(Op::CreatingAnImageView.failed())
}

fn pictured(
    device: &Arc<device::Shared>,
    sequence: &Sequence,
    offered: &Offered,
    asked: vk::ImageCreateInfo<'_>,
) -> Result<Image> {
    profiled(sequence, |profile| {
        let mut listed = vk::VideoProfileListInfoKHR::default().profiles(slice::from_ref(profile));

        let asked = asked
            .image_type(vk::ImageType::TYPE_2D)
            .format(offered.format)
            .mip_levels(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .push_next(&mut listed);

        Image::unviewed(device, &asked, HeldFor::Films)
    })
}

impl Shown {
    fn new(
        device: &Arc<device::Shared>,
        sequence: &Sequence,
        offered: &Offered,
        extent: vk::Extent2D,
    ) -> Result<Self> {
        let mut families = device.families().to_vec();

        families.push(device.family_of(Lane::Films));

        let asked = vk::ImageCreateInfo::default()
            .flags(offered.flags)
            .extent(extent.into())
            .array_layers(1)
            .usage(WHAT_IS_SHOWN_IS_FOR)
            .sharing_mode(vk::SharingMode::CONCURRENT)
            .queue_family_indices(&families);
        let [luma, chroma] = if sequence.bits > 8 {
            [vk::Format::R16_UNORM, vk::Format::R16G16_UNORM]
        } else {
            [vk::Format::R8_UNORM, vk::Format::R8G8_UNORM]
        };

        let mut shown = Self {
            image: pictured(device, sequence, offered, asked)?,
            decoded: vk::ImageView::null(),
            luma: vk::ImageView::null(),
            chroma: vk::ImageView::null(),
        };

        shown.decoded = viewed(
            &shown.image,
            offered.format,
            (vk::ImageAspectFlags::COLOR, 1),
            vk::ImageUsageFlags::VIDEO_DECODE_DST_KHR,
        )?;
        shown.luma = viewed(&shown.image, luma, (LUMA, 1), vk::ImageUsageFlags::SAMPLED)?;
        shown.chroma = viewed(
            &shown.image,
            chroma,
            (CHROMA, 1),
            vk::ImageUsageFlags::SAMPLED,
        )?;

        Ok(shown)
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        for view in [self.decoded, self.luma, self.chroma] {
            self.image.device().retire(Retired::View(view), None);
        }
    }
}

impl Session {
    fn new(
        device: &Arc<device::Shared>,
        films: &Films,
        sequence: &Sequence,
        (offered, most): (&Offered, vk::Extent2D),
    ) -> Result<Self> {
        let calls = films.sessions.fp();
        let of = device.raw().handle();

        let mut session = Self {
            raw: vk::VideoSessionKHR::null(),
            told: vk::VideoSessionParametersKHR::null(),
            memory: Vec::new(),
            device: Arc::clone(device),
        };

        profiled(sequence, |profile| {
            let asked = vk::VideoSessionCreateInfoKHR::default()
                .queue_family_index(films.queue().family())
                .video_profile(profile)
                .picture_format(offered.format)
                .reference_picture_format(offered.format)
                .max_coded_extent(most)
                .max_dpb_slots(SLOTS_NEEDED)
                .max_active_reference_pictures(REFERENCES as u32)
                .std_header_version(&offered.header);

            unsafe { (calls.create_video_session_khr)(of, &asked, ptr::null(), &mut session.raw) }
        })
        .result()
        .map_err(Op::CreatingAVideoSession.failed())?;

        session.stands_on_memory(films)?;

        told::sequence(sequence, |told| {
            let mut coded = vk::VideoDecodeAV1SessionParametersCreateInfoKHR::default()
                .std_sequence_header(told);

            let asked = vk::VideoSessionParametersCreateInfoKHR::default()
                .video_session(session.raw)
                .push_next(&mut coded);

            unsafe {
                (calls.create_video_session_parameters_khr)(
                    of,
                    &asked,
                    ptr::null(),
                    &mut session.told,
                )
            }
        })
        .result()
        .map_err(Op::CreatingAVideoSession.failed())?;

        Ok(session)
    }

    fn stands_on_memory(&mut self, films: &Films) -> Result<()> {
        let calls = films.sessions.fp();
        let of = self.device.raw().handle();

        let mut count = 0;

        unsafe {
            (calls.get_video_session_memory_requirements_khr)(
                of,
                self.raw,
                &mut count,
                ptr::null_mut(),
            )
        }
        .result()
        .map_err(Op::CreatingAVideoSession.failed())?;

        let mut needed = vec![vk::VideoSessionMemoryRequirementsKHR::default(); count as usize];

        unsafe {
            (calls.get_video_session_memory_requirements_khr)(
                of,
                self.raw,
                &mut count,
                needed.as_mut_ptr(),
            )
        }
        .result()
        .map_err(Op::CreatingAVideoSession.failed())?;
        needed.truncate(count as usize);

        let mut bound = Vec::with_capacity(needed.len());

        for one in &needed {
            let what = (Holding::Buffers, HeldFor::Films);
            let wanted = one.memory_requirements.into();

            let held = self
                .device
                .hold(wanted, Memory::OnTheDevice, what)
                .or_else(|_| self.device.hold(wanted, Memory::WrittenByTheHost, what))?;

            bound.push(
                vk::BindVideoSessionMemoryInfoKHR::default()
                    .memory_bind_index(one.memory_bind_index)
                    .memory(held.raw())
                    .memory_offset(held.offset())
                    .memory_size(one.memory_requirements.size),
            );
            self.memory.push(held);
        }

        unsafe {
            (calls.bind_video_session_memory_khr)(of, self.raw, bound.len() as u32, bound.as_ptr())
        }
        .result()
        .map_err(Op::BindingMemory.failed())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.device.retire(
            Retired::Filming(Filming {
                session: self.raw,
                told: self.told,
            }),
            None,
        );
        self.device.let_go(self.memory.drain(..));
    }
}

impl Referred {
    fn new(
        device: &Arc<device::Shared>,
        sequence: &Sequence,
        offered: &Offered,
        extent: vk::Extent2D,
    ) -> Result<Self> {
        let asked = vk::ImageCreateInfo::default()
            .extent(extent.into())
            .array_layers(SLOTS_NEEDED)
            .usage(vk::ImageUsageFlags::VIDEO_DECODE_DPB_KHR)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let mut referred = Self {
            image: pictured(device, sequence, offered, asked)?,
            view: vk::ImageView::null(),
            slots: Default::default(),
            is_laid_out: false,
        };

        referred.view = viewed(
            &referred.image,
            offered.format,
            (vk::ImageAspectFlags::COLOR, SLOTS_NEEDED),
            vk::ImageUsageFlags::VIDEO_DECODE_DPB_KHR,
        )?;

        Ok(referred)
    }

    fn slot_of(&self, picture: &Arc<Picture>) -> Option<usize> {
        self.slots
            .iter()
            .position(|held| held.as_ref().is_some_and(|held| Arc::ptr_eq(held, picture)))
    }

    fn forgets_all_but(&mut self, kept: &[Option<Arc<Picture>>]) {
        for slot in &mut self.slots {
            slot.take_if(|held| !kept.iter().flatten().any(|kept| Arc::ptr_eq(kept, held)));
        }
    }

    const fn resource(&self, slot: usize, size: [u32; 2]) -> vk::VideoPictureResourceInfoKHR<'_> {
        resource_of(self.view, slot as u32, size)
    }
}

impl Drop for Referred {
    fn drop(&mut self) {
        self.image.device().retire(Retired::View(self.view), None);
    }
}

const fn resource_of<'a>(
    view: vk::ImageView,
    layer: u32,
    [width, height]: [u32; 2],
) -> vk::VideoPictureResourceInfoKHR<'a> {
    vk::VideoPictureResourceInfoKHR {
        coded_extent: vk::Extent2D { width, height },
        base_array_layer: layer,
        image_view_binding: view,
        s_type: vk::StructureType::VIDEO_PICTURE_RESOURCE_INFO_KHR,
        p_next: ptr::null(),
        coded_offset: vk::Offset2D { x: 0, y: 0 },
        _marker: std::marker::PhantomData,
    }
}

impl FilmDecoder {
    pub fn new(device: &Device, sequence: &Sequence) -> Result<Self> {
        let shared = device.shared();
        let films = shared.films().ok_or(not_decoded(Undecoded::Device))?;

        let offered = Offered::of(films, shared.physical(), sequence)?;
        let most = vk::Extent2D {
            width: sequence.most[0].max(offered.least.width),
            height: sequence.most[1].max(offered.least.height),
        };

        let holds = offered.holding([most.width, most.height]);

        Ok(Self {
            sequence: *sequence,
            session: Session::new(shared, films, sequence, (&offered, most))?,
            referred: Referred::new(shared, sequence, &offered, holds)?,
            offered,
            holds,
            pool: Vec::new(),
            bytes: None,
            last: None,
            device: Arc::clone(shared),
        })
    }

    fn checked(&self, frame: &Frame<'_>) -> Result<()> {
        let picture = &frame.picture;
        let [width, height] = picture.size;
        let [most_across, most_down] = self.sequence.most;
        let least = self.offered.least;

        if width < least.width || height < least.height || width > most_across || height > most_down
        {
            return Err(misdescribed(Misdescribed::Sized { width, height }));
        }

        let tiles = &picture.tiles;
        let covered = [&tiles.across, &tiles.down]
            .map(|side| side.iter().map(|side| u32::from(*side)).sum::<u32>());

        let is_tiled = [&tiles.across, &tiles.down]
            .into_iter()
            .all(|side| (1..=MOST_TILES_A_SIDE).contains(&side.len()) && !side.contains(&0))
            && covered == picture.blocks(&self.sequence.tools)
            && tiles.count() <= MOST_TILES
            && tiles.count() == frame.tiles.len()
            && usize::from(tiles.context_from) < tiles.count();

        if !is_tiled {
            return Err(misdescribed(Misdescribed::Tiled));
        }

        let bytes = frame.bytes.len() as u64;
        let is_within = u64::from(frame.header_at) < bytes
            && u32::try_from(bytes).is_ok()
            && frame
                .tiles
                .iter()
                .all(|(at, size)| *size > 0 && u64::from(*at) + u64::from(*size) <= bytes);

        if !is_within {
            return Err(misdescribed(Misdescribed::Bytes));
        }

        let is_grained_soundly = picture.grain.is_none_or(|grain| {
            usize::from(grain.luma.count) <= MOST_POINTS_OF_LUMA_GRAIN
                && [grain.blue, grain.red]
                    .iter()
                    .all(|points| usize::from(points.count) <= MOST_POINTS_OF_CHROMA_GRAIN)
                && self.sequence.tools.film_grain
        });

        if !is_grained_soundly {
            return Err(misdescribed(Misdescribed::Grained));
        }

        let is_in_a_mode = picture.interpolated <= EVERY_BLOCK_CHOOSES_ITS_FILTER
            && picture.directed.bits <= MOST_BITS_OF_DIRECTIONS
            && picture
                .skips
                .unwrap_or_default()
                .into_iter()
                .all(|name| usize::from(name) <= REFERENCES)
            && picture
                .restored
                .sizes_doubled_over_32
                .iter()
                .all(|doubled| *doubled <= MOST_A_SIZE_IS_DOUBLED)
            && usize::from(picture.primary) <= REFERENCES;

        if !is_in_a_mode {
            return Err(misdescribed(Misdescribed::Moded));
        }

        Ok(())
    }

    fn referring(&self, frame: &Frame<'_>) -> Result<[i32; REFERENCES]> {
        let mut named = [NO_SLOT; REFERENCES];

        if frame.picture.kind.is_intra() {
            return Ok(named);
        }

        for (name, (slot, held)) in named.iter_mut().zip(frame.picture.refers_to).enumerate() {
            *slot = frame
                .before
                .get(usize::from(held))
                .and_then(Option::as_ref)
                .and_then(|picture| self.referred.slot_of(picture))
                .ok_or(misdescribed(Misdescribed::Referring { name }))? as i32;
        }

        Ok(named)
    }

    fn shown(&mut self) -> Result<Arc<Shown>> {
        if let Some(free) = self.pool.iter().find(|one| Arc::strong_count(one) == 1) {
            return Ok(Arc::clone(free));
        }

        let shown = Arc::new(Shown::new(
            &self.device,
            &self.sequence,
            &self.offered,
            self.holds,
        )?);

        self.pool.push(Arc::clone(&shown));

        Ok(shown)
    }

    fn takes(&mut self, bytes: &[u8]) -> Result<(vk::Buffer, u64)> {
        let needed = (bytes.len() as u64).next_multiple_of(self.offered.alignment_of_bytes);

        if self.bytes.as_ref().is_none_or(|held| held.bytes() < needed) {
            let holds = needed
                .max(LEAST_BYTES_HELD)
                .next_power_of_two()
                .next_multiple_of(self.offered.alignment_of_bytes);

            self.bytes = None;
            self.bytes = Some(profiled(&self.sequence, |profile| {
                let mut listed =
                    vk::VideoProfileListInfoKHR::default().profiles(slice::from_ref(profile));

                let asked = vk::BufferCreateInfo::default()
                    .size(holds)
                    .usage(vk::BufferUsageFlags::VIDEO_DECODE_SRC_KHR)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .push_next(&mut listed);

                Buffer::made_as(
                    &self.device,
                    &asked,
                    (Memory::WrittenByTheHost, HeldFor::Films),
                )
            })?);
        }

        let Some(held) = &mut self.bytes else {
            return Err(Error::NotSeenByTheHost);
        };
        let left = vec![0; (needed - bytes.len() as u64) as usize];

        held.write(0, bytes)?;
        held.write(bytes.len() as u64, &left)?;

        Ok((held.raw(), needed))
    }

    pub fn decode(&mut self, frame: &Frame<'_>) -> Result<FilmPicture> {
        self.checked(frame)?;

        if let Some(last) = self.last.take() {
            self.device.wait_for(last)?;
        }

        self.referred.forgets_all_but(frame.before);

        let named = self.referring(frame)?;
        let into = self
            .referred
            .slots
            .iter()
            .position(Option::is_none)
            .ok_or(not_decoded(Undecoded::Slots {
                offered: SLOTS_NEEDED,
            }))?;
        let shown = self.shown()?;
        let read = self.takes(frame.bytes)?;

        let commands = Commands::begun_on(&self.device, Lane::Films)?;

        self.laid_out(commands.buffer, &shown, vk::ImageLayout::UNDEFINED);
        self.records(commands.buffer, frame, &named, (into, &shown), read)?;
        self.laid_out(
            commands.buffer,
            &shown,
            vk::ImageLayout::VIDEO_DECODE_DST_KHR,
        );

        let by = commands.submitted()?;

        self.referred.is_laid_out = true;
        self.referred.slots[into] =
            (frame.picture.refreshes != 0).then(|| Arc::clone(frame.picture));
        self.last = Some(by);

        Ok(FilmPicture {
            shown,
            size: frame.picture.size,
            bits: self.sequence.bits,
            by,
        })
    }

    fn laid_out(&self, commands: vk::CommandBuffer, shown: &Shown, from: vk::ImageLayout) {
        let decodes = vk::PipelineStageFlags2::VIDEO_DECODE_KHR;
        let is_begun = from == vk::ImageLayout::UNDEFINED;
        let on = |image: &Image, layer_count| {
            vk::ImageMemoryBarrier2::default()
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image.raw())
                .subresource_range(vk::ImageSubresourceRange {
                    layer_count,
                    ..WHOLE_COLOUR_IMAGE
                })
        };

        let of_the_shown = if is_begun {
            on(&shown.image, 1)
                .dst_stage_mask(decodes)
                .dst_access_mask(vk::AccessFlags2::VIDEO_DECODE_WRITE_KHR)
                .old_layout(from)
                .new_layout(vk::ImageLayout::VIDEO_DECODE_DST_KHR)
        } else {
            on(&shown.image, 1)
                .src_stage_mask(decodes)
                .src_access_mask(vk::AccessFlags2::VIDEO_DECODE_WRITE_KHR)
                .old_layout(from)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
        };
        let of_the_referred = on(&self.referred.image, SLOTS_NEEDED)
            .src_stage_mask(decodes)
            .src_access_mask(vk::AccessFlags2::VIDEO_DECODE_WRITE_KHR)
            .dst_stage_mask(decodes)
            .dst_access_mask(
                vk::AccessFlags2::VIDEO_DECODE_READ_KHR | vk::AccessFlags2::VIDEO_DECODE_WRITE_KHR,
            )
            .old_layout(if self.referred.is_laid_out {
                vk::ImageLayout::VIDEO_DECODE_DPB_KHR
            } else {
                vk::ImageLayout::UNDEFINED
            })
            .new_layout(vk::ImageLayout::VIDEO_DECODE_DPB_KHR);

        let both = [of_the_shown, of_the_referred];
        let changed = if is_begun { &both[..] } else { &both[..1] };

        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(changed),
            );
        }
    }

    fn records(
        &self,
        commands: vk::CommandBuffer,
        frame: &Frame<'_>,
        named: &[i32; REFERENCES],
        (into, shown): (usize, &Shown),
        (bytes, bytes_read): (vk::Buffer, u64),
    ) -> Result<()> {
        let films = self.device.films().ok_or(not_decoded(Undecoded::Device))?;
        let picture = &**frame.picture;

        let mut slots: Vec<usize> = named
            .iter()
            .filter_map(|slot| usize::try_from(*slot).ok())
            .collect();

        slots.sort_unstable();
        slots.dedup();

        let referred: Vec<(usize, &Picture)> = slots
            .into_iter()
            .filter_map(|slot| Some((slot, &**self.referred.slots[slot].as_ref()?)))
            .collect();
        let resources: Vec<_> = referred
            .iter()
            .map(|(slot, picture)| self.referred.resource(*slot, picture.size))
            .collect();
        let told: Vec<_> = referred
            .iter()
            .map(|(_, picture)| told::reference(picture))
            .collect();
        let mut coded: Vec<_> = told
            .iter()
            .map(|told| vk::VideoDecodeAV1DpbSlotInfoKHR::default().std_reference_info(told))
            .collect();

        let references: Vec<_> = referred
            .iter()
            .zip(&resources)
            .zip(&mut coded)
            .map(|(((slot, _), resource), coded)| {
                vk::VideoReferenceSlotInfoKHR::default()
                    .slot_index(*slot as i32)
                    .picture_resource(resource)
                    .push_next(coded)
            })
            .collect();

        let resource_set_up = self.referred.resource(into, picture.size);
        let told_set_up = told::reference(picture);
        let mut coded_set_up =
            vk::VideoDecodeAV1DpbSlotInfoKHR::default().std_reference_info(&told_set_up);

        let set_up = vk::VideoReferenceSlotInfoKHR::default()
            .slot_index(into as i32)
            .picture_resource(&resource_set_up)
            .push_next(&mut coded_set_up);
        let bound: Vec<_> = references
            .iter()
            .copied()
            .chain([vk::VideoReferenceSlotInfoKHR::default()
                .slot_index(NO_SLOT)
                .picture_resource(&resource_set_up)])
            .collect();

        let offsets: Vec<u32> = frame.tiles.iter().map(|(at, _)| *at).collect();
        let sizes: Vec<u32> = frame.tiles.iter().map(|(_, size)| *size).collect();
        let begun = vk::VideoBeginCodingInfoKHR::default()
            .video_session(self.session.raw)
            .video_session_parameters(self.session.told)
            .reference_slots(&bound);
        let started_over =
            vk::VideoCodingControlInfoKHR::default().flags(vk::VideoCodingControlFlagsKHR::RESET);

        told::picture(picture, &self.sequence.tools, |told| {
            let mut coded = vk::VideoDecodeAV1PictureInfoKHR::default()
                .std_picture_info(told)
                .reference_name_slot_indices(*named)
                .frame_header_offset(frame.header_at)
                .tile_offsets(&offsets)
                .tile_sizes(&sizes);

            let decoded = vk::VideoDecodeInfoKHR::default()
                .src_buffer(bytes)
                .src_buffer_range(bytes_read)
                .dst_picture_resource(resource_of(shown.decoded, 0, picture.size))
                .setup_reference_slot(&set_up)
                .reference_slots(&references)
                .push_next(&mut coded);
            let calls = films.sessions.fp();

            unsafe {
                (calls.cmd_begin_video_coding_khr)(commands, &begun);

                if !self.referred.is_laid_out {
                    (calls.cmd_control_video_coding_khr)(commands, &started_over);
                }

                (films.decodes.fp().cmd_decode_video_khr)(commands, &decoded);
                (calls.cmd_end_video_coding_khr)(commands, &vk::VideoEndCodingInfoKHR::default());
            }
        });

        Ok(())
    }
}

impl FilmPicture {
    pub const fn size(&self) -> [u32; 2] {
        self.size
    }

    pub const fn bits(&self) -> u32 {
        self.bits
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        self.shown.image.is_of(device)
    }

    pub(crate) const fn decoded_by(&self) -> Submission {
        self.by
    }

    pub(crate) fn luma(&self) -> vk::ImageView {
        self.shown.luma
    }

    pub(crate) fn chroma(&self) -> vk::ImageView {
        self.shown.chroma
    }

    pub fn samples(&self) -> Result<[Vec<u16>; 3]> {
        let device = self.shown.image.device();
        let [width, height] = self.size;

        let [across, down] = [width.div_ceil(2), height.div_ceil(2)];
        let bytes_a_sample = if self.bits > 8 { 2 } else { 1 };
        let bytes_of_luma = u64::from(width) * u64::from(height) * bytes_a_sample;
        let chroma_at = bytes_of_luma.next_multiple_of(4);

        let bytes_of_chroma = u64::from(across) * u64::from(down) * 2 * bytes_a_sample;
        let read = Buffer::new(
            device,
            chroma_at + bytes_of_chroma,
            vk::BufferUsageFlags::TRANSFER_DST,
            (Memory::ReadByTheHost, HeldFor::Staging),
        )?;

        let of = |aspect_mask, at, width, height| {
            vk::BufferImageCopy::default()
                .buffer_offset(at)
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D {
                    width,
                    height,
                    depth: 1,
                })
        };
        let copied = [
            of(LUMA, 0, width, height),
            of(CHROMA, chroma_at, across, down),
        ];
        let turned = |from, to| {
            [vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::MEMORY_READ)
                .old_layout(from)
                .new_layout(to)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.shown.image.raw())
                .subresource_range(WHOLE_COLOUR_IMAGE)]
        };
        let sampled = vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL;
        let copied_from = vk::ImageLayout::TRANSFER_SRC_OPTIMAL;
        let seen_by_the_host = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::HOST)
            .dst_access_mask(vk::AccessFlags2::HOST_READ)];

        let commands = Commands::begun(device)?;
        let raw = device.raw();

        unsafe {
            raw.cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default().image_memory_barriers(&turned(sampled, copied_from)),
            );
            raw.cmd_copy_image_to_buffer(
                commands.buffer,
                self.shown.image.raw(),
                copied_from,
                read.raw(),
                &copied,
            );
            raw.cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default()
                    .memory_barriers(&seen_by_the_host)
                    .image_memory_barriers(&turned(copied_from, sampled)),
            );
        }

        device.wait_for(commands.submitted_after(&[self.by])?)?;

        let bytes = read.read()?;
        let (luma, chroma) = bytes.split_at(chroma_at as usize);
        let codes = |bytes: &[u8]| -> Vec<u16> {
            if self.bits > 8 {
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_ne_bytes(*pair) >> BITS_BELOW_A_DEEP_SAMPLE)
                    .collect()
            } else {
                bytes.iter().copied().map(u16::from).collect()
            }
        };

        let chroma = codes(chroma);

        Ok([
            codes(&luma[..bytes_of_luma as usize]),
            chroma.iter().copied().step_by(2).collect(),
            chroma.iter().copied().skip(1).step_by(2).collect(),
        ])
    }
}
