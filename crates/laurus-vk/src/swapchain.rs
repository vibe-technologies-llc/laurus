use std::{mem, sync::Arc, time::Duration};

use ash::{khr, vk};
use laurus_platform::Size;

use crate::{
    device::{self, Device},
    error::{Error, Op, Result},
    pipeline::{Canvas, Pipeline},
    surface::{self, Surface},
};

const FORMATS_WANTED: [vk::Format; 4] = [
    vk::Format::A2B10G10R10_UNORM_PACK32,
    vk::Format::A2R10G10B10_UNORM_PACK32,
    vk::Format::B8G8R8A8_UNORM,
    vk::Format::R8G8B8A8_UNORM,
];
const COLOUR_SPACES_WANTED: [vk::ColorSpaceKHR; 2] = [
    vk::ColorSpaceKHR::PASS_THROUGH_EXT,
    vk::ColorSpaceKHR::SRGB_NONLINEAR,
];
const IMAGES_WANTED: u32 = 3;
const NOTHING_DRAWN: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const NO_LIMIT: u32 = 0;
const THE_SWAPCHAIN_DECIDES: u32 = u32::MAX;
const ALPHA_IN_ORDER_OF_PREFERENCE: [vk::CompositeAlphaFlagsKHR; 4] = [
    vk::CompositeAlphaFlagsKHR::OPAQUE,
    vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
    vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
    vk::CompositeAlphaFlagsKHR::INHERIT,
];
const WHOLE_COLOUR_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

fn preferred(offered: &[vk::SurfaceFormatKHR]) -> Option<vk::SurfaceFormatKHR> {
    COLOUR_SPACES_WANTED.into_iter().find_map(|described| {
        FORMATS_WANTED.into_iter().find_map(|wanted| {
            offered
                .iter()
                .copied()
                .find(|pair| pair.format == wanted && pair.color_space == described)
        })
    })
}

fn image_count(least: u32, most: u32) -> u32 {
    let wanted = IMAGES_WANTED.max(least.saturating_add(1));

    if most == NO_LIMIT {
        wanted
    } else {
        wanted.min(most)
    }
}

fn extent_for(size: Size, limits: &vk::SurfaceCapabilitiesKHR) -> vk::Extent2D {
    if limits.current_extent.width != THE_SWAPCHAIN_DECIDES {
        return limits.current_extent;
    }

    vk::Extent2D {
        width: size
            .width
            .max(limits.min_image_extent.width)
            .min(limits.max_image_extent.width),
        height: size
            .height
            .max(limits.min_image_extent.height)
            .min(limits.max_image_extent.height),
    }
}

struct Image {
    raw: vk::Image,
    commands: vk::CommandBuffer,
    view: vk::ImageView,
    acquired: vk::Semaphore,
    drawn: vk::Semaphore,
    done: vk::Fence,
}

pub struct Swapchain {
    raw: vk::SwapchainKHR,
    extent: vk::Extent2D,
    described: vk::ColorSpaceKHR,
    format: vk::Format,
    images: Vec<Image>,
    spare: vk::Semaphore,
    pool: vk::CommandPool,
    calls: khr::swapchain::Device,
    surface: Arc<surface::Shared>,
    device: Arc<device::Shared>,
}

#[must_use]
pub enum Acquired<'a> {
    Frame(Frame<'a>),
    NotReady,
    OutOfDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presented {
    Shown,
    Stale,
}

#[must_use]
pub struct Frame<'a> {
    swapchain: &'a mut Swapchain,
    index: u32,
    stale: bool,
}

impl Swapchain {
    pub fn new(device: &Device, surface: &Surface, size: Size) -> Result<Self> {
        let device = device.shared();
        let surface = surface.shared();

        if !Arc::ptr_eq(device.instance(), surface.instance()) {
            return Err(Error::OfAnotherInstance);
        }

        if !surface.is_presented_to_by(device.physical(), device.main_family())? {
            return Err(Error::DeviceCannotPresentHere);
        }

        let mut swapchain = Self {
            raw: vk::SwapchainKHR::null(),
            extent: vk::Extent2D::default(),
            described: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            format: vk::Format::UNDEFINED,
            images: Vec::new(),
            spare: vk::Semaphore::null(),
            pool: vk::CommandPool::null(),
            calls: khr::swapchain::Device::new(device.instance().raw(), device.raw()),
            surface: Arc::clone(surface),
            device: Arc::clone(device),
        };
        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(device.main_family());

        swapchain.pool = unsafe { device.raw().create_command_pool(&pooled, None) }
            .map_err(Op::CreatingACommandPool.failed())?;
        swapchain.spare = swapchain.semaphore()?;
        swapchain.rebuild(size)?;

        Ok(swapchain)
    }

    pub const fn size(&self) -> Size {
        Size {
            width: self.extent.width,
            height: self.extent.height,
        }
    }

    pub fn passes_pixels_through(&self) -> bool {
        self.described == vk::ColorSpaceKHR::PASS_THROUGH_EXT
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::of(self.format, &self.device)
    }

    pub fn resize(&mut self, size: Size) -> Result<()> {
        self.rebuild(size)
    }

    pub fn acquire(&mut self, wait: Duration) -> Result<Acquired<'_>> {
        let nanoseconds = u64::try_from(wait.as_nanos()).unwrap_or(u64::MAX);
        let acquired = unsafe {
            self.calls
                .acquire_next_image(self.raw, nanoseconds, self.spare, vk::Fence::null())
        };

        match acquired {
            Ok((index, stale)) => {
                let image = self.images.get_mut(index as usize).ok_or(Error::Vulkan {
                    op: Op::AcquiringAnImage,
                    source: vk::Result::ERROR_UNKNOWN,
                })?;

                mem::swap(&mut self.spare, &mut image.acquired);

                Ok(Acquired::Frame(Frame {
                    swapchain: self,
                    index,
                    stale,
                }))
            }

            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => Ok(Acquired::NotReady),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(Acquired::OutOfDate),
            Err(source) => Err(Error::Vulkan {
                op: Op::AcquiringAnImage,
                source,
            }),
        }
    }

    fn semaphore(&self) -> Result<vk::Semaphore> {
        unsafe {
            self.device
                .raw()
                .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
        }
        .map_err(Op::CreatingASemaphore.failed())
    }

    fn discard_images(&mut self) {
        let raw = self.device.raw();
        let commands: Vec<_> = self.images.iter().map(|image| image.commands).collect();

        for image in self.images.drain(..) {
            unsafe {
                raw.destroy_image_view(image.view, None);
                raw.destroy_semaphore(image.acquired, None);
                raw.destroy_semaphore(image.drawn, None);
                raw.destroy_fence(image.done, None);
            }
        }

        if !commands.is_empty() {
            unsafe { raw.free_command_buffers(self.pool, &commands) };
        }
    }

    fn rebuild(&mut self, size: Size) -> Result<()> {
        self.device.wait_until_idle()?;
        self.discard_images();

        let physical = self.device.physical();
        let limits = self.surface.limits(physical)?;
        let format =
            preferred(&self.surface.formats(physical)?).ok_or(Error::NoPresentableFormat)?;
        let extent = extent_for(size, &limits);

        if extent.width == 0 || extent.height == 0 {
            return Err(Error::EmptySwapchain {
                width: extent.width,
                height: extent.height,
            });
        }

        let alpha = ALPHA_IN_ORDER_OF_PREFERENCE
            .into_iter()
            .find(|alpha| limits.supported_composite_alpha.contains(*alpha))
            .unwrap_or(vk::CompositeAlphaFlagsKHR::OPAQUE);
        let asked = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface.raw())
            .min_image_count(image_count(limits.min_image_count, limits.max_image_count))
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(limits.current_transform)
            .composite_alpha(alpha)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(self.raw);

        let created = unsafe { self.calls.create_swapchain(&asked, None) };
        let replaced = mem::replace(&mut self.raw, vk::SwapchainKHR::null());

        unsafe { self.calls.destroy_swapchain(replaced, None) };

        self.raw = created.map_err(Op::CreatingTheSwapchain.failed())?;
        self.extent = extent;
        self.described = format.color_space;
        self.format = format.format;

        let raw = self.device.raw();
        let images = unsafe { self.calls.get_swapchain_images(self.raw) }
            .map_err(Op::ListingTheSwapchainImages.failed())?;
        let allocated = vk::CommandBufferAllocateInfo::default()
            .command_pool(self.pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(u32::try_from(images.len()).unwrap_or(u32::MAX));

        let commands = unsafe { raw.allocate_command_buffers(&allocated) }
            .map_err(Op::AllocatingCommandBuffers.failed())?;

        self.images = images
            .into_iter()
            .zip(commands)
            .map(|(raw, commands)| Image {
                raw,
                commands,
                view: vk::ImageView::null(),
                acquired: vk::Semaphore::null(),
                drawn: vk::Semaphore::null(),
                done: vk::Fence::null(),
            })
            .collect();

        for index in 0..self.images.len() {
            let viewed = vk::ImageViewCreateInfo::default()
                .image(self.images[index].raw)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format.format)
                .subresource_range(WHOLE_COLOUR_IMAGE);
            let signalled = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);

            self.images[index].view = unsafe { raw.create_image_view(&viewed, None) }
                .map_err(Op::CreatingAnImageView.failed())?;
            self.images[index].acquired = self.semaphore()?;
            self.images[index].drawn = self.semaphore()?;
            self.images[index].done = unsafe { raw.create_fence(&signalled, None) }
                .map_err(Op::CreatingAFence.failed())?;
        }

        Ok(())
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        self.device.wait_until_idle().ok();
        self.discard_images();

        unsafe {
            self.device.raw().destroy_semaphore(self.spare, None);
            self.device.raw().destroy_command_pool(self.pool, None);
            self.calls.destroy_swapchain(self.raw, None);
        }
    }
}

impl Frame<'_> {
    pub fn clear(self, encoded: [f32; 4]) -> Result<Presented> {
        let cleared = vk::ClearValue {
            color: vk::ClearColorValue { float32: encoded },
        };

        self.drawn(vk::AttachmentLoadOp::CLEAR, cleared, |_, _| {})
    }

    pub fn fill(self, pipeline: &Pipeline, pushed: &[u8]) -> Result<Presented> {
        if let Err(unfit) = pipeline.drawn_through(self.swapchain.format, pushed) {
            self.clear(NOTHING_DRAWN)?;

            return Err(unfit);
        }

        self.drawn(
            vk::AttachmentLoadOp::DONT_CARE,
            vk::ClearValue::default(),
            |commands, extent| pipeline.fill(commands, extent, pushed),
        )
    }

    fn drawn(
        self,
        before: vk::AttachmentLoadOp,
        cleared_to: vk::ClearValue,
        draw: impl FnOnce(vk::CommandBuffer, vk::Extent2D),
    ) -> Result<Presented> {
        let Swapchain {
            raw: swapchain,
            extent,
            images,
            calls,
            device,
            ..
        } = &*self.swapchain;
        let image = &images[self.index as usize];
        let raw = device.raw();

        let to_be_drawn_into = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image.raw)
            .subresource_range(WHOLE_COLOUR_IMAGE)];
        let to_be_presented = [vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image.raw)
            .subresource_range(WHOLE_COLOUR_IMAGE)];
        let cleared = [vk::RenderingAttachmentInfo::default()
            .image_view(image.view)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(before)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(cleared_to)];
        let rendered = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: *extent,
            })
            .layer_count(1)
            .color_attachments(&cleared);
        let begun = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        unsafe { raw.wait_for_fences(&[image.done], true, u64::MAX) }
            .map_err(Op::WaitingForAFrame.failed())?;

        unsafe {
            raw.reset_command_buffer(image.commands, vk::CommandBufferResetFlags::empty())
                .and_then(|()| raw.begin_command_buffer(image.commands, &begun))
                .map_err(Op::RecordingCommands.failed())?;

            raw.cmd_pipeline_barrier2(
                image.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_drawn_into),
            );
            raw.cmd_begin_rendering(image.commands, &rendered);
        }

        draw(image.commands, *extent);

        unsafe {
            raw.cmd_end_rendering(image.commands);
            raw.cmd_pipeline_barrier2(
                image.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_presented),
            );

            raw.end_command_buffer(image.commands)
                .map_err(Op::RecordingCommands.failed())?;
        }

        let waited_for = [vk::SemaphoreSubmitInfo::default()
            .semaphore(image.acquired)
            .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
        let run = [vk::CommandBufferSubmitInfo::default().command_buffer(image.commands)];
        let signalled = [vk::SemaphoreSubmitInfo::default()
            .semaphore(image.drawn)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];

        let submitted = [vk::SubmitInfo2::default()
            .wait_semaphore_infos(&waited_for)
            .command_buffer_infos(&run)
            .signal_semaphore_infos(&signalled)];

        let drawn = [image.drawn];
        let swapchains = [*swapchain];
        let indices = [self.index];

        let shown = vk::PresentInfoKHR::default()
            .wait_semaphores(&drawn)
            .swapchains(&swapchains)
            .image_indices(&indices);

        let presented = device.with_the_main_queue(|queue| {
            unsafe {
                raw.reset_fences(&[image.done])
                    .and_then(|()| raw.queue_submit2(queue, &submitted, image.done))
            }
            .map_err(Op::Submitting.failed())?;

            Ok(unsafe { calls.queue_present(queue, &shown) })
        })?;

        match presented {
            Ok(stale) if stale || self.stale => Ok(Presented::Stale),
            Ok(_) => Ok(Presented::Shown),
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(Presented::Stale),
            Err(source) => Err(Error::Vulkan {
                op: Op::Presenting,
                source,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use ash::vk;
    use laurus_platform::Size;

    use super::{extent_for, image_count, preferred};

    const fn pair(format: vk::Format, color_space: vk::ColorSpaceKHR) -> vk::SurfaceFormatKHR {
        vk::SurfaceFormatKHR {
            format,
            color_space,
        }
    }

    fn limits(current: u32, least: u32, most: u32) -> vk::SurfaceCapabilitiesKHR {
        vk::SurfaceCapabilitiesKHR {
            current_extent: vk::Extent2D {
                width: current,
                height: current,
            },
            min_image_extent: vk::Extent2D {
                width: least,
                height: least,
            },
            max_image_extent: vk::Extent2D {
                width: most,
                height: most,
            },
            ..Default::default()
        }
    }

    #[test]
    fn ten_bits_are_chosen_over_eight_whatever_the_order_offered() {
        let offered = [
            pair(
                vk::Format::B8G8R8A8_UNORM,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
            pair(
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
            pair(
                vk::Format::R8G8B8A8_UNORM,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
        ];

        assert_eq!(
            preferred(&offered).map(|pair| pair.format),
            Some(vk::Format::A2B10G10R10_UNORM_PACK32)
        );
    }

    #[test]
    fn a_format_is_never_taken_in_a_colour_space_the_driver_would_describe() {
        let offered = [
            pair(
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::HDR10_ST2084_EXT,
            ),
            pair(
                vk::Format::R16G16B16A16_SFLOAT,
                vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT,
            ),
            pair(
                vk::Format::B8G8R8A8_UNORM,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
        ];

        assert_eq!(preferred(&offered), Some(offered[2]));
        assert_eq!(preferred(&offered[..2]), None);
    }

    #[test]
    fn pixels_are_passed_through_undescribed_wherever_that_is_offered() {
        let offered = [
            pair(
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
            pair(
                vk::Format::B8G8R8A8_UNORM,
                vk::ColorSpaceKHR::PASS_THROUGH_EXT,
            ),
            pair(
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::PASS_THROUGH_EXT,
            ),
        ];

        assert_eq!(preferred(&offered), Some(offered[2]));
        assert_eq!(preferred(&offered[..2]), Some(offered[1]));
        assert_eq!(preferred(&offered[..1]), Some(offered[0]));
    }

    #[test]
    fn a_format_the_hardware_would_encode_itself_is_not_taken() {
        let offered = [pair(
            vk::Format::B8G8R8A8_SRGB,
            vk::ColorSpaceKHR::SRGB_NONLINEAR,
        )];

        assert_eq!(preferred(&offered), None);
    }

    #[test]
    fn one_image_more_than_the_least_is_asked_for_and_never_fewer_than_three() {
        assert_eq!(image_count(1, 0), 3);
        assert_eq!(image_count(2, 0), 3);
        assert_eq!(image_count(3, 0), 4);
        assert_eq!(image_count(4, 8), 5);
    }

    #[test]
    fn the_image_count_stays_within_the_most_the_surface_allows() {
        assert_eq!(image_count(2, 2), 2);
        assert_eq!(image_count(3, 3), 3);
        assert_eq!(image_count(u32::MAX, 0), u32::MAX);
    }

    #[test]
    fn a_surface_with_a_size_of_its_own_keeps_it() {
        let asked = Size {
            width: 800,
            height: 600,
        };

        assert_eq!(extent_for(asked, &limits(1024, 1, 4096)).width, 1024);
    }

    #[test]
    fn a_surface_that_follows_the_swapchain_takes_the_size_asked_within_its_limits() {
        let follows = limits(u32::MAX, 16, 4096);
        let fits = extent_for(
            Size {
                width: 1200,
                height: 900,
            },
            &follows,
        );
        let too_large = extent_for(
            Size {
                width: 10_000,
                height: 4,
            },
            &follows,
        );

        assert_eq!((fits.width, fits.height), (1200, 900));
        assert_eq!((too_large.width, too_large.height), (4096, 16));
    }
}
