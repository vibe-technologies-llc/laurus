use std::{slice, sync::Arc};

use ash::vk;
use laurus_platform::Size;

use crate::{
    device::{self, Device},
    error::{Error, Memory, Op, Result},
    pipeline::{Canvas, Pipeline},
};

const BYTES_A_PIXEL: u64 = 16;
const FORMAT: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
const WHOLE_COLOUR_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};
const ONLY_COLOUR_LAYER: vk::ImageSubresourceLayers = vk::ImageSubresourceLayers {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    mip_level: 0,
    base_array_layer: 0,
    layer_count: 1,
};

pub struct Target {
    image: vk::Image,
    held: vk::DeviceMemory,
    view: vk::ImageView,
    read: vk::Buffer,
    read_from: vk::DeviceMemory,
    pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    done: vk::Fence,
    extent: vk::Extent2D,
    device: Arc<device::Shared>,
}

fn kind_of(
    offered: &vk::PhysicalDeviceMemoryProperties,
    fitting: u32,
    wanted: vk::MemoryPropertyFlags,
) -> Option<u32> {
    (0..offered.memory_type_count).find(|index| {
        let fits = fitting & (1 << index) != 0;

        fits && offered.memory_types[*index as usize]
            .property_flags
            .contains(wanted)
    })
}

impl Target {
    pub fn new(device: &Device, size: Size) -> Result<Self> {
        if size.width == 0 || size.height == 0 {
            return Err(Error::EmptyTarget {
                width: size.width,
                height: size.height,
            });
        }

        let device = device.shared();
        let raw = device.raw();
        let extent = vk::Extent2D {
            width: size.width,
            height: size.height,
        };

        let mut target = Self {
            image: vk::Image::null(),
            held: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
            read: vk::Buffer::null(),
            read_from: vk::DeviceMemory::null(),
            pool: vk::CommandPool::null(),
            commands: vk::CommandBuffer::null(),
            done: vk::Fence::null(),
            extent,
            device: Arc::clone(device),
        };

        let pictured = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(FORMAT)
            .extent(extent.into())
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);

        target.image =
            unsafe { raw.create_image(&pictured, None) }.map_err(Op::CreatingAnImage.failed())?;
        target.held = target.memory_for(
            unsafe { raw.get_image_memory_requirements(target.image) },
            Memory::OnTheDevice,
        )?;

        unsafe { raw.bind_image_memory(target.image, target.held, 0) }
            .map_err(Op::BindingMemory.failed())?;

        let viewed = vk::ImageViewCreateInfo::default()
            .image(target.image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(FORMAT)
            .subresource_range(WHOLE_COLOUR_IMAGE);

        target.view = unsafe { raw.create_image_view(&viewed, None) }
            .map_err(Op::CreatingAnImageView.failed())?;

        let buffered = vk::BufferCreateInfo::default()
            .size(target.bytes())
            .usage(vk::BufferUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        target.read =
            unsafe { raw.create_buffer(&buffered, None) }.map_err(Op::CreatingABuffer.failed())?;
        target.read_from = target.memory_for(
            unsafe { raw.get_buffer_memory_requirements(target.read) },
            Memory::SeenByTheHost,
        )?;

        unsafe { raw.bind_buffer_memory(target.read, target.read_from, 0) }
            .map_err(Op::BindingMemory.failed())?;

        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(device.main_family());

        target.pool = unsafe { raw.create_command_pool(&pooled, None) }
            .map_err(Op::CreatingACommandPool.failed())?;

        let allocated = vk::CommandBufferAllocateInfo::default()
            .command_pool(target.pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);

        target.commands = unsafe { raw.allocate_command_buffers(&allocated) }
            .map_err(Op::AllocatingCommandBuffers.failed())?
            .into_iter()
            .next()
            .unwrap_or_default();
        target.done = unsafe { raw.create_fence(&vk::FenceCreateInfo::default(), None) }
            .map_err(Op::CreatingAFence.failed())?;

        Ok(target)
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::of(FORMAT, &self.device)
    }

    pub const fn size(&self) -> Size {
        Size {
            width: self.extent.width,
            height: self.extent.height,
        }
    }

    const fn bytes(&self) -> u64 {
        self.extent.width as u64 * self.extent.height as u64 * BYTES_A_PIXEL
    }

    fn memory_for(
        &self,
        needed: vk::MemoryRequirements,
        wanted: Memory,
    ) -> Result<vk::DeviceMemory> {
        let offered = unsafe {
            self.device
                .instance()
                .raw()
                .get_physical_device_memory_properties(self.device.physical())
        };
        let kind = kind_of(&offered, needed.memory_type_bits, wanted.in_vulkan())
            .ok_or(Error::NoMemoryOfTheKind { wanted })?;
        let allocated = vk::MemoryAllocateInfo::default()
            .allocation_size(needed.size)
            .memory_type_index(kind);

        unsafe { self.device.raw().allocate_memory(&allocated, None) }
            .map_err(Op::AllocatingMemory.failed())
    }

    pub fn fill(&mut self, pipeline: &Pipeline, pushed: &[u8]) -> Result<Vec<[f32; 4]>> {
        pipeline.drawn_through(FORMAT, pushed)?;

        let raw = self.device.raw();
        let to_be_drawn_into = [vk::ImageMemoryBarrier2::default()
            .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(WHOLE_COLOUR_IMAGE)];
        let to_be_read = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COPY)
            .dst_access_mask(vk::AccessFlags2::TRANSFER_READ)
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(self.image)
            .subresource_range(WHOLE_COLOUR_IMAGE)];
        let drawn_into = [vk::RenderingAttachmentInfo::default()
            .image_view(self.view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::DONT_CARE)
            .store_op(vk::AttachmentStoreOp::STORE)];
        let rendered = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: self.extent,
            })
            .layer_count(1)
            .color_attachments(&drawn_into);
        let copied = [vk::BufferImageCopy::default()
            .image_subresource(ONLY_COLOUR_LAYER)
            .image_extent(self.extent.into())];
        let begun = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        unsafe {
            raw.reset_command_buffer(self.commands, vk::CommandBufferResetFlags::empty())
                .and_then(|()| raw.begin_command_buffer(self.commands, &begun))
                .map_err(Op::RecordingCommands.failed())?;

            raw.cmd_pipeline_barrier2(
                self.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_drawn_into),
            );
            raw.cmd_begin_rendering(self.commands, &rendered);
        }

        pipeline.fill(self.commands, self.extent, pushed);

        unsafe {
            raw.cmd_end_rendering(self.commands);
            raw.cmd_pipeline_barrier2(
                self.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_read),
            );
            raw.cmd_copy_image_to_buffer(
                self.commands,
                self.image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.read,
                &copied,
            );

            raw.end_command_buffer(self.commands)
                .map_err(Op::RecordingCommands.failed())?;
        }

        let run = [vk::CommandBufferSubmitInfo::default().command_buffer(self.commands)];
        let submitted = [vk::SubmitInfo2::default().command_buffer_infos(&run)];

        self.device.with_the_main_queue(|queue| {
            unsafe {
                raw.reset_fences(&[self.done])
                    .and_then(|()| raw.queue_submit2(queue, &submitted, self.done))
            }
            .map_err(Op::Submitting.failed())
        })?;

        unsafe { raw.wait_for_fences(&[self.done], true, u64::MAX) }
            .map_err(Op::WaitingForAFrame.failed())?;

        self.read_back()
    }

    fn read_back(&self) -> Result<Vec<[f32; 4]>> {
        let raw = self.device.raw();
        let count = self.extent.width as usize * self.extent.height as usize;

        let mapped = unsafe {
            raw.map_memory(
                self.read_from,
                0,
                vk::WHOLE_SIZE,
                vk::MemoryMapFlags::empty(),
            )
        }
        .map_err(Op::MappingMemory.failed())?;
        let pixels = unsafe { slice::from_raw_parts(mapped.cast::<[f32; 4]>(), count) }.to_vec();

        unsafe { raw.unmap_memory(self.read_from) };

        Ok(pixels)
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        self.device.wait_until_idle().ok();

        let raw = self.device.raw();

        unsafe {
            raw.destroy_fence(self.done, None);
            raw.destroy_command_pool(self.pool, None);
            raw.destroy_buffer(self.read, None);
            raw.free_memory(self.read_from, None);
            raw.destroy_image_view(self.view, None);
            raw.destroy_image(self.image, None);
            raw.free_memory(self.held, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use ash::vk;

    use super::kind_of;

    fn offering(kinds: &[vk::MemoryPropertyFlags]) -> vk::PhysicalDeviceMemoryProperties {
        let mut offered = vk::PhysicalDeviceMemoryProperties {
            memory_type_count: kinds.len() as u32,
            ..Default::default()
        };

        for (slot, kind) in offered.memory_types.iter_mut().zip(kinds) {
            slot.property_flags = *kind;
        }

        offered
    }

    #[test]
    fn memory_is_taken_from_the_first_kind_that_fits_and_has_what_is_wanted() {
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let offered = offering(&[
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
            host,
            host | vk::MemoryPropertyFlags::HOST_CACHED,
        ]);

        assert_eq!(kind_of(&offered, 0b111, host), Some(1));
        assert_eq!(kind_of(&offered, 0b101, host), Some(2));
        assert_eq!(
            kind_of(&offered, 0b111, vk::MemoryPropertyFlags::DEVICE_LOCAL),
            Some(0)
        );
    }

    #[test]
    fn no_kind_is_taken_that_does_not_fit_or_lacks_what_is_wanted() {
        let offered = offering(&[vk::MemoryPropertyFlags::DEVICE_LOCAL]);

        assert_eq!(
            kind_of(&offered, 0b10, vk::MemoryPropertyFlags::DEVICE_LOCAL),
            None
        );
        assert_eq!(
            kind_of(&offered, 0b1, vk::MemoryPropertyFlags::HOST_VISIBLE),
            None
        );
    }
}
