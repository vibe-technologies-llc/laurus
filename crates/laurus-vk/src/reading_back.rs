use ash::vk;

use crate::{
    error::{Memory, Result},
    load::Commands,
    memory::{Buffer, HeldFor, Image, WHOLE_COLOUR_IMAGE},
    queue::Submission,
};

pub struct Part {
    pub of: vk::ImageAspectFlags,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

const fn aligned(bytes: u64) -> u64 {
    bytes.next_multiple_of(8)
}

pub fn read_back(image: &Image, parts: &[Part], after: &[Submission]) -> Result<Vec<Vec<u8>>> {
    let device = image.device();
    let mut holds = 0;

    let copied: Vec<_> = parts
        .iter()
        .map(|part| {
            let at = holds;

            holds += aligned(part.bytes);

            vk::BufferImageCopy::default()
                .buffer_offset(at)
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: part.of,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D {
                    width: part.width,
                    height: part.height,
                    depth: 1,
                })
        })
        .collect();
    let into = Buffer::new(
        device,
        holds,
        vk::BufferUsageFlags::TRANSFER_DST,
        (Memory::ReadByTheHost, HeldFor::Staging),
    )?;

    let turned = |from, to| {
        [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ)
            .old_layout(from)
            .new_layout(to)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image.raw())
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
            image.raw(),
            copied_from,
            into.raw(),
            &copied,
        );
        raw.cmd_pipeline_barrier2(
            commands.buffer,
            &vk::DependencyInfo::default()
                .memory_barriers(&seen_by_the_host)
                .image_memory_barriers(&turned(copied_from, sampled)),
        );
    }

    device.wait_for(commands.submitted_after(after)?)?;

    let bytes = into.read()?;

    Ok(copied
        .iter()
        .zip(parts)
        .map(|(copy, part)| bytes[copy.buffer_offset as usize..][..part.bytes as usize].to_vec())
        .collect())
}
