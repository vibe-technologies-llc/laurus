use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, OnceLock},
};

use ash::vk;
use laurus_core::Coding;
use laurus_platform::Size;
use rayon::prelude::*;

use crate::{
    binding::{Filled, Laid, Sets},
    device::{self, Device},
    emptying::Resident,
    error::{Error, Memory, Op, Result},
    films::FilmPicture,
    format::Format,
    heap::{Heap, Landing, Placed},
    memory::{Buffer, HeldFor, WHOLE_COLOUR_IMAGE},
    pace::Pace,
    pipeline::Compute,
    queue::{Lane, Submission},
    retired::Retired,
    shader::{Binding, Kind},
    structure::{
        Asked, Bottom, Built, STAYS_AS_BUILT, Triangles, aligned_for_scratch, asking, scratch_of,
        sizes_of,
    },
    texture::{Sampled, Texture},
};

const SCRATCH_OF_A_BATCH: u64 = 128 << 20;
const BOTTOM: vk::AccelerationStructureTypeKHR = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;

#[derive(Clone, Copy, Debug)]
pub struct Pixels<'a> {
    pub format: Format,
    pub size: Size,
    pub levels: &'a [&'a [u8]],
}

fn aligned(bytes: u64) -> u64 {
    bytes.next_multiple_of(16)
}

impl Pixels<'_> {
    pub fn staged_bytes(&self) -> u64 {
        self.levels
            .iter()
            .map(|level| aligned(level.len() as u64))
            .sum()
    }
}

struct ToAHeap {
    from: Buffer,
    into: Placed,
}

struct ToATexture {
    from: Buffer,
    into: Arc<Sampled>,
    regions: Vec<vk::BufferImageCopy>,
}

impl ToATexture {
    fn write(&mut self, pixels: &Pixels<'_>) -> Result<()> {
        for (region, bytes) in self.regions.iter().zip(pixels.levels) {
            self.from.write(region.buffer_offset, bytes)?;
        }

        Ok(())
    }
}

struct Batch {
    asked: Vec<usize>,
    scratch: u64,
}

#[derive(Clone, Copy)]
pub enum Seen<'a> {
    Texture(&'a Texture),
    Luma(&'a FilmPicture),
    Chroma(&'a FilmPicture),
}

pub struct Painting<'a> {
    pub with: &'a Compute,
    pub sees: &'a [(Binding, Seen<'a>)],
    pub into: Binding,
    pub format: Format,
    pub size: Size,
    pub pushed: &'a [u8],
}

struct ToBePainted {
    with: Arc<Laid>,
    sets: Vec<vk::DescriptorSet>,
    pushed: Vec<u8>,
    groups: [u32; 2],
    into: Arc<Sampled>,
    _seen: Vec<Arc<Sampled>>,
    films: Vec<FilmPicture>,
}

#[must_use]
pub struct Load {
    pace: Option<Arc<Pace>>,
    to_heaps: Vec<ToAHeap>,
    to_textures: Vec<ToATexture>,
    to_paint: Vec<ToBePainted>,
    sets: Vec<Sets>,
    to_build: Vec<Asked>,
    landing: Landing,
    lands_too: Vec<Landing>,
    device: Arc<device::Shared>,
}

impl Load {
    pub fn new(device: &Device) -> Self {
        Self {
            pace: None,
            to_heaps: Vec::new(),
            to_textures: Vec::new(),
            to_paint: Vec::new(),
            sets: Vec::new(),
            to_build: Vec::new(),
            landing: Landing::default(),
            lands_too: Vec::new(),
            device: Arc::clone(device.shared()),
        }
    }

    pub fn builds_at_the_pace_of(self, pace: &Arc<Pace>) -> Self {
        Self {
            pace: Some(Arc::clone(pace)),
            ..self
        }
    }

    pub fn takes_along(&mut self, other: Self) -> Result<()> {
        if !Arc::ptr_eq(&self.device, &other.device) {
            return Err(Error::OfAnotherDevice);
        }

        self.to_heaps.extend(other.to_heaps);
        self.to_textures.extend(other.to_textures);
        self.to_paint.extend(other.to_paint);
        self.sets.extend(other.sets);
        self.to_build.extend(other.to_build);
        self.lands_too.push(other.landing);
        self.lands_too.extend(other.lands_too);

        Ok(())
    }

    fn staged(&self, bytes: &[u8]) -> Result<Buffer> {
        let mut staged = Buffer::new(
            &self.device,
            bytes.len() as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
            (Memory::WrittenByTheHost, HeldFor::Staging),
        )?;

        staged.write(0, bytes)?;

        Ok(staged)
    }

    pub fn place(&mut self, heap: &Heap, bytes: &[u8], alignment: u64) -> Result<Placed> {
        if !heap.is_of(&self.device) {
            return Err(Error::OfAnotherDevice);
        }

        let placed = heap.place(bytes.len() as u64, alignment, &self.landing)?;

        self.to_heaps.push(ToAHeap {
            from: self.staged(bytes)?,
            into: placed.clone(),
        });

        Ok(placed)
    }

    fn prepared(&self, pixels: &Pixels<'_>) -> Result<(Texture, ToATexture)> {
        let Pixels {
            format,
            size,
            levels,
        } = *pixels;
        let most_levels = Coding::most_levels(size.width, size.height);
        let count = u32::try_from(levels.len()).unwrap_or(u32::MAX);

        if size.width == 0 || size.height == 0 || count == 0 || count > most_levels {
            return Err(Error::NotATexture {
                width: size.width,
                height: size.height,
                levels: count,
            });
        }

        let most = self.device.largest_picture();

        if size.width > most || size.height > most {
            return Err(Error::PictureTooLarge {
                width: size.width,
                height: size.height,
                most,
            });
        }

        let mut offset = 0;
        let mut regions = Vec::with_capacity(levels.len());

        for (level, bytes) in (0..).zip(levels) {
            let (width, height) = Coding::level_of(size.width, size.height, level);

            let size = Size { width, height };
            let wanted = format.bytes_of(size);

            if bytes.len() as u64 != wanted {
                return Err(Error::LevelBytesDiffer {
                    level,
                    given: bytes.len() as u64,
                    wanted,
                });
            }

            regions.push(
                vk::BufferImageCopy::default()
                    .buffer_offset(offset)
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: format.aspect(),
                        mip_level: level,
                        base_array_layer: 0,
                        layer_count: 1,
                    })
                    .image_extent(vk::Extent3D {
                        width: size.width,
                        height: size.height,
                        depth: 1,
                    }),
            );
            offset += aligned(wanted);
        }

        let texture = Texture::new(&self.device, format, size, count, &self.landing)?;
        let copy = ToATexture {
            from: Buffer::new(
                &self.device,
                offset,
                vk::BufferUsageFlags::TRANSFER_SRC,
                (Memory::WrittenByTheHost, HeldFor::Staging),
            )?,
            into: Arc::clone(texture.sampled()),
            regions,
        };

        Ok((texture, copy))
    }

    pub fn texture(&mut self, pixels: &Pixels<'_>) -> Result<Texture> {
        let (texture, mut copy) = self.prepared(pixels)?;

        copy.write(pixels)?;
        self.to_textures.push(copy);

        Ok(texture)
    }

    pub fn textures(&mut self, pixels: &[Pixels<'_>]) -> Result<Vec<Texture>> {
        if let [one] = pixels {
            return Ok(vec![self.texture(one)?]);
        }

        let mut textures = Vec::with_capacity(pixels.len());
        let mut copies = Vec::with_capacity(pixels.len());

        for one in pixels {
            let (texture, copy) = self.prepared(one)?;

            textures.push(texture);
            copies.push(copy);
        }

        copies
            .par_iter_mut()
            .zip(pixels)
            .try_for_each(|(copy, one)| copy.write(one))?;
        self.to_textures.extend(copies);

        Ok(textures)
    }

    pub fn bottom(&mut self, triangles: &Triangles<'_>) -> Result<Bottom> {
        for placed in [triangles.vertices, triangles.indices] {
            if !placed.heap().is_of(&self.device) {
                return Err(Error::OfAnotherDevice);
            }

            if !placed.has_landed() && !placed.is_waiting_for(&self.landing) {
                return Err(Error::NotLoadedYet);
            }
        }

        let asked = Asked::of(triangles)?;
        let bottom = Bottom {
            built: Arc::clone(&asked.into),
        };

        self.to_build.push(asked);

        Ok(bottom)
    }

    pub fn painted(&mut self, painting: &Painting<'_>) -> Result<Texture> {
        let laid = painting.with.laid_out();
        let Size { width, height } = painting.size;

        if !laid.is_of(&self.device) {
            return Err(Error::OfAnotherDevice);
        }

        laid.takes(painting.pushed)?;

        let most = self.device.limits().max_compute_work_group_count;
        let groups = painting.with.groups_over(painting.size);

        if groups.contains(&0) || groups[0] > most[0] || groups[1] > most[1] {
            return Err(Error::NotComputedOver { width, height });
        }

        let mut seen = Vec::new();
        let mut films = Vec::new();
        let mut filled = Vec::with_capacity(painting.sees.len() + 1);

        for (binding, one) in painting.sees {
            let is_ours = match one {
                Seen::Texture(texture) => texture.sampled().image().is_of(&self.device),
                Seen::Luma(film) | Seen::Chroma(film) => film.is_of(&self.device),
            };

            if !is_ours {
                return Err(Error::OfAnotherDevice);
            }

            let view = match one {
                Seen::Texture(texture) => {
                    if !texture.has_landed() && !texture.is_waiting_for(&self.landing) {
                        return Err(Error::NotLoadedYet);
                    }

                    seen.push(Arc::clone(texture.sampled()));

                    texture.sampled().image().view()
                }

                Seen::Luma(film) => {
                    films.push((*film).clone());

                    film.luma()
                }

                Seen::Chroma(film) => {
                    films.push((*film).clone());

                    film.chroma()
                }
            };

            filled.push((
                *binding,
                Kind::SampledImage,
                Filled::Image(
                    vk::DescriptorImageInfo::default()
                        .image_view(view)
                        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
                ),
            ));
        }

        let texture =
            Texture::painted(&self.device, painting.format, painting.size, &self.landing)?;

        filled.push((
            painting.into,
            Kind::StorageImage,
            Filled::Image(
                vk::DescriptorImageInfo::default()
                    .image_view(texture.sampled().image().view())
                    .image_layout(vk::ImageLayout::GENERAL),
            ),
        ));

        for (at, (binding, kind, _)) in filled.iter().enumerate() {
            let Binding { set, binding, .. } = *binding;

            let is_twice = filled[..at]
                .iter()
                .any(|(other, _, _)| (other.set, other.binding) == (set, binding));
            let declared = laid
                .bindings
                .iter()
                .find(|declared| (declared.set, declared.binding) == (set, binding))
                .filter(|_| !is_twice)
                .ok_or(Error::NotBoundHere { set, binding })?;

            if declared.kind != *kind {
                return Err(Error::BoundAsAnotherKind { set, binding });
            }
        }

        if let Some(unbound) = laid.used.iter().find(|used| {
            !filled
                .iter()
                .any(|(bound, _, _)| (bound.set, bound.binding) == (used.set, used.binding))
        }) {
            return Err(Error::NothingBound {
                program: laid.program,
                set: unbound.set,
                binding: unbound.binding,
            });
        }

        let filled: Vec<_> = filled
            .into_iter()
            .map(|(binding, _, filled)| (binding, filled))
            .collect();
        let mut sets = Sets::new(&self.device);

        self.to_paint.push(ToBePainted {
            sets: sets.filled(laid, &filled)?,
            with: Arc::clone(laid),
            pushed: painting.pushed.to_vec(),
            groups,
            into: Arc::clone(texture.sampled()),
            _seen: seen,
            films,
        });
        self.sets.push(sets);

        Ok(texture)
    }

    fn paint(&self, raw: &ash::Device, commands: vk::CommandBuffer) -> Result<()> {
        let over = |image| {
            vk::ImageMemoryBarrier2::default()
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(WHOLE_COLOUR_IMAGE)
        };

        let to_be_painted: Vec<_> = self
            .to_paint
            .iter()
            .map(|one| {
                over(one.into.image().raw())
                    .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::GENERAL)
            })
            .collect();
        let to_be_sampled: Vec<_> = self
            .to_paint
            .iter()
            .map(|one| {
                over(one.into.image().raw())
                    .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                    .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                    .old_layout(vk::ImageLayout::GENERAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            })
            .collect();

        unsafe {
            raw.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_painted),
            );
        }

        for one in &self.to_paint {
            one.with.bind(commands, &one.sets, &one.pushed)?;

            unsafe { raw.cmd_dispatch(commands, one.groups[0], one.groups[1], 1) };
        }

        unsafe {
            raw.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_sampled),
            );
        }

        Ok(())
    }

    fn waits_for(&self) -> Option<Submission> {
        self.to_paint
            .iter()
            .flat_map(|one| &one.films)
            .map(FilmPicture::decoded_by)
            .max_by_key(|by| by.number)
    }

    fn copy(&self, raw: &ash::Device, commands: vk::CommandBuffer) {
        let to_be_written: Vec<_> = self
            .to_textures
            .iter()
            .map(|copy| {
                vk::ImageMemoryBarrier2::default()
                    .dst_stage_mask(vk::PipelineStageFlags2::COPY)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(copy.into.image().raw())
                    .subresource_range(WHOLE_COLOUR_IMAGE)
            })
            .collect();
        let to_be_sampled: Vec<_> = self
            .to_textures
            .iter()
            .map(|copy| {
                vk::ImageMemoryBarrier2::default()
                    .src_stage_mask(vk::PipelineStageFlags2::COPY)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                    .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                    .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(copy.into.image().raw())
                    .subresource_range(WHOLE_COLOUR_IMAGE)
            })
            .collect();
        let seen_by_all_after = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COPY)
            .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ)];

        unsafe {
            raw.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_written),
            );

            for copy in &self.to_heaps {
                let region = [vk::BufferCopy::default()
                    .dst_offset(copy.into.offset())
                    .size(copy.from.bytes())];

                raw.cmd_copy_buffer(commands, copy.from.raw(), copy.into.heap().raw(), &region);
            }

            for copy in &self.to_textures {
                raw.cmd_copy_buffer_to_image(
                    commands,
                    copy.from.raw(),
                    copy.into.image().raw(),
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &copy.regions,
                );
            }

            raw.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default()
                    .memory_barriers(&seen_by_all_after)
                    .image_memory_barriers(&to_be_sampled),
            );
        }
    }

    fn batches(&self, scratches: &[u64]) -> Vec<Batch> {
        let mut batches: Vec<Batch> = Vec::new();

        for (index, scratch) in scratches.iter().enumerate() {
            match batches.last_mut() {
                Some(batch) if batch.scratch + scratch <= SCRATCH_OF_A_BATCH => {
                    batch.asked.push(index);
                    batch.scratch += scratch;
                }

                _ => batches.push(Batch {
                    asked: vec![index],
                    scratch: *scratch,
                }),
            }
        }

        batches
    }

    fn build(&self, to_build: &[Asked], commands: &Commands) -> Result<(Vec<Built>, Buffer)> {
        let raw = self.device.raw();
        let alignment = self.device.scratch_alignment();
        let geometries: Vec<_> = to_build.iter().map(|asked| [asked.geometry()]).collect();
        let sizes: Vec<_> = to_build
            .iter()
            .zip(&geometries)
            .map(|(asked, geometry)| {
                sizes_of(
                    &self.device,
                    &asking(BOTTOM, STAYS_AS_BUILT, geometry),
                    asked.triangles,
                )
            })
            .collect();

        let built = sizes
            .iter()
            .map(|sizes| Built::new(&self.device, sizes.structure, BOTTOM))
            .collect::<Result<Vec<_>>>()?;
        let scratches: Vec<u64> = sizes
            .iter()
            .map(|sizes| sizes.scratch.next_multiple_of(alignment))
            .collect();
        let batches = self.batches(&scratches);
        let most = batches.iter().map(|batch| batch.scratch).max().unwrap_or(0);
        let scratch = scratch_of(&self.device, most)?;
        let one_batch_after_another = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR)
            .src_access_mask(vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR)
            .dst_stage_mask(vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR)
            .dst_access_mask(
                vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR
                    | vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR,
            )];

        for batch in &batches {
            let mut at = aligned_for_scratch(&self.device, &scratch);
            let mut asked = Vec::with_capacity(batch.asked.len());
            let mut ranges = Vec::with_capacity(batch.asked.len());

            for index in &batch.asked {
                asked.push(
                    asking(BOTTOM, STAYS_AS_BUILT, &geometries[*index])
                        .dst_acceleration_structure(built[*index].raw())
                        .scratch_data(vk::DeviceOrHostAddressKHR { device_address: at }),
                );
                ranges.push([vk::AccelerationStructureBuildRangeInfoKHR::default()
                    .primitive_count(to_build[*index].triangles)]);
                at += scratches[*index];
            }

            let ranges: Vec<&[_]> = ranges.iter().map(|range| &range[..]).collect();

            unsafe {
                self.device.structures().cmd_build_acceleration_structures(
                    commands.buffer,
                    &asked,
                    &ranges,
                );
                raw.cmd_pipeline_barrier2(
                    commands.buffer,
                    &vk::DependencyInfo::default().memory_barriers(&one_batch_after_another),
                );
            }
        }

        Ok((built, scratch))
    }

    fn compacted(&self, built: &[Built], sizes: &[u64]) -> Result<(Vec<Built>, Submission)> {
        let compacted = sizes
            .iter()
            .map(|bytes| Built::new(&self.device, *bytes, BOTTOM))
            .collect::<Result<Vec<_>>>()?;
        let commands = Commands::begun(&self.device)?;
        let seen_by_all_after = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR)
            .src_access_mask(vk::AccessFlags2::ACCELERATION_STRUCTURE_WRITE_KHR)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::ACCELERATION_STRUCTURE_READ_KHR)];

        unsafe {
            for (from, into) in built.iter().zip(&compacted) {
                self.device.structures().cmd_copy_acceleration_structure(
                    commands.buffer,
                    &vk::CopyAccelerationStructureInfoKHR::default()
                        .src(from.raw())
                        .dst(into.raw())
                        .mode(vk::CopyAccelerationStructureModeKHR::COMPACT),
                );
            }

            self.device.raw().cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default().memory_barriers(&seen_by_all_after),
            );
        }

        let submitted = commands.submitted()?;

        self.device.wait_for(submitted)?;

        Ok((compacted, submitted))
    }

    fn show(&self) {
        for copy in &self.to_textures {
            copy.into.show();
        }

        for one in &self.to_paint {
            one.into.show();
        }

        for landing in self.lands_too.iter().chain([&self.landing]) {
            landing.lands();
        }
    }

    pub fn finish_among_the_frames(self) -> Result<()> {
        if !self.to_heaps.is_empty() || !self.to_build.is_empty() || !self.to_paint.is_empty() {
            return self.finish();
        }

        let commands = Commands::begun_on(&self.device, Lane::Frames)?;

        self.copy(self.device.raw(), commands.buffer);
        commands.submitted()?;
        self.show();

        Ok(())
    }

    fn builds(&self, to_build: &[Asked], commands: Commands, after: &[Submission]) -> Result<()> {
        let (built, _scratch) = self.build(to_build, &commands)?;
        let sizes = Queried::of(&self.device, &commands, &built)?;

        self.device.wait_for(commands.submitted_after(after)?)?;
        self.waits_to_build(to_build);

        let (compacted, _) = self.compacted(&built, &sizes.read()?)?;

        for (asked, compacted) in to_build.iter().zip(compacted) {
            let into: &OnceLock<Built> = &asked.into;

            into.set(compacted).ok();
        }

        Ok(())
    }

    fn waits_to_build(&self, to_build: &[Asked]) {
        if let Some(pace) = &self.pace {
            pace.takes(triangles_of(to_build));
        }
    }

    fn turns(&self) -> Vec<&[Asked]> {
        let a_turn = self
            .pace
            .as_ref()
            .filter(|pace| pace.is_awaited())
            .map_or(u64::MAX, |pace| pace.triangles_a_turn());

        in_turns_of(&self.to_build, a_turn, |asked| asked.triangles.into())
    }

    pub fn finish(self) -> Result<()> {
        let commands = Commands::begun(&self.device)?;

        self.copy(self.device.raw(), commands.buffer);

        if !self.to_paint.is_empty() {
            self.paint(self.device.raw(), commands.buffer)?;
        }

        let waits_for: Vec<_> = self.waits_for().into_iter().collect();
        let turns = self.turns();

        if let [all] = turns[..] {
            self.waits_to_build(all);
            self.builds(all, commands, &waits_for)?;
        } else {
            self.device
                .wait_for(commands.submitted_after(&waits_for)?)?;

            for turn in turns {
                self.waits_to_build(turn);
                self.builds(turn, Commands::begun(&self.device)?, &[])?;
            }
        }

        self.show();

        Ok(())
    }
}

fn triangles_of(to_build: &[Asked]) -> u64 {
    to_build
        .iter()
        .map(|asked| u64::from(asked.triangles))
        .sum()
}

fn in_turns_of<T>(all: &[T], most: u64, weighs: impl Fn(&T) -> u64) -> Vec<&[T]> {
    let mut turns = Vec::new();
    let mut first = 0;
    let mut weight = 0;

    for (at, one) in all.iter().enumerate() {
        let own = weighs(one);

        if at > first && own > most.saturating_sub(weight) {
            turns.push(&all[first..at]);
            first = at;
            weight = 0;
        }

        weight += own;
    }

    if first < all.len() {
        turns.push(&all[first..]);
    }

    turns
}

fn coarser_levels(texture: &Texture, fewer: u32) -> Vec<vk::ImageCopy> {
    let of = |mip_level| vk::ImageSubresourceLayers {
        aspect_mask: texture.format().aspect(),
        mip_level,
        base_array_layer: 0,
        layer_count: 1,
    };

    (fewer..texture.levels())
        .map(|level| {
            let (width, height) =
                Coding::level_of(texture.size().width, texture.size().height, level);

            vk::ImageCopy::default()
                .src_subresource(of(level))
                .dst_subresource(of(level - fewer))
                .extent(vk::Extent3D {
                    width,
                    height,
                    depth: 1,
                })
        })
        .collect()
}

impl Device {
    pub fn coarser(&self, textures: &[(&Texture, u32)]) -> Result<Vec<Option<Texture>>> {
        let device = self.shared();

        for (texture, fewer) in textures {
            if !texture.sampled().image().is_of(device) {
                return Err(Error::OfAnotherDevice);
            }

            if *fewer > 0 && !texture.has_landed() {
                return Err(Error::NotLoadedYet);
            }
        }

        let movable: Vec<Resident> = textures
            .iter()
            .filter(|(texture, _)| texture.has_landed())
            .filter_map(|(texture, _)| texture.sampled().image().resident())
            .collect();
        let emptied = device.emptying(&movable);

        let copied = self.copied(textures, &emptied);

        if copied.is_err() {
            device.stops_emptying(&emptied);
        }

        copied
    }

    fn copied(
        &self,
        textures: &[(&Texture, u32)],
        emptied: &BTreeSet<usize>,
    ) -> Result<Vec<Option<Texture>>> {
        let device = self.shared();
        let landing = Landing::default();
        let moves_out = |texture: &Texture| {
            texture.has_landed()
                && texture
                    .sampled()
                    .image()
                    .resident()
                    .is_some_and(|resident| emptied.contains(&resident.block))
        };

        let coarser = textures
            .iter()
            .map(|(texture, fewer)| {
                if *fewer == 0 && !moves_out(texture) {
                    return Ok(None);
                }

                let Size { width, height } = texture.size();

                let (width, height) = Coding::level_of(width, height, *fewer);
                let levels = texture.levels().saturating_sub(*fewer);

                if levels == 0 {
                    return Err(Error::NotATexture {
                        width,
                        height,
                        levels,
                    });
                }

                Texture::new(
                    device,
                    texture.format(),
                    Size { width, height },
                    levels,
                    &landing,
                )
                .map(Some)
            })
            .collect::<Result<Vec<_>>>()?;
        let copies: Vec<(&Texture, u32, &Texture)> = textures
            .iter()
            .zip(&coarser)
            .filter_map(|((from, fewer), into)| Some((*from, *fewer, into.as_ref()?)))
            .collect();

        if copies.is_empty() {
            return Ok(coarser);
        }

        let whole = |image| {
            vk::ImageMemoryBarrier2::default()
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(WHOLE_COLOUR_IMAGE)
        };
        let read_from: BTreeMap<u32, vk::Image> = copies
            .iter()
            .map(|(from, _, _)| (from.slot(), from.sampled().image().raw()))
            .collect();
        let begins = |image| {
            whole(image)
                .dst_stage_mask(vk::PipelineStageFlags2::COPY)
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        };
        let ends = |image| {
            whole(image)
                .src_stage_mask(vk::PipelineStageFlags2::COPY)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
        };
        let written_to = || {
            copies
                .iter()
                .map(|(_, _, into)| into.sampled().image().raw())
        };

        let before: Vec<_> = read_from
            .values()
            .map(|image| {
                begins(*image)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
                    .old_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                    .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            })
            .chain(written_to().map(|image| {
                begins(image)
                    .dst_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .old_layout(vk::ImageLayout::UNDEFINED)
                    .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            }))
            .collect();
        let after: Vec<_> = read_from
            .values()
            .map(|image| ends(*image).old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL))
            .chain(written_to().map(|image| {
                ends(image)
                    .src_access_mask(vk::AccessFlags2::TRANSFER_WRITE)
                    .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            }))
            .collect();

        let commands = Commands::begun_on(device, Lane::Frames)?;
        let raw = device.raw();

        unsafe {
            raw.cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default().image_memory_barriers(&before),
            );

            for (from, fewer, into) in &copies {
                raw.cmd_copy_image(
                    commands.buffer,
                    from.sampled().image().raw(),
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    into.sampled().image().raw(),
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &coarser_levels(from, *fewer),
                );
            }

            raw.cmd_pipeline_barrier2(
                commands.buffer,
                &vk::DependencyInfo::default().image_memory_barriers(&after),
            );
        }

        commands.submitted()?;

        for (_, _, into) in &copies {
            into.sampled().show();
        }

        landing.lands();

        Ok(coarser)
    }
}

pub struct Commands {
    lane: Lane,
    pool: vk::CommandPool,
    pub buffer: vk::CommandBuffer,
    submitted: Option<Submission>,
    device: Arc<device::Shared>,
}

impl Commands {
    pub fn begun(device: &Arc<device::Shared>) -> Result<Self> {
        Self::begun_on(device, Lane::Loads)
    }

    pub fn begun_on(device: &Arc<device::Shared>, lane: Lane) -> Result<Self> {
        let raw = device.raw();
        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::TRANSIENT)
            .queue_family_index(device.family_of(lane));

        let mut commands = Self {
            lane,
            pool: unsafe { raw.create_command_pool(&pooled, None) }
                .map_err(Op::CreatingACommandPool.failed())?,
            buffer: vk::CommandBuffer::null(),
            submitted: None,
            device: Arc::clone(device),
        };

        let allocated = vk::CommandBufferAllocateInfo::default()
            .command_pool(commands.pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        let begun = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        commands.buffer = unsafe { raw.allocate_command_buffers(&allocated) }
            .map_err(Op::AllocatingCommandBuffers.failed())?
            .first()
            .copied()
            .unwrap_or_default();

        unsafe { raw.begin_command_buffer(commands.buffer, &begun) }
            .map_err(Op::RecordingCommands.failed())?;

        Ok(commands)
    }

    pub fn submitted(self) -> Result<Submission> {
        self.submitted_after(&[])
    }

    pub fn submitted_after(mut self, others: &[Submission]) -> Result<Submission> {
        let waited_for: Vec<_> = others
            .iter()
            .map(|other| self.device.reaching(*other))
            .collect();

        unsafe { self.device.raw().end_command_buffer(self.buffer) }
            .map_err(Op::RecordingCommands.failed())?;

        let submission = self
            .device
            .submit(self.lane, self.buffer, &waited_for, &[])?;

        self.submitted = Some(submission);

        Ok(submission)
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        self.device.retire(Retired::CommandPool(self.pool), None);
    }
}

struct Queried {
    pool: vk::QueryPool,
    count: usize,
    device: Arc<device::Shared>,
}

impl Queried {
    fn of(device: &Arc<device::Shared>, commands: &Commands, built: &[Built]) -> Result<Self> {
        let count = u32::try_from(built.len()).unwrap_or(u32::MAX);
        let asked = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR)
            .query_count(count);
        let raws: Vec<_> = built.iter().map(Built::raw).collect();
        let queried = Self {
            pool: unsafe { device.raw().create_query_pool(&asked, None) }
                .map_err(Op::ReadingCompactedSizes.failed())?,
            count: built.len(),
            device: Arc::clone(device),
        };

        unsafe {
            device
                .raw()
                .cmd_reset_query_pool(commands.buffer, queried.pool, 0, count);
            device
                .structures()
                .cmd_write_acceleration_structures_properties(
                    commands.buffer,
                    &raws,
                    vk::QueryType::ACCELERATION_STRUCTURE_COMPACTED_SIZE_KHR,
                    queried.pool,
                    0,
                );
        }

        Ok(queried)
    }

    fn read(&self) -> Result<Vec<u64>> {
        let mut sizes = vec![0_u64; self.count];

        unsafe {
            self.device.raw().get_query_pool_results(
                self.pool,
                0,
                &mut sizes,
                vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT,
            )
        }
        .map_err(Op::ReadingCompactedSizes.failed())?;

        Ok(sizes)
    }
}

impl Drop for Queried {
    fn drop(&mut self) {
        self.device.retire(Retired::QueryPool(self.pool), None);
    }
}

#[cfg(test)]
mod tests {
    use super::in_turns_of;

    #[test]
    fn what_is_built_is_parted_into_turns_that_hold_no_more_than_one_may() {
        let parted = |all: &[u64], most| -> Vec<Vec<u64>> {
            in_turns_of(all, most, |one| *one)
                .into_iter()
                .map(<[u64]>::to_vec)
                .collect()
        };

        assert_eq!(
            parted(&[3, 4, 5, 20, 1, 9, 1], 10),
            [vec![3, 4], vec![5], vec![20], vec![1, 9], vec![1]]
        );
        assert_eq!(parted(&[3, 4, 5], u64::MAX), [[3, 4, 5]]);
        assert!(parted(&[], 10).is_empty());
    }
}
