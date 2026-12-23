use std::{collections::BTreeSet, ffi::CStr};

use ash::vk::{self, Handle};

use super::{
    DESTROYS_AN_IMAGE, MAKES_AN_IMAGE, MOVES_IMAGES, first_moves, looks_after, once_cleared,
    recording_for,
};
use crate::{
    device::Device,
    instance::{Instance, Validation},
    queue::Lane,
};

const GPU: &str = "LAURUS_GPU";
const SKIPPED: &str = "skip";
const SIDE: u32 = 8;
const DIRT: u32 = u32::MAX;

fn image(raw: u64) -> vk::Image {
    vk::Image::from_raw(raw)
}

fn moved(of: vk::Image, from: vk::ImageLayout) -> vk::ImageMemoryBarrier<'static> {
    vk::ImageMemoryBarrier::default()
        .old_layout(from)
        .new_layout(vk::ImageLayout::GENERAL)
        .image(of)
        .subresource_range(whole(vk::ImageAspectFlags::COLOR))
}

const fn whole(aspect: vk::ImageAspectFlags) -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange {
        aspect_mask: aspect,
        base_mip_level: 0,
        level_count: vk::REMAINING_MIP_LEVELS,
        base_array_layer: 0,
        layer_count: 1,
    }
}

#[test]
fn an_image_the_upscaler_made_is_cleared_on_its_first_move_alone() {
    let made = image(7);
    let ours = image(9);

    let mut never_moved = BTreeSet::from([made]);

    let given = [
        moved(ours, vk::ImageLayout::UNDEFINED),
        moved(made, vk::ImageLayout::UNDEFINED),
    ];

    assert_eq!(first_moves(&given, &mut never_moved), [1]);
    assert!(never_moved.is_empty());
    assert!(first_moves(&given, &mut never_moved).is_empty());
}

#[test]
fn a_move_that_keeps_what_is_there_or_is_of_depth_is_never_cleared() {
    let kept = image(3);
    let deep = image(4);

    let mut never_moved = BTreeSet::from([kept, deep]);

    let given = [
        moved(kept, vk::ImageLayout::GENERAL),
        moved(deep, vk::ImageLayout::UNDEFINED)
            .subresource_range(whole(vk::ImageAspectFlags::DEPTH)),
    ];

    assert!(first_moves(&given, &mut never_moved).is_empty());
    assert_eq!(never_moved, BTreeSet::from([kept, deep]));
}

#[test]
fn a_cleared_image_is_moved_on_from_where_it_was_cleared_and_after_the_clear() {
    let given = [
        moved(image(1), vk::ImageLayout::UNDEFINED).src_access_mask(vk::AccessFlags::SHADER_READ),
        moved(image(2), vk::ImageLayout::UNDEFINED),
    ];

    let moved = once_cleared(&given, &[0]);

    assert_eq!(moved[0].old_layout, vk::ImageLayout::TRANSFER_DST_OPTIMAL);
    assert_eq!(
        moved[0].src_access_mask,
        vk::AccessFlags::SHADER_READ | vk::AccessFlags::TRANSFER_WRITE
    );
    assert_eq!(moved[0].new_layout, vk::ImageLayout::GENERAL);
    assert_eq!(moved[1].old_layout, vk::ImageLayout::UNDEFINED);
    assert_eq!(moved[1].src_access_mask, vk::AccessFlags::empty());
}

#[test]
fn a_second_move_of_a_cleared_image_in_the_same_call_waits_for_the_clear_too() {
    let made = image(5);

    let given = [
        moved(made, vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
        moved(made, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
    ];

    let moved = once_cleared(&given, &[0]);

    assert_eq!(
        moved[1].old_layout,
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
    );
    assert_eq!(
        moved[1].src_access_mask,
        vk::AccessFlags::COLOR_ATTACHMENT_WRITE | vk::AccessFlags::TRANSFER_WRITE
    );
}

struct Bench {
    device: Device,
    instance: Instance,
}

impl Bench {
    fn set_up() -> Option<Self> {
        if std::env::var(GPU).as_deref() == Ok(SKIPPED) {
            return None;
        }

        let instance = Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
            .expect("an instance");
        let device = Device::open(&instance).expect("a device");

        Some(Self { device, instance })
    }

    fn kind_of_memory(&self, fitting: u32, wanted: vk::MemoryPropertyFlags) -> u32 {
        let shared = self.device.shared();
        let offered = unsafe {
            shared
                .instance()
                .raw()
                .get_physical_device_memory_properties(shared.physical())
        };

        (0..offered.memory_type_count)
            .find(|kind| {
                fitting & (1 << kind) != 0
                    && offered.memory_types[*kind as usize]
                        .property_flags
                        .contains(wanted)
            })
            .expect("a kind of memory")
    }

    fn buffer(
        &self,
        bytes: u64,
        usage: vk::BufferUsageFlags,
        wanted: vk::MemoryPropertyFlags,
    ) -> (vk::Buffer, vk::DeviceMemory) {
        let raw = self.device.shared().raw();

        let buffer = unsafe {
            raw.create_buffer(
                &vk::BufferCreateInfo::default().size(bytes).usage(usage),
                None,
            )
        }
        .expect("a buffer");
        let needed = unsafe { raw.get_buffer_memory_requirements(buffer) };
        let memory = unsafe {
            raw.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(needed.size)
                    .memory_type_index(self.kind_of_memory(needed.memory_type_bits, wanted)),
                None,
            )
        }
        .expect("memory");

        unsafe { raw.bind_buffer_memory(buffer, memory, 0) }.expect("a bound buffer");

        (buffer, memory)
    }
}

fn resolved<T>(resolve: laurus_pe::GetProcAddr, device: vk::Device, name: &CStr) -> T {
    let address = unsafe { resolve(device.as_raw() as usize, name.as_ptr()) };

    assert_ne!(address, 0, "{name:?}");

    unsafe { std::mem::transmute_copy(&address) }
}

#[test]
fn an_image_the_upscaler_made_reads_as_nothing_once_moved_whatever_its_memory_held() {
    let Some(bench) = Bench::set_up() else {
        return;
    };

    let shared = bench.device.shared();
    let raw = shared.raw();
    let handle = raw.handle();
    let resolve = looks_after(shared);

    let make: vk::PFN_vkCreateImage = resolved(resolve, handle, MAKES_AN_IMAGE);
    let destroy: vk::PFN_vkDestroyImage = resolved(resolve, handle, DESTROYS_AN_IMAGE);
    let move_images: vk::PFN_vkCmdPipelineBarrier = resolved(resolve, handle, MOVES_IMAGES);

    let asked = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk::Format::R32_SFLOAT)
        .extent(vk::Extent3D {
            width: SIDE,
            height: SIDE,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .usage(
            vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
        );
    let mut made = vk::Image::null();

    assert_eq!(
        unsafe { make(handle, &asked, std::ptr::null(), &mut made) },
        vk::Result::SUCCESS
    );

    let needed = unsafe { raw.get_image_memory_requirements(made) };
    let (dirt, held) = bench.buffer(
        needed.size,
        vk::BufferUsageFlags::TRANSFER_DST,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
    );
    let bytes = u64::from(SIDE * SIDE) * 4;
    let (read, read_into) = bench.buffer(
        bytes,
        vk::BufferUsageFlags::TRANSFER_DST,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
    );

    unsafe { raw.bind_image_memory(made, held, 0) }.expect("a bound image");

    let family = shared.family_of(Lane::Frames);
    let pool = unsafe {
        raw.create_command_pool(
            &vk::CommandPoolCreateInfo::default().queue_family_index(family),
            None,
        )
    }
    .expect("a pool");
    let commands = unsafe {
        raw.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(pool)
                .command_buffer_count(1),
        )
    }
    .expect("commands")[0];
    let written = [vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
        .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::TRANSFER_READ)];
    let first = [moved(made, vk::ImageLayout::UNDEFINED)
        .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE)];
    let copied = [vk::BufferImageCopy::default()
        .image_subresource(vk::ImageSubresourceLayers {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            mip_level: 0,
            base_array_layer: 0,
            layer_count: 1,
        })
        .image_extent(asked.extent)];

    unsafe {
        raw.begin_command_buffer(commands, &vk::CommandBufferBeginInfo::default())
            .expect("begun commands");
        raw.cmd_fill_buffer(commands, dirt, 0, vk::WHOLE_SIZE, DIRT);
        raw.cmd_pipeline_barrier(
            commands,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::TRANSFER | vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::DependencyFlags::empty(),
            &written,
            &[],
            &[],
        );

        let _recording = recording_for(handle);

        move_images(
            commands,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::DependencyFlags::empty(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            1,
            first.as_ptr(),
        );
        raw.cmd_pipeline_barrier(
            commands,
            vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ)],
            &[],
            &[],
        );
        raw.cmd_copy_image_to_buffer(commands, made, vk::ImageLayout::GENERAL, read, &copied);
        raw.end_command_buffer(commands).expect("ended commands");
    }

    let submitted = shared
        .submit(Lane::Frames, commands, &[], &[])
        .expect("a submission");

    shared.wait_for(submitted).expect("a landed submission");

    let mapped = unsafe { raw.map_memory(read_into, 0, bytes, vk::MemoryMapFlags::empty()) }
        .expect("mapped memory");
    let texels = unsafe { std::slice::from_raw_parts(mapped.cast::<u32>(), bytes as usize / 4) };
    let left = texels.iter().filter(|texel| **texel != 0).count();

    unsafe {
        raw.unmap_memory(read_into);
        raw.destroy_command_pool(pool, None);
        destroy(handle, made, std::ptr::null());
        raw.destroy_buffer(dirt, None);
        raw.destroy_buffer(read, None);
        raw.free_memory(held, None);
        raw.free_memory(read_into, None);
    }

    assert_eq!(left, 0, "of {} texels", texels.len());
    assert_eq!(
        bench.instance.complaints().heard,
        0,
        "{:?}",
        bench.instance.complaints().kept
    );
}
