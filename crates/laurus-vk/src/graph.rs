mod plan;

use std::{mem, sync::Arc};

use ash::vk;
use laurus_platform::Size;

pub use self::plan::Misdeclared;
use self::plan::{Declared, Version};
use crate::{
    device::{self, Device},
    error::{Error, Memory, Op, Result},
    memory::{Buffer, Image, WHOLE_COLOUR_IMAGE},
    pipeline::{Canvas, Pipeline},
    swapchain::{Frame, NOTHING_DRAWN, Presented},
};

const FRAMES_IN_FLIGHT: usize = 2;
const THE_FRAME: usize = 0;
const BYTES_OF_A_PART: usize = size_of::<f32>();
const BYTES_OF_A_PIXEL: usize = 4 * BYTES_OF_A_PART;
const FORMAT_OF_A_PICTURE: vk::Format = vk::Format::R32G32B32A32_SFLOAT;
const ONLY_COLOUR_LAYER: vk::ImageSubresourceLayers = vk::ImageSubresourceLayers {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    mip_level: 0,
    base_array_layer: 0,
    layer_count: 1,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Access {
    Unwritten,
    Acquired,
    DrawnInto,
    CopiedFrom,
    Presented,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reached {
    stage: vk::PipelineStageFlags2,
    access: vk::AccessFlags2,
    layout: vk::ImageLayout,
}

impl Access {
    const fn reached(self) -> Reached {
        match self {
            Self::Unwritten => Reached {
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
                layout: vk::ImageLayout::UNDEFINED,
            },
            Self::Acquired => Reached {
                stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access: vk::AccessFlags2::NONE,
                layout: vk::ImageLayout::UNDEFINED,
            },
            Self::DrawnInto => Reached {
                stage: vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
                access: vk::AccessFlags2::COLOR_ATTACHMENT_WRITE,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            },
            Self::CopiedFrom => Reached {
                stage: vk::PipelineStageFlags2::COPY,
                access: vk::AccessFlags2::TRANSFER_READ,
                layout: vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            },
            Self::Presented => Reached {
                stage: vk::PipelineStageFlags2::NONE,
                access: vk::AccessFlags2::NONE,
                layout: vk::ImageLayout::PRESENT_SRC_KHR,
            },
        }
    }
}

fn moved(image: vk::Image, from: Access, to: Access) -> Option<vk::ImageMemoryBarrier2<'static>> {
    let (before, after) = (from.reached(), to.reached());

    (from != to).then(|| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(before.stage)
            .src_access_mask(before.access)
            .dst_stage_mask(after.stage)
            .dst_access_mask(after.access)
            .old_layout(before.layout)
            .new_layout(after.layout)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(WHOLE_COLOUR_IMAGE)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    width: u32,
    height: u32,
}

impl Shape {
    const fn extent(self) -> vk::Extent2D {
        vk::Extent2D {
            width: self.width,
            height: self.height,
        }
    }

    const fn bytes(self) -> u64 {
        self.width as u64 * self.height as u64 * BYTES_OF_A_PIXEL as u64
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Picture(Version);

#[derive(Clone, Copy, Debug)]
pub struct Reading(usize);

enum Work<'a> {
    Fill {
        into: usize,
        pipeline: &'a Pipeline,
        pushed: Vec<u8>,
    },
    Read {
        from: usize,
        reading: usize,
    },
}

#[must_use]
#[derive(Default)]
pub struct Graph<'a> {
    declared: Declared<Shape>,
    works: Vec<Work<'a>>,
    frame: Option<Frame<'a>>,
    readings: usize,
    wrong: Option<Error>,
}

impl<'a> Graph<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn presenting(frame: Frame<'a>) -> (Self, Picture) {
        let mut graph = Self::new();

        let shown = Picture(graph.declared.lent());

        graph.frame = Some(frame);

        (graph, shown)
    }

    pub fn picture(&mut self, size: Size) -> Picture {
        if size.width == 0 || size.height == 0 {
            self.wrong.get_or_insert(Error::EmptyPicture {
                width: size.width,
                height: size.height,
            });
        }

        Picture(self.declared.transient(Shape {
            width: size.width,
            height: size.height,
        }))
    }

    pub fn fill(&mut self, into: Picture, pipeline: &'a Pipeline, pushed: &[u8]) -> Picture {
        match self.filled(into, pipeline, pushed) {
            Ok(written) => written,

            Err(wrong) => {
                self.wrong.get_or_insert(wrong);

                into
            }
        }
    }

    fn filled(&mut self, into: Picture, pipeline: &'a Pipeline, pushed: &[u8]) -> Result<Picture> {
        let format = match &self.frame {
            Some(frame) if self.declared.is_lent(into.0) => frame.format(),
            _ => FORMAT_OF_A_PICTURE,
        };

        pipeline.drawn_through(format, pushed)?;

        let written = self
            .declared
            .pass(&[], &[into.0], false)
            .map_err(|why| Error::Misdeclared { why })?;

        self.works.push(Work::Fill {
            into: into.0.resource(),
            pipeline,
            pushed: pushed.to_vec(),
        });

        Ok(Picture(written[0]))
    }

    pub fn read(&mut self, from: Picture) -> Reading {
        let reading = Reading(self.readings);

        if let Err(wrong) = self.read_from(from) {
            self.wrong.get_or_insert(wrong);
        }

        reading
    }

    fn read_from(&mut self, from: Picture) -> Result<()> {
        if self.declared.is_lent(from.0) {
            return Err(Error::FrameNotRead);
        }

        self.declared
            .pass(&[from.0], &[], true)
            .map_err(|why| Error::Misdeclared { why })?;
        self.works.push(Work::Read {
            from: from.0.resource(),
            reading: self.readings,
        });
        self.readings += 1;

        Ok(())
    }
}

struct Pooled {
    shape: Shape,
    image: Image,
    state: Access,
    used: bool,
}

struct Flight {
    commands: vk::CommandBuffer,
    landed: vk::Fence,
    in_flight: bool,
    retired_images: Vec<Image>,
    retired_buffers: Vec<Buffer>,
}

struct Recorded {
    flight: usize,
    read_into: Vec<(usize, Buffer)>,
    passes: usize,
    images: usize,
}

#[derive(Clone, Copy)]
struct Place {
    image: vk::Image,
    view: vk::ImageView,
    extent: vk::Extent2D,
    pooled: Option<usize>,
}

#[derive(Debug)]
pub struct Ran {
    presented: Option<Presented>,
    read: Vec<Vec<[f32; 4]>>,
    passes: usize,
    images: usize,
}

impl Ran {
    pub const fn presented(&self) -> Option<Presented> {
        self.presented
    }

    pub const fn passes(&self) -> usize {
        self.passes
    }

    pub const fn images(&self) -> usize {
        self.images
    }

    pub fn pixels(&self, reading: Reading) -> &[[f32; 4]] {
        self.read.get(reading.0).map_or(&[], Vec::as_slice)
    }
}

pub struct Recorder {
    pool: Vec<Pooled>,
    flights: Vec<Flight>,
    next: usize,
    commands: vk::CommandPool,
    device: Arc<device::Shared>,
}

impl Recorder {
    pub fn new(device: &Device) -> Result<Self> {
        let device = device.shared();
        let raw = device.raw();
        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(device.main_family());

        let mut recorder = Self {
            pool: Vec::new(),
            flights: Vec::new(),
            next: 0,
            commands: unsafe { raw.create_command_pool(&pooled, None) }
                .map_err(Op::CreatingACommandPool.failed())?,
            device: Arc::clone(device),
        };

        let allocated = vk::CommandBufferAllocateInfo::default()
            .command_pool(recorder.commands)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(FRAMES_IN_FLIGHT as u32);
        let signalled = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);

        for commands in unsafe { raw.allocate_command_buffers(&allocated) }
            .map_err(Op::AllocatingCommandBuffers.failed())?
        {
            recorder.flights.push(Flight {
                commands,
                landed: unsafe { raw.create_fence(&signalled, None) }
                    .map_err(Op::CreatingAFence.failed())?,
                in_flight: false,
                retired_images: Vec::new(),
                retired_buffers: Vec::new(),
            });
        }

        Ok(recorder)
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::of(FORMAT_OF_A_PICTURE, &self.device)
    }

    pub fn run(&mut self, graph: Graph<'_>) -> Result<Ran> {
        let Graph {
            declared,
            works,
            frame,
            readings,
            wrong,
        } = graph;

        let recorded = match wrong {
            Some(wrong) => Err(wrong),
            None => self.recorded(&declared, &works, frame.as_ref()),
        };

        match recorded {
            Ok(recorded) => self.submitted(recorded, frame, readings),

            Err(wrong) => {
                if let Some(frame) = frame {
                    frame.clear(NOTHING_DRAWN)?;
                }

                Err(wrong)
            }
        }
    }

    fn land(&mut self, flight: usize) -> Result<()> {
        let Flight {
            landed, in_flight, ..
        } = &mut self.flights[flight];

        if *in_flight {
            unsafe {
                self.device
                    .raw()
                    .wait_for_fences(&[*landed], true, u64::MAX)
            }
            .map_err(Op::WaitingForAFrame.failed())?;

            *in_flight = false;
        }

        Ok(())
    }

    fn home_for(&mut self, shape: Shape) -> Result<usize> {
        let free = self
            .pool
            .iter()
            .position(|pooled| !pooled.used && pooled.shape == shape);

        if let Some(free) = free {
            self.pool[free].used = true;

            return Ok(free);
        }

        self.pool.push(Pooled {
            shape,
            image: Image::new(
                &self.device,
                FORMAT_OF_A_PICTURE,
                shape.extent(),
                vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
            )?,
            state: Access::Unwritten,
            used: true,
        });

        Ok(self.pool.len() - 1)
    }

    fn reach(
        &mut self,
        commands: vk::CommandBuffer,
        place: Place,
        of_the_frame: &mut Access,
        to: Access,
    ) {
        let state = match place.pooled {
            Some(pooled) => &mut self.pool[pooled].state,
            None => of_the_frame,
        };

        if let Some(barrier) = moved(place.image, *state, to) {
            unsafe {
                self.device.raw().cmd_pipeline_barrier2(
                    commands,
                    &vk::DependencyInfo::default().image_memory_barriers(&[barrier]),
                );
            }
        }

        *state = to;
    }

    fn recorded(
        &mut self,
        declared: &Declared<Shape>,
        works: &[Work<'_>],
        frame: Option<&Frame<'_>>,
    ) -> Result<Recorded> {
        let of_another_device = works.iter().any(|work| match work {
            Work::Fill { pipeline, .. } => !pipeline.is_of(&self.device),
            Work::Read { .. } => false,
        }) || frame.is_some_and(|frame| !frame.is_of(&self.device));

        if of_another_device {
            return Err(Error::OfAnotherDevice);
        }

        let plan = declared
            .plan()
            .map_err(|cycle| Error::PassesWaitOnEachOther {
                passes: cycle.passes.len(),
            })?;
        let the_frame = frame.map(|frame| Place {
            image: frame.image(),
            view: frame.view(),
            extent: frame.extent(),
            pooled: None,
        });

        let nothing_shown = declared
            .latest_of(THE_FRAME)
            .is_none_or(|shown| !shown.is_written());

        if frame.is_some() && nothing_shown {
            return Err(Error::NothingDrawnIntoTheFrame);
        }

        let flight = self.next;

        self.next = (flight + 1) % self.flights.len();
        self.land(flight)?;
        self.flights[flight].retired_images.clear();
        self.flights[flight].retired_buffers.clear();

        for pooled in &mut self.pool {
            pooled.used = false;
        }

        let homes = plan
            .shapes
            .iter()
            .map(|shape| self.home_for(*shape))
            .collect::<Result<Vec<usize>>>()?;
        let place_of = |recorder: &Self, resource: usize| match plan.homes[resource] {
            Some(home) => {
                let pooled = &recorder.pool[homes[home]];

                Some(Place {
                    image: pooled.image.raw(),
                    view: pooled.image.view(),
                    extent: pooled.shape.extent(),
                    pooled: Some(homes[home]),
                })
            }

            None => the_frame,
        };

        let raw = self.device.raw().clone();
        let commands = self.flights[flight].commands;
        let begun = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let mut of_the_frame = Access::Acquired;
        let mut read_into = Vec::new();

        unsafe {
            raw.reset_command_buffer(commands, vk::CommandBufferResetFlags::empty())
                .and_then(|()| raw.begin_command_buffer(commands, &begun))
        }
        .map_err(Op::RecordingCommands.failed())?;

        for pass in &plan.order {
            match &works[*pass] {
                Work::Fill {
                    into,
                    pipeline,
                    pushed,
                } => {
                    let Some(place) = place_of(self, *into) else {
                        continue;
                    };
                    let drawn_into = [vk::RenderingAttachmentInfo::default()
                        .image_view(place.view)
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::DONT_CARE)
                        .store_op(vk::AttachmentStoreOp::STORE)];

                    let rendered = vk::RenderingInfo::default()
                        .render_area(vk::Rect2D {
                            offset: vk::Offset2D::default(),
                            extent: place.extent,
                        })
                        .layer_count(1)
                        .color_attachments(&drawn_into);

                    self.reach(commands, place, &mut of_the_frame, Access::DrawnInto);

                    unsafe { raw.cmd_begin_rendering(commands, &rendered) };

                    pipeline.fill(commands, place.extent, pushed);

                    unsafe { raw.cmd_end_rendering(commands) };
                }

                Work::Read { from, reading } => {
                    let Some(place) = place_of(self, *from) else {
                        continue;
                    };
                    let Some(pooled) = place.pooled else {
                        continue;
                    };
                    let buffer = Buffer::new(
                        &self.device,
                        self.pool[pooled].shape.bytes(),
                        vk::BufferUsageFlags::TRANSFER_DST,
                        Memory::SeenByTheHost,
                    )?;
                    let copied = [vk::BufferImageCopy::default()
                        .image_subresource(ONLY_COLOUR_LAYER)
                        .image_extent(place.extent.into())];

                    self.reach(commands, place, &mut of_the_frame, Access::CopiedFrom);

                    unsafe {
                        raw.cmd_copy_image_to_buffer(
                            commands,
                            place.image,
                            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                            buffer.raw(),
                            &copied,
                        );
                    }

                    read_into.push((*reading, buffer));
                }
            }
        }

        if let Some(place) = the_frame {
            self.reach(commands, place, &mut of_the_frame, Access::Presented);
        }

        unsafe { raw.end_command_buffer(commands) }.map_err(Op::RecordingCommands.failed())?;

        let (used, unused): (Vec<Pooled>, Vec<Pooled>) = mem::take(&mut self.pool)
            .into_iter()
            .partition(|pooled| pooled.used);

        self.pool = used;
        self.flights[flight]
            .retired_images
            .extend(unused.into_iter().map(|pooled| pooled.image));

        Ok(Recorded {
            flight,
            read_into,
            passes: plan.order.len(),
            images: plan.shapes.len(),
        })
    }

    fn submitted(
        &mut self,
        recorded: Recorded,
        frame: Option<Frame<'_>>,
        readings: usize,
    ) -> Result<Ran> {
        let Recorded {
            flight,
            read_into,
            passes,
            images,
        } = recorded;
        let Flight {
            commands, landed, ..
        } = self.flights[flight];
        let raw = self.device.raw();

        let waited_for: Vec<vk::SemaphoreSubmitInfo<'_>> = frame
            .iter()
            .map(|frame| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(frame.acquired())
                    .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
            })
            .collect();
        let signalled: Vec<vk::SemaphoreSubmitInfo<'_>> = frame
            .iter()
            .map(|frame| {
                vk::SemaphoreSubmitInfo::default()
                    .semaphore(frame.drawn())
                    .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            })
            .collect();
        let run = [vk::CommandBufferSubmitInfo::default().command_buffer(commands)];

        let submitted = [vk::SubmitInfo2::default()
            .wait_semaphore_infos(&waited_for)
            .command_buffer_infos(&run)
            .signal_semaphore_infos(&signalled)];

        self.device
            .with_the_main_queue(|queue| unsafe {
                raw.reset_fences(&[landed])
                    .and_then(|()| raw.queue_submit2(queue, &submitted, landed))
            })
            .map_err(Op::Submitting.failed())?;
        self.flights[flight].in_flight = true;

        let presented = frame.map(Frame::present).transpose();
        let read = self.read_back(flight, read_into, readings);

        Ok(Ran {
            presented: presented?,
            read: read?,
            passes,
            images,
        })
    }

    fn read_back(
        &mut self,
        flight: usize,
        read_into: Vec<(usize, Buffer)>,
        readings: usize,
    ) -> Result<Vec<Vec<[f32; 4]>>> {
        let mut read = vec![Vec::new(); readings];

        if read_into.is_empty() {
            return Ok(read);
        }

        if let Err(lost) = self.land(flight) {
            self.flights[flight]
                .retired_buffers
                .extend(read_into.into_iter().map(|(_, buffer)| buffer));

            return Err(lost);
        }

        for (reading, buffer) in &read_into {
            let bytes = buffer.read()?;
            let (pixels, _) = bytes.as_chunks::<BYTES_OF_A_PIXEL>();

            read[*reading] = pixels
                .iter()
                .map(|pixel| {
                    let (parts, _) = pixel.as_chunks::<BYTES_OF_A_PART>();

                    [0, 1, 2, 3].map(|part| f32::from_ne_bytes(parts[part]))
                })
                .collect();
        }

        Ok(read)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.device.wait_until_idle().ok();

        let raw = self.device.raw();

        unsafe {
            for flight in &self.flights {
                raw.destroy_fence(flight.landed, None);
            }

            raw.destroy_command_pool(self.commands, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use ash::vk;

    use super::{Access, moved};

    const EVERY_ACCESS: [Access; 5] = [
        Access::Unwritten,
        Access::Acquired,
        Access::DrawnInto,
        Access::CopiedFrom,
        Access::Presented,
    ];

    #[test]
    fn an_image_already_where_it_is_wanted_is_not_moved() {
        for access in EVERY_ACCESS {
            assert!(moved(vk::Image::null(), access, access).is_none());
        }
    }

    #[test]
    fn a_barrier_leaves_what_the_image_was_and_arrives_at_what_it_will_be() {
        for from in EVERY_ACCESS {
            for to in EVERY_ACCESS.into_iter().filter(|to| *to != from) {
                let barrier = moved(vk::Image::null(), from, to).expect("a barrier");

                assert_eq!(barrier.src_stage_mask, from.reached().stage);
                assert_eq!(barrier.src_access_mask, from.reached().access);
                assert_eq!(barrier.old_layout, from.reached().layout);
                assert_eq!(barrier.dst_stage_mask, to.reached().stage);
                assert_eq!(barrier.dst_access_mask, to.reached().access);
                assert_eq!(barrier.new_layout, to.reached().layout);
            }
        }
    }

    #[test]
    fn an_acquired_image_waits_at_the_stage_its_semaphore_is_waited_at() {
        assert_eq!(
            Access::Acquired.reached().stage,
            vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT
        );
        assert_eq!(
            Access::Acquired.reached().layout,
            vk::ImageLayout::UNDEFINED
        );
    }
}
