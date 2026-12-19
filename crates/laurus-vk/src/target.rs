use std::sync::Arc;

use ash::vk;
use laurus_platform::Size;

use crate::{
    device::{self, Device},
    error::{Error, Memory, Op, Result},
    memory::{Buffer, Image, WHOLE_COLOUR_IMAGE},
    pipeline::{Canvas, Pipeline},
};

const BYTES_OF_A_PART: usize = size_of::<f32>();
const BYTES_OF_A_PIXEL: usize = 4 * BYTES_OF_A_PART;
const FORMAT: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
const ONLY_COLOUR_LAYER: vk::ImageSubresourceLayers = vk::ImageSubresourceLayers {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    mip_level: 0,
    base_array_layer: 0,
    layer_count: 1,
};

pub struct Target {
    done: vk::Fence,
    commands: vk::CommandBuffer,
    pool: vk::CommandPool,
    read: Buffer,
    image: Image,
    extent: vk::Extent2D,
    device: Arc<device::Shared>,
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
        let bytes = u64::from(extent.width) * u64::from(extent.height) * BYTES_OF_A_PIXEL as u64;

        let image = Image::new(
            device,
            FORMAT,
            extent,
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        )?;
        let read = Buffer::new(
            device,
            bytes,
            vk::BufferUsageFlags::TRANSFER_DST,
            Memory::SeenByTheHost,
        )?;

        let mut target = Self {
            done: vk::Fence::null(),
            commands: vk::CommandBuffer::null(),
            pool: vk::CommandPool::null(),
            read,
            image,
            extent,
            device: Arc::clone(device),
        };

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
            .image(self.image.raw())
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
            .image(self.image.raw())
            .subresource_range(WHOLE_COLOUR_IMAGE)];
        let drawn_into = [vk::RenderingAttachmentInfo::default()
            .image_view(self.image.view())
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
                self.image.raw(),
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                self.read.raw(),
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

        let read = self.read.read()?;
        let (pixels, _) = read.as_chunks::<BYTES_OF_A_PIXEL>();

        Ok(pixels
            .iter()
            .map(|pixel| {
                let (parts, _) = pixel.as_chunks::<BYTES_OF_A_PART>();

                [0, 1, 2, 3].map(|part| f32::from_ne_bytes(parts[part]))
            })
            .collect())
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        self.device.wait_until_idle().ok();

        let raw = self.device.raw();

        unsafe {
            raw.destroy_fence(self.done, None);
            raw.destroy_command_pool(self.pool, None);
        }
    }
}
