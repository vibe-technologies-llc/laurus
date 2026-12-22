use std::{mem, sync::Arc, time::Duration};

use ash::{khr, vk};
use laurus_platform::Size;

use crate::{
    device::{self, Device},
    error::{Error, Op, Result},
    latency::{Latency, MADE_TO_BE_WAITED_FOR_SECOND, Marks, PresentIdsSecond, PresentWait, Step},
    memory::WHOLE_COLOUR_IMAGE,
    pipeline::Canvas,
    queue::{Lane, Submission},
    retired::{Presenting, Retired},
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
const PAST_ONE: vk::SurfaceFormatKHR = vk::SurfaceFormatKHR {
    format: vk::Format::R16G16B16A16_SFLOAT,
    color_space: vk::ColorSpaceKHR::PASS_THROUGH_EXT,
};
const IMAGES_WANTED: u32 = 3;
const LONGEST_WAIT_FOR_A_PRESENT: Duration = Duration::from_millis(100);
const LONGEST_SLEEP_BEFORE_INPUT: Duration = Duration::from_millis(100);
pub const NOTHING_DRAWN: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const NO_LIMIT: u32 = 0;
const THE_SWAPCHAIN_DECIDES: u32 = u32::MAX;
const ALPHA_IN_ORDER_OF_PREFERENCE: [vk::CompositeAlphaFlagsKHR; 4] = [
    vk::CompositeAlphaFlagsKHR::OPAQUE,
    vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
    vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
    vk::CompositeAlphaFlagsKHR::INHERIT,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Carries {
    #[default]
    UpToOne,
    PastOne,
}

impl Carries {
    fn of(pair: vk::SurfaceFormatKHR) -> Self {
        if pair == PAST_ONE {
            Self::PastOne
        } else {
            Self::UpToOne
        }
    }
}

fn bits_of_a_channel_in(format: vk::Format) -> Option<u32> {
    match format {
        vk::Format::A2B10G10R10_UNORM_PACK32 | vk::Format::A2R10G10B10_UNORM_PACK32 => Some(10),
        vk::Format::B8G8R8A8_UNORM | vk::Format::R8G8B8A8_UNORM => Some(8),
        _ => None,
    }
}

fn preferred(offered: &[vk::SurfaceFormatKHR], carries: Carries) -> Option<vk::SurfaceFormatKHR> {
    let past_one = (carries == Carries::PastOne && offered.contains(&PAST_ONE)).then_some(PAST_ONE);

    past_one.or_else(|| {
        COLOUR_SPACES_WANTED.into_iter().find_map(|described| {
            FORMATS_WANTED.into_iter().find_map(|wanted| {
                offered
                    .iter()
                    .copied()
                    .find(|pair| pair.format == wanted && pair.color_space == described)
            })
        })
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presents {
    #[default]
    InTurn,
    TheNewest,
    AtOnce,
}

impl Presents {
    const fn mode(self) -> vk::PresentModeKHR {
        match self {
            Self::InTurn => vk::PresentModeKHR::FIFO,
            Self::TheNewest => vk::PresentModeKHR::MAILBOX,
            Self::AtOnce => vk::PresentModeKHR::IMMEDIATE,
        }
    }

    fn among(self, offered: &[vk::PresentModeKHR]) -> Self {
        if offered.contains(&self.mode()) {
            self
        } else {
            Self::InTurn
        }
    }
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
    cleared: Submission,
}

pub struct Swapchain {
    raw: vk::SwapchainKHR,
    presents: Presents,
    extent: vk::Extent2D,
    described: vk::ColorSpaceKHR,
    format: vk::Format,
    carries: Carries,
    could_carry_past_one: bool,
    images: Vec<Image>,
    spare: vk::Semaphore,
    pool: vk::CommandPool,
    latency: Latency,
    sleeps_on: vk::Semaphore,
    slept: u64,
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
    is_generated: bool,
}

impl Swapchain {
    pub fn new(device: &Device, surface: &Surface, size: Size) -> Result<Self> {
        let device = device.shared();
        let surface = surface.shared();

        if !Arc::ptr_eq(device.instance(), surface.instance()) {
            return Err(Error::OfAnotherInstance);
        }

        if !surface.is_presented_to_by(device.physical(), device.family_of(Lane::Frames))? {
            return Err(Error::DeviceCannotPresentHere);
        }

        let mut swapchain = Self {
            raw: vk::SwapchainKHR::null(),
            presents: Presents::InTurn,
            extent: vk::Extent2D::default(),
            described: vk::ColorSpaceKHR::SRGB_NONLINEAR,
            format: vk::Format::UNDEFINED,
            carries: Carries::UpToOne,
            could_carry_past_one: false,
            images: Vec::new(),
            spare: vk::Semaphore::null(),
            pool: vk::CommandPool::null(),
            latency: Latency::new(),
            sleeps_on: vk::Semaphore::null(),
            slept: 0,
            calls: khr::swapchain::Device::new(device.instance().raw(), device.raw()),
            surface: Arc::clone(surface),
            device: Arc::clone(device),
        };

        swapchain.spare = swapchain.semaphore()?;

        if device.lowering().marks == Some(Marks::Reflex) {
            swapchain.sleeps_on = swapchain.timeline()?;
        }

        swapchain.rebuild(size, Presents::InTurn, Carries::UpToOne)?;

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

    pub const fn carries(&self) -> Carries {
        self.carries
    }

    pub fn bits_of_a_channel(&self) -> Option<u32> {
        bits_of_a_channel_in(self.format)
    }

    pub const fn could_carry_past_one(&self) -> bool {
        self.could_carry_past_one
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::of(self.format, &self.device)
    }

    pub const fn presents(&self) -> Presents {
        self.presents
    }

    pub fn remade(&mut self, size: Size, presents: Presents, carries: Carries) -> Result<()> {
        self.rebuild(size, presents, carries)
    }

    pub fn waits_before_input(&mut self, lowered: bool, on_their_way: u32) -> Result<()> {
        let turned = self.latency.turned(lowered);

        self.carry_out(turned)?;

        let before_input = self.latency.before_input(on_their_way);

        self.carry_out(before_input)
    }

    pub fn begins_submitting(&mut self) -> Result<()> {
        let marks = self.latency.before_submitting();

        self.carry_out(marks)
    }

    fn carry_out(&mut self, steps: Vec<Step>) -> Result<()> {
        if self.raw == vk::SwapchainKHR::null() {
            return Ok(());
        }

        let calls = self.device.latency();

        for step in steps {
            match step {
                Step::WaitFor { present } => {
                    calls.wait_for(self.raw, present, LONGEST_WAIT_FOR_A_PRESENT)?;
                }

                Step::AntiLag { stage, frame } => calls.anti_lag(Some((stage, frame))),
                Step::AntiLagOff => calls.anti_lag(None),
                Step::SleepMode { is_low } => calls.sleep_mode(self.raw, is_low)?,
                Step::Mark { marker, present } => calls.mark(self.raw, marker, present),

                Step::Sleep => {
                    self.slept += 1;

                    if calls.sleep(self.raw, self.sleeps_on, self.slept)? {
                        self.sleep_until_woken()?;
                    }
                }
            }
        }

        Ok(())
    }

    fn sleep_until_woken(&self) -> Result<()> {
        let semaphores = [self.sleeps_on];
        let values = [self.slept];

        let waited_for = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);
        let nanoseconds = u64::try_from(LONGEST_SLEEP_BEFORE_INPUT.as_nanos()).unwrap_or(u64::MAX);

        match unsafe { self.device.raw().wait_semaphores(&waited_for, nanoseconds) } {
            Ok(()) | Err(vk::Result::TIMEOUT) => Ok(()),
            Err(source) => Err(Op::SleepingBeforeInput.failed()(source)),
        }
    }

    pub fn acquire(&mut self, wait: Duration) -> Result<Acquired<'_>> {
        if self.raw == vk::SwapchainKHR::null() {
            return Ok(Acquired::OutOfDate);
        }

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
                    is_generated: false,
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

    fn timeline(&self) -> Result<vk::Semaphore> {
        let mut counted =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);

        let asked = vk::SemaphoreCreateInfo::default().push_next(&mut counted);

        unsafe { self.device.raw().create_semaphore(&asked, None) }
            .map_err(Op::CreatingASemaphore.failed())
    }

    fn taken(&mut self) -> Retired {
        let images = mem::take(&mut self.images);

        Retired::Presenting(Box::new(Presenting {
            raw: mem::replace(&mut self.raw, vk::SwapchainKHR::null()),
            views: images.iter().map(|image| image.view).collect(),
            semaphores: images
                .iter()
                .flat_map(|image| [image.acquired, image.drawn])
                .collect(),
            pool: mem::replace(&mut self.pool, vk::CommandPool::null()),
            calls: self.calls.clone(),
            surface: Arc::clone(&self.surface),
        }))
    }

    fn rebuild(&mut self, size: Size, presents: Presents, carries: Carries) -> Result<()> {
        let physical = self.device.physical();
        let limits = self.surface.limits(physical)?;
        let offered = self.surface.formats(physical)?;
        let format = preferred(&offered, carries).ok_or(Error::NoPresentableFormat)?;
        let presents = presents.among(&self.surface.modes(physical)?);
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
        let lowering = self.device.lowering();
        let lowering = match lowering.waits {
            Some(PresentWait::Second) if !self.surface.waits_for_presents_second(physical)? => {
                lowering.without_waits()
            }

            _ => lowering,
        };
        let flags = if lowering.waits == Some(PresentWait::Second) {
            MADE_TO_BE_WAITED_FOR_SECOND
        } else {
            vk::SwapchainCreateFlagsKHR::empty()
        };
        let mut paced_by_the_driver =
            vk::SwapchainLatencyCreateInfoNV::default().latency_mode_enable(true);

        let mut asked = vk::SwapchainCreateInfoKHR::default()
            .flags(flags)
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
            .present_mode(presents.mode())
            .clipped(true)
            .old_swapchain(self.raw);

        if lowering.marks == Some(Marks::Reflex) {
            asked = asked.push_next(&mut paced_by_the_driver);
        }

        let created = unsafe { self.calls.create_swapchain(&asked, None) };
        let replaced = self.taken();

        self.device.retire_past_the_next_submission(replaced);

        self.raw = created.map_err(Op::CreatingTheSwapchain.failed())?;
        self.presents = presents;
        self.extent = extent;
        self.described = format.color_space;
        self.format = format.format;
        self.carries = Carries::of(format);
        self.could_carry_past_one = offered.contains(&PAST_ONE);

        let made_anew = self.latency.made_anew(lowering, presents);

        self.carry_out(made_anew)?;

        let raw = self.device.raw();
        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(self.device.family_of(Lane::Frames));

        self.pool = unsafe { raw.create_command_pool(&pooled, None) }
            .map_err(Op::CreatingACommandPool.failed())?;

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
                cleared: Submission::default(),
            })
            .collect();

        for index in 0..self.images.len() {
            let viewed = vk::ImageViewCreateInfo::default()
                .image(self.images[index].raw)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format.format)
                .subresource_range(WHOLE_COLOUR_IMAGE);

            self.images[index].view = unsafe { raw.create_image_view(&viewed, None) }
                .map_err(Op::CreatingAnImageView.failed())?;
            self.images[index].acquired = self.semaphore()?;
            self.images[index].drawn = self.semaphore()?;
        }

        Ok(())
    }
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        let last = self.taken();

        self.device.retire_past_the_next_submission(last);
        self.device.wait_until_idle().ok();

        unsafe {
            self.device.raw().destroy_semaphore(self.spare, None);
            self.device.raw().destroy_semaphore(self.sleeps_on, None);
        }
    }
}

impl Frame<'_> {
    pub const fn generated(self) -> Self {
        Self {
            is_generated: true,
            ..self
        }
    }

    fn pictured(&self) -> &Image {
        &self.swapchain.images[self.index as usize]
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.swapchain.device, device)
    }

    pub(crate) const fn format(&self) -> vk::Format {
        self.swapchain.format
    }

    pub(crate) const fn extent(&self) -> vk::Extent2D {
        self.swapchain.extent
    }

    pub(crate) fn image(&self) -> vk::Image {
        self.pictured().raw
    }

    pub(crate) fn view(&self) -> vk::ImageView {
        self.pictured().view
    }

    pub(crate) fn acquired(&self) -> vk::Semaphore {
        self.pictured().acquired
    }

    pub(crate) fn drawn(&self) -> vk::Semaphore {
        self.pictured().drawn
    }

    pub fn clear(self, encoded: [f32; 4]) -> Result<Presented> {
        let image = self.pictured();
        let extent = self.swapchain.extent;
        let device = &self.swapchain.device;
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
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: encoded },
            })];
        let rendered = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent,
            })
            .layer_count(1)
            .color_attachments(&cleared);
        let begun = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        device.wait_for(image.cleared)?;

        unsafe {
            raw.reset_command_buffer(image.commands, vk::CommandBufferResetFlags::empty())
                .and_then(|()| raw.begin_command_buffer(image.commands, &begun))
                .map_err(Op::RecordingCommands.failed())?;

            raw.cmd_pipeline_barrier2(
                image.commands,
                &vk::DependencyInfo::default().image_memory_barriers(&to_be_drawn_into),
            );
            raw.cmd_begin_rendering(image.commands, &rendered);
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
        let signalled = [vk::SemaphoreSubmitInfo::default()
            .semaphore(image.drawn)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];

        let cleared = device.submit(Lane::Frames, image.commands, &waited_for, &signalled)?;

        self.swapchain.images[self.index as usize].cleared = cleared;
        self.present()
    }

    pub(crate) fn present(self) -> Result<Presented> {
        if self.is_generated {
            return self.present_between();
        }

        let drawn = [self.drawn()];
        let indices = [self.index];
        let was_stale = self.stale;
        let swapchain = self.swapchain;

        let before = swapchain.latency.before_presenting();
        let marked_before = swapchain.carry_out(before);

        let present = swapchain.latency.next();
        let ids = [present];
        let swapchains = [swapchain.raw];

        let mut first = vk::PresentIdKHR::default().present_ids(&ids);
        let mut second = PresentIdsSecond::of(&present);
        let mut shown = vk::PresentInfoKHR::default()
            .wait_semaphores(&drawn)
            .swapchains(&swapchains)
            .image_indices(&indices);

        shown = match swapchain.latency.lowering().waits {
            Some(PresentWait::First) => shown.push_next(&mut first),
            Some(PresentWait::Second) => shown.push_next(&mut second),
            None => shown,
        };

        let calls = &swapchain.calls;
        let presented = swapchain
            .device
            .with_the_main_queue(|queue| unsafe { calls.queue_present(queue, &shown) });

        let after = swapchain.latency.presented();
        let marked_after = swapchain.carry_out(after);

        let presented = match presented {
            Ok(stale) if stale || was_stale => Presented::Stale,
            Ok(_) => Presented::Shown,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Presented::Stale,

            Err(source) => {
                return Err(Error::Vulkan {
                    op: Op::Presenting,
                    source,
                });
            }
        };

        marked_before.and(marked_after)?;

        Ok(presented)
    }

    fn present_between(self) -> Result<Presented> {
        let drawn = [self.drawn()];
        let indices = [self.index];
        let swapchains = [self.swapchain.raw];

        let shown = vk::PresentInfoKHR::default()
            .wait_semaphores(&drawn)
            .swapchains(&swapchains)
            .image_indices(&indices);

        let calls = &self.swapchain.calls;
        let presented = self
            .swapchain
            .device
            .with_the_main_queue(|queue| unsafe { calls.queue_present(queue, &shown) });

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

    use super::{Carries, Presents, bits_of_a_channel_in, extent_for, image_count, preferred};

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
    fn a_channel_is_counted_in_bits_where_it_is_quantised_and_not_where_it_is_a_float() {
        assert_eq!(
            bits_of_a_channel_in(vk::Format::A2B10G10R10_UNORM_PACK32),
            Some(10)
        );
        assert_eq!(
            bits_of_a_channel_in(vk::Format::A2R10G10B10_UNORM_PACK32),
            Some(10)
        );
        assert_eq!(bits_of_a_channel_in(vk::Format::B8G8R8A8_UNORM), Some(8));
        assert_eq!(bits_of_a_channel_in(vk::Format::R8G8B8A8_UNORM), Some(8));
        assert_eq!(bits_of_a_channel_in(vk::Format::R16G16B16A16_SFLOAT), None);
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
            preferred(&offered, Carries::UpToOne).map(|pair| pair.format),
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

        for carries in [Carries::UpToOne, Carries::PastOne] {
            assert_eq!(preferred(&offered, carries), Some(offered[2]));
            assert_eq!(preferred(&offered[..2], carries), None);
        }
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

        assert_eq!(preferred(&offered, Carries::UpToOne), Some(offered[2]));
        assert_eq!(preferred(&offered[..2], Carries::UpToOne), Some(offered[1]));
        assert_eq!(preferred(&offered[..1], Carries::UpToOne), Some(offered[0]));
    }

    #[test]
    fn half_floats_passed_through_are_taken_where_values_past_one_are_carried() {
        let offered = [
            pair(
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::PASS_THROUGH_EXT,
            ),
            pair(
                vk::Format::R16G16B16A16_SFLOAT,
                vk::ColorSpaceKHR::PASS_THROUGH_EXT,
            ),
        ];

        let past_one = preferred(&offered, Carries::PastOne).expect("a format");
        let up_to_one = preferred(&offered, Carries::UpToOne).expect("a format");

        assert_eq!(past_one, offered[1]);
        assert_eq!(Carries::of(past_one), Carries::PastOne);
        assert_eq!(up_to_one, offered[0]);
        assert_eq!(Carries::of(up_to_one), Carries::UpToOne);
    }

    #[test]
    fn where_half_floats_are_not_passed_through_ten_bits_carry_what_they_can() {
        let offered = [
            pair(
                vk::Format::R16G16B16A16_SFLOAT,
                vk::ColorSpaceKHR::SRGB_NONLINEAR,
            ),
            pair(
                vk::Format::A2B10G10R10_UNORM_PACK32,
                vk::ColorSpaceKHR::PASS_THROUGH_EXT,
            ),
        ];

        let taken = preferred(&offered, Carries::PastOne).expect("a format");

        assert_eq!(taken, offered[1]);
        assert_eq!(Carries::of(taken), Carries::UpToOne);
        assert_eq!(preferred(&offered[..1], Carries::PastOne), None);
    }

    #[test]
    fn a_format_the_hardware_would_encode_itself_is_not_taken() {
        let offered = [pair(
            vk::Format::B8G8R8A8_SRGB,
            vk::ColorSpaceKHR::SRGB_NONLINEAR,
        )];

        assert_eq!(preferred(&offered, Carries::UpToOne), None);
    }

    #[test]
    fn a_way_to_present_that_is_not_offered_gives_way_to_first_in_first_out() {
        let offered = [vk::PresentModeKHR::FIFO, vk::PresentModeKHR::MAILBOX];

        assert_eq!(Presents::AtOnce.among(&offered), Presents::InTurn);
        assert_eq!(Presents::TheNewest.among(&offered), Presents::TheNewest);
        assert_eq!(Presents::InTurn.among(&offered), Presents::InTurn);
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
