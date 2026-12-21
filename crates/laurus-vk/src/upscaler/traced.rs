use ash::vk;

use crate::{
    memory::WHOLE_COLOUR_IMAGE,
    upscaled::{Handed, Takes},
};

const ITS_ONE_LAYER: vk::ImageSubresourceLayers = vk::ImageSubresourceLayers {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    mip_level: 0,
    base_array_layer: 0,
    layer_count: 1,
};

type Done = (vk::PipelineStageFlags2, vk::AccessFlags2);

const HANDED_TO_A_SHADER: Done = (
    vk::PipelineStageFlags2::COMPUTE_SHADER,
    vk::AccessFlags2::from_raw(
        vk::AccessFlags2::SHADER_STORAGE_WRITE.as_raw()
            | vk::AccessFlags2::SHADER_STORAGE_READ.as_raw()
            | vk::AccessFlags2::SHADER_SAMPLED_READ.as_raw(),
    ),
);
const READ_BY_A_BLIT: Done = (
    vk::PipelineStageFlags2::BLIT,
    vk::AccessFlags2::TRANSFER_READ,
);
const WRITTEN_BY_A_BLIT: Done = (
    vk::PipelineStageFlags2::BLIT,
    vk::AccessFlags2::TRANSFER_WRITE,
);

fn moved(
    image: vk::Image,
    (from, to): (Done, Done),
    (old, new): (vk::ImageLayout, vk::ImageLayout),
) -> vk::ImageMemoryBarrier2<'static> {
    vk::ImageMemoryBarrier2::default()
        .src_stage_mask(from.0)
        .src_access_mask(from.1)
        .dst_stage_mask(to.0)
        .dst_access_mask(to.1)
        .old_layout(old)
        .new_layout(new)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(image)
        .subresource_range(WHOLE_COLOUR_IMAGE)
}

pub fn shown_as_it_was_traced(
    device: &ash::Device,
    commands: vk::CommandBuffer,
    handed: &Handed,
    takes: Takes,
) {
    let handed_in = match takes {
        Takes::InGeneral => vk::ImageLayout::GENERAL,
        Takes::ToBeSampled => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    };
    let (light, output) = (handed.light.image, handed.output.image);
    let (from, into) = (
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        vk::ImageLayout::GENERAL,
    );
    let corner = |across: u32, down: u32| vk::Offset3D {
        x: across.cast_signed(),
        y: down.cast_signed(),
        z: 1,
    };

    let before = [
        moved(
            light,
            (HANDED_TO_A_SHADER, READ_BY_A_BLIT),
            (handed_in, from),
        ),
        moved(
            output,
            (HANDED_TO_A_SHADER, WRITTEN_BY_A_BLIT),
            (into, into),
        ),
    ];
    let after = [
        moved(
            light,
            (READ_BY_A_BLIT, HANDED_TO_A_SHADER),
            (from, handed_in),
        ),
        moved(
            output,
            (WRITTEN_BY_A_BLIT, HANDED_TO_A_SHADER),
            (into, into),
        ),
    ];
    let spread = [vk::ImageBlit::default()
        .src_subresource(ITS_ONE_LAYER)
        .src_offsets([
            vk::Offset3D::default(),
            corner(handed.rendered.width, handed.rendered.height),
        ])
        .dst_subresource(ITS_ONE_LAYER)
        .dst_offsets([
            vk::Offset3D::default(),
            corner(handed.shown.width, handed.shown.height),
        ])];

    unsafe {
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().image_memory_barriers(&before),
        );
        device.cmd_blit_image(
            commands,
            light,
            from,
            output,
            into,
            &spread,
            vk::Filter::LINEAR,
        );
        device.cmd_pipeline_barrier2(
            commands,
            &vk::DependencyInfo::default().image_memory_barriers(&after),
        );
    }
}
