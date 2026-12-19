use std::sync::{Arc, OnceLock};

use ash::vk;
use laurus_platform::Size;

use crate::{
    device::{self, Device, Submission},
    error::{Error, Memory, Op, Result},
    format::Format,
    heap::{Heap, Landing, Placed},
    memory::{Buffer, WHOLE_COLOUR_IMAGE},
    retired::Retired,
    structure::{
        Asked, Bottom, Built, Triangles, aligned_for_scratch, asking, scratch_of, sizes_of,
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

struct ToAHeap {
    from: Buffer,
    into: Placed,
}

struct ToATexture {
    from: Buffer,
    into: Arc<Sampled>,
    regions: Vec<vk::BufferImageCopy>,
}

struct Batch {
    asked: Vec<usize>,
    scratch: u64,
}

#[must_use]
pub struct Load {
    to_heaps: Vec<ToAHeap>,
    to_textures: Vec<ToATexture>,
    to_build: Vec<Asked>,
    landing: Landing,
    device: Arc<device::Shared>,
}

const fn level_of(size: Size, level: u32) -> Size {
    const fn halved(length: u32, level: u32) -> u32 {
        let halved = if level < u32::BITS {
            length >> level
        } else {
            0
        };

        if halved == 0 { 1 } else { halved }
    }

    Size {
        width: halved(size.width, level),
        height: halved(size.height, level),
    }
}

impl Load {
    pub fn new(device: &Device) -> Self {
        Self {
            to_heaps: Vec::new(),
            to_textures: Vec::new(),
            to_build: Vec::new(),
            landing: Landing::default(),
            device: Arc::clone(device.shared()),
        }
    }

    fn staged(&self, bytes: &[u8]) -> Result<Buffer> {
        let mut staged = Buffer::new(
            &self.device,
            bytes.len() as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
            Memory::WrittenByTheHost,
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

    pub fn texture(&mut self, pixels: &Pixels<'_>) -> Result<Texture> {
        let Pixels {
            format,
            size,
            levels,
        } = *pixels;
        let most_levels = u32::BITS - size.width.max(size.height).leading_zeros();
        let count = u32::try_from(levels.len()).unwrap_or(u32::MAX);

        if size.width == 0 || size.height == 0 || count == 0 || count > most_levels {
            return Err(Error::NotATexture {
                width: size.width,
                height: size.height,
                levels: count,
            });
        }

        let mut together = Vec::new();
        let mut regions = Vec::with_capacity(levels.len());

        for (level, bytes) in (0..).zip(levels) {
            let size = level_of(size, level);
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
                    .buffer_offset(together.len() as u64)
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
            together.extend_from_slice(bytes);
            together.resize(together.len().next_multiple_of(16), 0);
        }

        let texture = Texture::new(&self.device, format, size, count, &self.landing)?;

        self.to_textures.push(ToATexture {
            from: self.staged(&together)?,
            into: Arc::clone(texture.sampled()),
            regions,
        });

        Ok(texture)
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

    fn build(&self, commands: &Commands) -> Result<(Vec<Built>, Vec<Buffer>)> {
        let raw = self.device.raw();
        let alignment = self.device.scratch_alignment();
        let geometries: Vec<_> = self
            .to_build
            .iter()
            .map(|asked| [asked.geometry()])
            .collect();
        let sizes: Vec<_> = self
            .to_build
            .iter()
            .zip(&geometries)
            .map(|(asked, geometry)| {
                sizes_of(&self.device, &asking(BOTTOM, geometry), asked.triangles)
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
                    asking(BOTTOM, &geometries[*index])
                        .dst_acceleration_structure(built[*index].raw())
                        .scratch_data(vk::DeviceOrHostAddressKHR { device_address: at }),
                );
                ranges.push([vk::AccelerationStructureBuildRangeInfoKHR::default()
                    .primitive_count(self.to_build[*index].triangles)]);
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

        Ok((built, vec![scratch]))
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

        self.landing.lands();
    }

    pub fn finish(self) -> Result<()> {
        let commands = Commands::begun(&self.device)?;

        self.copy(self.device.raw(), commands.buffer);

        if self.to_build.is_empty() {
            let landed = commands.submitted()?;

            self.device.wait_for(landed)?;
            self.show();

            return Ok(());
        }

        let (built, _scratch) = self.build(&commands)?;
        let sizes = Queried::of(&self.device, &commands, &built)?;
        let landed = commands.submitted()?;

        self.device.wait_for(landed)?;

        let (compacted, _) = self.compacted(&built, &sizes.read()?)?;

        for (asked, compacted) in self.to_build.iter().zip(compacted) {
            let into: &OnceLock<Built> = &asked.into;

            into.set(compacted).ok();
        }

        self.show();

        Ok(())
    }
}

pub struct Commands {
    pool: vk::CommandPool,
    pub buffer: vk::CommandBuffer,
    submitted: Option<Submission>,
    device: Arc<device::Shared>,
}

impl Commands {
    pub fn begun(device: &Arc<device::Shared>) -> Result<Self> {
        let raw = device.raw();
        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::TRANSIENT)
            .queue_family_index(device.main_family());

        let mut commands = Self {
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

    pub fn submitted(mut self) -> Result<Submission> {
        unsafe { self.device.raw().end_command_buffer(self.buffer) }
            .map_err(Op::RecordingCommands.failed())?;

        let submission = self.device.submit(self.buffer, &[], &[])?;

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
    use laurus_platform::Size;

    use super::level_of;

    #[test]
    fn each_level_is_half_the_last_and_never_less_than_a_pixel() {
        let size = Size {
            width: 12,
            height: 3,
        };
        let levels: Vec<_> = (0..5)
            .map(|level| level_of(size, level))
            .map(|size| (size.width, size.height))
            .collect();

        assert_eq!(levels, [(12, 3), (6, 1), (3, 1), (1, 1), (1, 1)]);
    }
}
