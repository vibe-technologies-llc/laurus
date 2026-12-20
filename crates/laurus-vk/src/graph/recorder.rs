use std::{
    mem,
    sync::Arc,
    time::{Duration, Instant},
};

use ash::vk;
use laurus_platform::Size;
use parking_lot::Mutex;

use super::{
    AsCounted, Bend, Bound, Clock, Does, Drawing, Graph, Left, Onto, Over, ReadInto, Reading,
    Shared, Standing, THE_FRAME, Timed, Work,
    account::{Account, Lies, Moves},
    plan::{Declared, Plan, Version},
    state::{Moved, State, Use},
};
use crate::{
    binding::{Filled, Laid, Sets, is_the_table_of_textures},
    device::{self, Device},
    error::{Error, Memory, Op, Result},
    format::Format,
    memory::{Buffer, Image, WHOLE_COLOUR_IMAGE},
    pipeline::Compute,
    queue::{Lane, Submission},
    shader::{Binding, Kind},
    structure::{BYTES_OF_AN_INSTANCE, Top, aligned_for_scratch, scratch_of},
    swapchain::{Frame, NOTHING_DRAWN, Presented},
    upscaled::Handed,
};

const FRAMES_IN_FLIGHT: usize = 2;
const MOST_REFITS: u32 = 24;
const THE_INSTANCES: usize = usize::MAX;
const LEAST_GIVEN_UP: u64 = 16 << 20;
const SO_MANY_TIMES_TOO_LARGE: u64 = 8;
const BYTES_OF_AN_INDEX: u64 = 4;
const BYTES_OF_A_FLOAT: usize = size_of::<f32>();
const BYTES_OF_FOUR_FLOATS: usize = 4 * BYTES_OF_A_FLOAT;
const DRAWN_THROUGH: [&str; 8] = [
    "drawn", "drawn_2", "drawn_3", "drawn_4", "drawn_5", "drawn_6", "drawn_7", "drawn_8",
];
const ONE_LAYER: vk::ImageSubresourceLayers = vk::ImageSubresourceLayers {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    mip_level: 0,
    base_array_layer: 0,
    layer_count: 1,
};
const EITHER_DRAWING_SHADER: vk::PipelineStageFlags2 = vk::PipelineStageFlags2::from_raw(
    vk::PipelineStageFlags2::VERTEX_SHADER.as_raw()
        | vk::PipelineStageFlags2::FRAGMENT_SHADER.as_raw(),
);
const WHAT_A_LATER_GRAPH_MAY_DO: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::SAMPLED.as_raw() | vk::ImageUsageFlags::TRANSFER_SRC.as_raw(),
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Picture { format: Format, size: Size },
    Records { bytes: u64 },
    Structure { most: u32 },
    Bent,
}

impl Shape {
    fn bytes(self) -> u64 {
        match self {
            Self::Picture { format, size } => format.bytes_of(size),

            Self::Records { bytes } => bytes,
            Self::Structure { .. } | Self::Bent => 0,
        }
    }
}

const fn extent_of(size: Size) -> vk::Extent2D {
    vk::Extent2D {
        width: size.width,
        height: size.height,
    }
}

const fn size_of_extent(extent: vk::Extent2D) -> Size {
    Size {
        width: extent.width,
        height: extent.height,
    }
}

enum Thing {
    Image(Image),
    Buffer(Buffer),
    Structure(Top),
    Bent,
}

impl Thing {
    fn bytes(&self) -> u64 {
        match self {
            Self::Image(image) => image.bytes(),
            Self::Buffer(buffer) => buffer.bytes(),
            Self::Structure(top) => top.bytes(),
            Self::Bent => 0,
        }
    }
}

struct Pooled {
    shape: Shape,
    usage: vk::ImageUsageFlags,
    thing: Thing,
    state: State,
    used: bool,
}

#[derive(Default)]
pub struct Kept {
    pooled: Mutex<Option<Pooled>>,
}

impl Kept {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn holds(&self, shape: Shape) -> bool {
        self.pooled
            .lock()
            .as_ref()
            .is_some_and(|pooled| pooled.shape == shape)
    }

    pub fn holds_records_of(&self, bytes: u64) -> bool {
        self.holds(Shape::Records { bytes })
    }

    pub fn forget(&mut self) {
        *self.pooled.get_mut() = None;
    }
}

#[derive(Clone, Copy)]
enum Place {
    Image {
        raw: vk::Image,
        view: vk::ImageView,
        format: Option<Format>,
        extent: vk::Extent2D,
    },
    Buffer {
        raw: vk::Buffer,
        bytes: u64,
    },
    Structure {
        raw: vk::AccelerationStructureKHR,
    },
    Bent,
}

impl Pooled {
    fn place(&self) -> Place {
        match (&self.thing, self.shape) {
            (Thing::Image(image), Shape::Picture { format, size }) => Place::Image {
                raw: image.raw(),
                view: image.view(),
                format: Some(format),
                extent: extent_of(size),
            },
            (Thing::Image(image), _) => Place::Image {
                raw: image.raw(),
                view: image.view(),
                format: None,
                extent: vk::Extent2D::default(),
            },
            (Thing::Buffer(buffer), _) => Place::Buffer {
                raw: buffer.raw(),
                bytes: buffer.bytes(),
            },
            (Thing::Structure(top), _) => Place::Structure {
                raw: top.built.raw(),
            },
            (Thing::Bent, _) => Place::Bent,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Through {
    Bound(usize),
    Onto(usize),
    Own(&'static str),
}

pub struct Touch {
    pub resource: usize,
    pub through: Through,
    pub used: Use,
}

struct Flight {
    commands: vk::CommandBuffer,
    recorded_for: Submission,
    sets: Sets,
    given: Option<Buffer>,
    lands: Vec<(u64, Buffer)>,
    has_landed_in: Vec<Buffer>,
    clock: Clock,
    account: Option<Account>,
}

struct Recorded {
    flight: usize,
    read_into: Vec<(usize, Buffer)>,
    lands: Vec<(u64, Buffer)>,
    account: Option<Account>,
    passes: usize,
    images: usize,
    waited: Duration,
}

#[derive(Debug)]
pub struct Ran {
    waited: Duration,
    presented: Option<Presented>,
    read: Vec<Vec<u8>>,
    passes: usize,
    images: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub named: u64,
    bytes: Vec<u8>,
}

impl Landed {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn pixels(&self) -> Vec<[f32; 4]> {
        pixels_of(&self.bytes)
    }
}

fn pixels_of(bytes: &[u8]) -> Vec<[f32; 4]> {
    let (pixels, _) = bytes.as_chunks::<BYTES_OF_FOUR_FLOATS>();

    pixels
        .iter()
        .map(|pixel| {
            let (parts, _) = pixel.as_chunks::<BYTES_OF_A_FLOAT>();

            [0, 1, 2, 3].map(|part| f32::from_ne_bytes(parts[part]))
        })
        .collect()
}

impl Ran {
    pub const fn presented(&self) -> Option<Presented> {
        self.presented
    }

    pub const fn waited(&self) -> Duration {
        self.waited
    }

    pub const fn passes(&self) -> usize {
        self.passes
    }

    pub const fn images(&self) -> usize {
        self.images
    }

    pub fn bytes(&self, reading: Reading) -> &[u8] {
        self.read.get(reading.0).map_or(&[], Vec::as_slice)
    }

    pub fn pixels(&self, reading: Reading) -> Vec<[f32; 4]> {
        pixels_of(self.bytes(reading))
    }
}

pub struct Recorder {
    pool: Vec<Pooled>,
    flights: Vec<Flight>,
    next: usize,
    timed: Vec<Timed>,
    account: Option<Account>,
    landed: Vec<Landed>,
    scratch_for_bends: Option<Buffer>,
    commands: vk::CommandPool,
    device: Arc<device::Shared>,
}

struct Homes {
    of: Vec<Option<usize>>,
}

struct Pictured {
    place: Place,
    state: State,
}

impl Flight {
    fn what_landed(&mut self) -> Result<Vec<Landed>> {
        let (names, buffers): (Vec<u64>, Vec<Buffer>) =
            mem::take(&mut self.lands).into_iter().unzip();

        self.has_landed_in = buffers;

        names
            .into_iter()
            .zip(&self.has_landed_in)
            .map(|(named, buffer)| {
                Ok(Landed {
                    named,
                    bytes: buffer.read()?,
                })
            })
            .collect()
    }

    fn lands_in(&mut self, device: &Arc<device::Shared>, bytes: u64) -> Result<Buffer> {
        let again = self
            .has_landed_in
            .iter()
            .position(|buffer| buffer.bytes() == bytes);

        match again {
            Some(at) => Ok(self.has_landed_in.swap_remove(at)),
            None => read_back_into(device, bytes),
        }
    }
}

fn read_back_into(device: &Arc<device::Shared>, bytes: u64) -> Result<Buffer> {
    Buffer::new(
        device,
        bytes,
        vk::BufferUsageFlags::TRANSFER_DST,
        Memory::ReadByTheHost,
    )
}

impl Work<'_> {
    fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        let bound = self.bound.iter().all(|(_, bound)| match bound {
            Bound::Heap(heap) | Bound::HeapWritten(heap) => heap.is_of(device),
            Bound::Ledger(ledger) => ledger.is_of(device),
            _ => true,
        });
        let indexed = match &self.does {
            Does::Raster {
                drawing: Drawing::Indexed { indices, .. },
                ..
            } => indices.is_of(device),
            Does::Bend { bends, .. } => bends
                .iter()
                .all(|bend| bend.of.is_of(device) && bend.into.heap().is_of(device)),
            Does::Upscale(upscales) => upscales.with.is_of(device),
            _ => true,
        };

        bound && indexed && self.laid().is_none_or(|laid| laid.is_of(device))
    }

    pub(super) const fn name(&self) -> &'static str {
        match &self.does {
            Does::Read { .. } => "read",
            Does::Build { .. } => "build",
            Does::Upscale(_) => "upscaled",

            _ => match self.laid() {
                Some(laid) => laid.program,
                None => "",
            },
        }
    }

    pub(super) fn word_of(&self, through: Through) -> &'static str {
        match through {
            Through::Bound(at) => self
                .bound
                .get(at)
                .and_then(|(binding, _)| self.laid()?.name_of(binding))
                .unwrap_or_default(),
            Through::Onto(at) => DRAWN_THROUGH.get(at).copied().unwrap_or_default(),
            Through::Own(word) => word,
        }
    }

    const fn laid(&self) -> Option<&Laid> {
        match &self.does {
            Does::Fill { pipeline, .. } => Some(pipeline.laid()),
            Does::Compute { pipeline, .. } | Does::Bend { pipeline, .. } => Some(pipeline.laid()),
            Does::Raster { pipeline, .. } => Some(pipeline.laid()),
            Does::Read { .. } | Does::Build { .. } | Does::Upscale(_) => None,
        }
    }

    fn binds_what_its_program_declares(&self) -> Result<()> {
        let (declared, used) = self
            .laid()
            .map_or((&[][..], &[][..]), |laid| (laid.bindings, laid.used));

        for (index, (binding, bound)) in self.bound.iter().enumerate() {
            let twice = self.bound[..index]
                .iter()
                .any(|(earlier, _)| earlier == binding);
            let (set, number) = (binding.set, binding.binding);

            if twice || !declared.contains(binding) {
                return Err(Error::NotBoundHere {
                    set,
                    binding: number,
                });
            }

            let fits = matches!(
                (bound, binding.kind),
                (Bound::Sampled(_), Kind::SampledImage)
                    | (Bound::Stored { .. }, Kind::StorageImage)
                    | (
                        Bound::RecordsRead(_) | Bound::Bytes(_) | Bound::Heap(_) | Bound::Ledger(_),
                        Kind::StorageBuffer { written: false }
                    )
                    | (
                        Bound::RecordsWritten { .. } | Bound::HeapWritten(_),
                        Kind::StorageBuffer { written: true }
                    )
                    | (Bound::Bytes(_), Kind::UniformBuffer)
                    | (Bound::Sampler(_), Kind::Sampler)
                    | (Bound::Traced(_), Kind::AccelerationStructure)
            );

            if !fits {
                return Err(Error::BoundAsAnotherKind {
                    set,
                    binding: number,
                });
            }
        }

        match used
            .iter()
            .filter(|wanted| !is_the_table_of_textures(wanted))
            .find(|wanted| !self.bound.iter().any(|(binding, _)| binding == *wanted))
        {
            Some(missing) => Err(Error::NothingBound {
                program: self.name(),
                set: missing.set,
                binding: missing.binding,
            }),
            None => Ok(()),
        }
    }

    const fn shaders_run_at(&self) -> vk::PipelineStageFlags2 {
        match self.does {
            Does::Compute { .. } | Does::Bend { .. } | Does::Upscale(_) => {
                vk::PipelineStageFlags2::COMPUTE_SHADER
            }

            Does::Build { .. } => vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR,

            Does::Fill { .. } | Does::Raster { .. } | Does::Read { .. } => EITHER_DRAWING_SHADER,
        }
    }

    pub(super) fn uses(&self) -> Vec<Touch> {
        let at = self.shaders_run_at();
        let bound = self
            .bound
            .iter()
            .enumerate()
            .filter_map(|(index, (_, bound))| {
                let (resource, used) = match bound {
                    Bound::Sampled(resource) => (*resource, Use::sampled_at(at)),
                    Bound::RecordsRead(resource) => (*resource, Use::records_read_at(at)),
                    Bound::Stored {
                        into,
                        builds_upon_it: needs_what_is_there,
                    }
                    | Bound::RecordsWritten {
                        into,
                        builds_upon_them: needs_what_is_there,
                    } => (*into, Use::stored_into_at(at, *needs_what_is_there)),
                    Bound::Traced(resource) => (*resource, Use::traced_at(at)),
                    Bound::Bytes(_)
                    | Bound::Sampler(_)
                    | Bound::Heap(_)
                    | Bound::HeapWritten(_)
                    | Bound::Ledger(_) => return None,
                };

                Some(Touch {
                    resource,
                    through: Through::Bound(index),
                    used,
                })
            });
        let own = |word, resource: usize, used| Touch {
            resource,
            through: Through::Own(word),
            used,
        };
        let done = match &self.does {
            Does::Fill { into, .. } => vec![Touch {
                resource: *into,
                through: Through::Onto(0),
                used: Use::DRAWN_INTO,
            }],
            Does::Read { from, .. } => vec![own("from", *from, Use::COPIED_FROM)],
            Does::Build { into, standing } => match standing {
                Standing::Given(_) => vec![own("structure", *into, Use::BUILT)],

                Standing::Written { records, .. } => vec![
                    own("standing", *records, Use::BUILT_FROM),
                    own("structure", *into, Use::BUILT),
                ],
            },
            Does::Bend { into, .. } => vec![own("bodies", *into, Use::BENT)],
            Does::Compute { .. } => Vec::new(),

            Does::Upscale(upscales) => vec![
                own("light", upscales.light, Use::HANDED_OVER),
                own("depth", upscales.depth, Use::HANDED_OVER),
                own("motion", upscales.motion, Use::HANDED_OVER),
                own(
                    "shown",
                    upscales.into,
                    Use::HANDED_OVER.and_what_is_there(false),
                ),
            ],

            Does::Raster {
                onto,
                depth,
                drawing,
                ..
            } => onto
                .iter()
                .enumerate()
                .map(|(index, onto)| Touch {
                    resource: onto.resource,
                    through: Through::Onto(index),
                    used: match onto.over {
                        Over::Nothing => Use::DRAWN_INTO,
                        Over::WhatIsThere => Use::DRAWN_UPON,
                    },
                })
                .chain(depth.iter().map(|onto| {
                    let is_needed = onto.over == Over::WhatIsThere;

                    own(
                        "depth",
                        onto.resource,
                        Use::DEPTH_TESTED.and_what_is_there(is_needed),
                    )
                }))
                .chain(drawing.as_counted().into_iter().flat_map(|counted| {
                    [("draws", counted.draws), ("counts", counted.counts)]
                        .map(|(word, records)| own(word, records, Use::DRAWN_AS_WRITTEN))
                }))
                .collect(),
        };

        let after = self.after_what_was_bent.map(|bent| {
            let used = match self.does {
                Does::Build { .. } => Use::traced_at(at),
                _ => Use::bent_read_at(at),
            };

            own("bodies", bent, used)
        });

        bound.chain(done).chain(after).collect()
    }
}

impl Drawing<'_> {
    const fn as_counted(&self) -> Option<&AsCounted> {
        match self {
            Self::Indexed { as_counted, .. } => as_counted.as_ref(),
            Self::Flat(_) => None,
        }
    }

    fn draws_no_more_at_once_than(&self, limit: u32) -> Result<()> {
        match self.as_counted() {
            Some(counted) if counted.of.most > limit => {
                Err(Error::MoreIsCountedThanIsDrawnAtOnce {
                    most: counted.of.most,
                    limit,
                })
            }

            _ => Ok(()),
        }
    }

    fn stays_within_its_indices(&self) -> Result<()> {
        let Self::Indexed { indices, draws, .. } = self else {
            return Ok(());
        };
        let most = indices.bytes() / BYTES_OF_AN_INDEX;

        match draws
            .iter()
            .find(|draw| u64::from(draw.first_index) + u64::from(draw.indices) > most)
        {
            Some(past) => Err(Error::IndicesPastTheEnd {
                first_index: past.first_index,
                indices: past.indices,
            }),
            None => Ok(()),
        }
    }
}

fn usage_of(used: Use) -> vk::ImageUsageFlags {
    match used.layout {
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => vk::ImageUsageFlags::COLOR_ATTACHMENT,
        vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL => vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,

        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => vk::ImageUsageFlags::SAMPLED,
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL => vk::ImageUsageFlags::TRANSFER_SRC,

        vk::ImageLayout::GENERAL if used.access.contains(vk::AccessFlags2::SHADER_SAMPLED_READ) => {
            vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::SAMPLED
        }

        vk::ImageLayout::GENERAL => vk::ImageUsageFlags::STORAGE,
        _ => vk::ImageUsageFlags::empty(),
    }
}

fn usages(
    plan: &Plan<Shape>,
    works: &[Work<'_>],
    kept: &[(Version, &Kept)],
) -> Vec<vk::ImageUsageFlags> {
    let mut usages = vec![vk::ImageUsageFlags::empty(); plan.shapes.len()];

    for touch in plan.order.iter().flat_map(|pass| works[*pass].uses()) {
        if let Some(home) = plan.homes[touch.resource] {
            usages[home] |= usage_of(touch.used);
        }
    }

    for (version, _) in kept {
        if let Some(home) = plan.homes[version.resource()] {
            usages[home] |= WHAT_A_LATER_GRAPH_MAY_DO;
        }
    }

    usages
}

#[derive(Default)]
struct Barriers {
    images: Vec<vk::ImageMemoryBarrier2<'static>>,
    buffers: Vec<vk::BufferMemoryBarrier2<'static>>,
    memory: Vec<vk::MemoryBarrier2<'static>>,
}

impl Barriers {
    fn add(&mut self, place: Place, moved: Moved) {
        match place {
            Place::Image { raw, format, .. } => self.images.push(
                vk::ImageMemoryBarrier2::default()
                    .src_stage_mask(moved.from.0)
                    .src_access_mask(moved.from.1)
                    .dst_stage_mask(moved.to.0)
                    .dst_access_mask(moved.to.1)
                    .old_layout(moved.old)
                    .new_layout(moved.new)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .image(raw)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: format.map_or(vk::ImageAspectFlags::COLOR, Format::aspect),
                        ..WHOLE_COLOUR_IMAGE
                    }),
            ),
            Place::Buffer { raw, .. } => self.buffers.push(
                vk::BufferMemoryBarrier2::default()
                    .src_stage_mask(moved.from.0)
                    .src_access_mask(moved.from.1)
                    .dst_stage_mask(moved.to.0)
                    .dst_access_mask(moved.to.1)
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(raw)
                    .size(vk::WHOLE_SIZE),
            ),
            Place::Structure { .. } | Place::Bent => self.memory.push(
                vk::MemoryBarrier2::default()
                    .src_stage_mask(moved.from.0)
                    .src_access_mask(moved.from.1)
                    .dst_stage_mask(moved.to.0)
                    .dst_access_mask(moved.to.1),
            ),
        }
    }

    fn record(&self, device: &ash::Device, commands: vk::CommandBuffer) {
        if self.images.is_empty() && self.buffers.is_empty() && self.memory.is_empty() {
            return;
        }

        unsafe {
            device.cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default()
                    .image_memory_barriers(&self.images)
                    .buffer_memory_barriers(&self.buffers)
                    .memory_barriers(&self.memory),
            );
        }
    }
}

struct Given {
    buffer: vk::Buffer,
    address: vk::DeviceAddress,
    spans: Vec<(usize, usize, u64, u64)>,
}

impl Given {
    fn of(&self, pass: usize, index: usize) -> Option<vk::DescriptorBufferInfo> {
        self.spans
            .iter()
            .find(|(of, at, ..)| (*of, *at) == (pass, index))
            .map(|(_, _, offset, bytes)| vk::DescriptorBufferInfo {
                buffer: self.buffer,
                offset: *offset,
                range: *bytes,
            })
    }
}

impl Recorder {
    pub fn new(device: &Device) -> Result<Self> {
        let device = device.shared();
        let raw = device.raw();
        let pooled = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(device.family_of(Lane::Frames));

        let mut recorder = Self {
            pool: Vec::new(),
            flights: Vec::new(),
            next: 0,
            timed: Vec::new(),
            account: None,
            landed: Vec::new(),
            scratch_for_bends: None,
            commands: unsafe { raw.create_command_pool(&pooled, None) }
                .map_err(Op::CreatingACommandPool.failed())?,
            device: Arc::clone(device),
        };

        let allocated = vk::CommandBufferAllocateInfo::default()
            .command_pool(recorder.commands)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(FRAMES_IN_FLIGHT as u32);

        for commands in unsafe { raw.allocate_command_buffers(&allocated) }
            .map_err(Op::AllocatingCommandBuffers.failed())?
        {
            recorder.flights.push(Flight {
                commands,
                recorded_for: Submission::default(),
                sets: Sets::new(device),
                given: None,
                lands: Vec::new(),
                has_landed_in: Vec::new(),
                clock: Clock::new(device),
                account: None,
            });
        }

        Ok(recorder)
    }

    pub fn timed(&self) -> &[Timed] {
        &self.timed
    }

    pub const fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    pub fn waits_for_the_account_of_the_last(&mut self) -> Result<Option<Account>> {
        let last = (self.next + self.flights.len() - 1) % self.flights.len();
        let flight = &mut self.flights[last];

        self.device.wait_for(flight.recorded_for)?;

        let timed = flight.clock.read()?;

        Ok(flight.account.take().map(|account| account.timed(&timed)))
    }

    pub fn landed(&self) -> &[Landed] {
        &self.landed
    }

    pub fn run(&mut self, graph: Graph<'_>) -> Result<Ran> {
        let Graph {
            declared,
            works,
            frame,
            left,
            keeps,
            readings,
            is_accounted_for,
            wrong,
            bent: _,
        } = graph;

        let recorded = match wrong {
            Some(wrong) => Err(wrong),
            None => self.recorded(
                &declared,
                &works,
                frame.as_ref(),
                (&left, &keeps),
                is_accounted_for,
            ),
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

    fn home_for(&mut self, shape: Shape, usage: vk::ImageUsageFlags) -> Result<usize> {
        let free = self
            .pool
            .iter()
            .position(|pooled| !pooled.used && pooled.shape == shape && pooled.usage == usage);

        if let Some(free) = free {
            self.pool[free].used = true;

            return Ok(free);
        }

        let thing = match shape {
            Shape::Picture { format, size } => {
                Thing::Image(Image::new(&self.device, format, extent_of(size), usage)?)
            }

            Shape::Records { bytes } => Thing::Buffer(Buffer::new(
                &self.device,
                bytes,
                vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::TRANSFER_SRC
                    | vk::BufferUsageFlags::INDIRECT_BUFFER
                    | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS
                    | vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR,
                Memory::OnTheDevice,
            )?),
            Shape::Structure { most } => Thing::Structure(Top::new(&self.device, most)?),
            Shape::Bent => Thing::Bent,
        };
        let state = match shape {
            Shape::Bent => State::AFTER_ANYTHING,
            _ => State::UNWRITTEN,
        };

        self.pool.push(Pooled {
            shape,
            usage,
            thing,
            state,
            used: true,
        });

        Ok(self.pool.len() - 1)
    }

    fn taken_in(&mut self, kept: &Kept, shape: Shape) -> Result<usize> {
        let mut slot = kept.pooled.lock();

        let is_whole = slot.as_ref().is_some_and(|pooled| {
            pooled.shape == shape
                && match &pooled.thing {
                    Thing::Image(image) => image.is_of(&self.device),
                    Thing::Buffer(buffer) => buffer.is_of(&self.device),
                    Thing::Structure(top) => top.built.is_of(&self.device),
                    Thing::Bent => true,
                }
        });

        if !is_whole {
            return Err(Error::OfAnotherDevice);
        }

        self.pool.extend(slot.take());

        Ok(self.pool.len() - 1)
    }

    fn settled(&mut self, left: &[(usize, &Kept)], keeps: &[(usize, &Kept)]) {
        let mut pooled: Vec<Option<Pooled>> =
            mem::take(&mut self.pool).into_iter().map(Some).collect();
        let mut replaced = Vec::new();

        for (index, kept) in keeps {
            replaced.extend(mem::replace(
                &mut *kept.pooled.lock(),
                pooled[*index].take(),
            ));
        }

        for (index, kept) in left {
            let mut slot = kept.pooled.lock();

            if slot.is_none() {
                *slot = pooled[*index].take();
            }
        }

        self.pool = pooled
            .into_iter()
            .flatten()
            .chain(replaced)
            .filter(|pooled| pooled.used)
            .collect();
    }

    fn recorded(
        &mut self,
        declared: &Declared<Shape>,
        works: &[Work<'_>],
        frame: Option<&Frame<'_>>,
        (left, keeps): (&[Left<'_>], &[(Version, &Kept)]),
        is_accounted_for: bool,
    ) -> Result<Recorded> {
        let of_another_device = works.iter().any(|work| !work.is_of(&self.device))
            || frame.is_some_and(|frame| !frame.is_of(&self.device));

        if of_another_device {
            return Err(Error::OfAnotherDevice);
        }

        let plan = declared
            .plan()
            .map_err(|cycle| Error::PassesWaitOnEachOther {
                passes: cycle.passes.len(),
            })?;

        for pass in &plan.order {
            works[*pass].binds_what_its_program_declares()?;
        }

        let nothing_shown = declared
            .latest_of(THE_FRAME)
            .is_none_or(|shown| !shown.is_written());

        if frame.is_some() && nothing_shown {
            return Err(Error::NothingDrawnIntoTheFrame);
        }

        let flight = self.next;

        self.next = (flight + 1) % self.flights.len();

        let arrived = Instant::now();

        self.device.wait_for(self.flights[flight].recorded_for)?;

        let waited = arrived.elapsed();

        self.flights[flight].sets.start_over()?;
        self.timed = self.flights[flight].clock.read()?;
        self.account = self.flights[flight]
            .account
            .take()
            .map(|account| account.timed(&self.timed));
        self.landed = self.flights[flight].what_landed()?;

        for pooled in &mut self.pool {
            pooled.used = false;
        }

        let mut taken_in = Vec::with_capacity(left.len());

        let homed = self.homed(&plan, works, left, keeps, &mut taken_in);
        let recorded = homed.and_then(|homes| {
            let mut moves = is_accounted_for.then(Moves::default);

            let recorded = self.recorded_into(flight, &plan, works, frame, &homes, &mut moves)?;
            let account = moves.map(|moves| {
                Account::of(
                    declared,
                    &plan,
                    works,
                    &moves,
                    frame.map(|frame| size_of_extent(frame.extent())),
                    |resource| {
                        homes.of[resource].map(|home| Lies {
                            shape: self.pool[home].shape,
                            bytes: self.pool[home].thing.bytes(),
                        })
                    },
                )
            });

            Ok((
                Recorded {
                    account,
                    ..recorded
                },
                homes,
            ))
        });

        match recorded {
            Ok((recorded, homes)) => {
                let kept: Vec<(usize, &Kept)> = keeps
                    .iter()
                    .filter_map(|(version, kept)| Some((homes.of[version.resource()]?, *kept)))
                    .collect();

                self.settled(&taken_in, &kept);

                Ok(Recorded { waited, ..recorded })
            }

            Err(wrong) => {
                self.settled(&taken_in, &[]);

                Err(wrong)
            }
        }
    }

    fn homed<'k>(
        &mut self,
        plan: &Plan<Shape>,
        works: &[Work<'_>],
        left: &[Left<'k>],
        keeps: &[(Version, &Kept)],
        taken_in: &mut Vec<(usize, &'k Kept)>,
    ) -> Result<Homes> {
        let pooled = plan
            .shapes
            .iter()
            .zip(usages(plan, works, keeps))
            .map(|(shape, usage)| self.home_for(*shape, usage))
            .collect::<Result<Vec<usize>>>()?;
        let mut of: Vec<Option<usize>> = plan
            .homes
            .iter()
            .map(|home| home.map(|home| pooled[home]))
            .collect();

        for Left {
            version,
            kept,
            shape,
            ..
        } in left
        {
            let index = self.taken_in(kept, *shape)?;

            taken_in.push((index, *kept));
            of[version.resource()] = Some(index);
        }

        Ok(Homes { of })
    }

    fn given(&mut self, flight: usize, plan: &Plan<Shape>, works: &[Work<'_>]) -> Result<Given> {
        let limits = self.device.limits();
        let apart = limits
            .min_uniform_buffer_offset_alignment
            .max(limits.min_storage_buffer_offset_alignment)
            .max(BYTES_OF_AN_INSTANCE as u64);
        let mut spans = Vec::new();
        let mut written = Vec::new();
        let mut end = 0;

        let mut structured = Vec::new();

        for pass in &plan.order {
            if let Does::Build {
                standing: Standing::Written { of, .. },
                ..
            } = &works[*pass].does
            {
                of.iter()
                    .try_for_each(|bottoms| bottoms.stand_on(&self.device))?;
            }

            if let Does::Build {
                standing: Standing::Given(instances),
                ..
            } = &works[*pass].does
            {
                let bytes = instances
                    .iter()
                    .map(|instance| instance.written_for(&self.device))
                    .collect::<Result<Vec<_>>>()?
                    .concat();
                let length = (bytes.len() as u64).max(1);

                spans.push((*pass, THE_INSTANCES, end, length));
                structured.push((end, bytes));
                end = (end + length).next_multiple_of(apart);
            }

            for (index, (_, bound)) in works[*pass].bound.iter().enumerate() {
                if let Bound::Bytes(bytes) = bound {
                    let length = bytes.0.len() as u64;

                    if length == 0 {
                        return Err(Error::NoRecords);
                    }

                    if let Some((_, at)) = written
                        .iter()
                        .find(|(earlier, _): &&(&Shared, u64)| earlier.is(bytes))
                    {
                        spans.push((*pass, index, *at, length));

                        continue;
                    }

                    spans.push((*pass, index, end, length));
                    written.push((bytes, end));
                    end = (end + length).next_multiple_of(apart);
                }
            }
        }

        let flight = &mut self.flights[flight];

        if flight.given.as_ref().is_some_and(|given| {
            given.bytes() > LEAST_GIVEN_UP && given.bytes() / SO_MANY_TIMES_TOO_LARGE >= end
        }) {
            flight.given = None;
        }

        if end > flight.given.as_ref().map_or(0, Buffer::bytes) {
            flight.given = Some(Buffer::new(
                &self.device,
                end.next_power_of_two(),
                vk::BufferUsageFlags::UNIFORM_BUFFER
                    | vk::BufferUsageFlags::STORAGE_BUFFER
                    | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS
                    | vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR,
                Memory::OnTheDeviceWrittenByTheHost,
            )?);
        }

        if let Some(buffer) = &mut flight.given {
            for (bytes, at) in written {
                buffer.write(at, &bytes.0)?;
            }

            for (at, bytes) in &structured {
                buffer.write(*at, bytes)?;
            }
        }

        Ok(Given {
            buffer: flight
                .given
                .as_ref()
                .map_or(vk::Buffer::null(), Buffer::raw),
            address: flight.given.as_ref().map_or(0, Buffer::address),
            spans,
        })
    }

    fn filled(
        &self,
        pass: usize,
        work: &Work<'_>,
        homes: &Homes,
        given: &Given,
    ) -> Vec<(Binding, Filled)> {
        let place_of = |resource: usize| homes.of[resource].map(|home| self.pool[home].place());

        work.bound
            .iter()
            .enumerate()
            .filter_map(|(index, (binding, bound))| {
                let filled = match bound {
                    Bound::Sampled(resource) | Bound::Stored { into: resource, .. } => {
                        let Place::Image { view, .. } = place_of(*resource)? else {
                            return None;
                        };
                        let layout = match bound {
                            Bound::Stored { .. } => vk::ImageLayout::GENERAL,
                            _ => vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        };

                        Filled::Image(
                            vk::DescriptorImageInfo::default()
                                .image_view(view)
                                .image_layout(layout),
                        )
                    }

                    Bound::RecordsRead(resource) | Bound::RecordsWritten { into: resource, .. } => {
                        let Place::Buffer { raw, bytes } = place_of(*resource)? else {
                            return None;
                        };

                        Filled::Buffer(vk::DescriptorBufferInfo {
                            buffer: raw,
                            offset: 0,
                            range: bytes,
                        })
                    }

                    Bound::Bytes(_) => Filled::Buffer(given.of(pass, index)?),

                    Bound::Heap(heap) | Bound::HeapWritten(heap) => {
                        Filled::Buffer(vk::DescriptorBufferInfo {
                            buffer: heap.buffer().raw(),
                            offset: 0,
                            range: heap.bytes(),
                        })
                    }

                    Bound::Ledger(ledger) => Filled::Buffer(vk::DescriptorBufferInfo {
                        buffer: ledger.buffer().raw(),
                        offset: 0,
                        range: ledger.bytes(),
                    }),

                    Bound::Traced(resource) => {
                        let Place::Structure { raw } = place_of(*resource)? else {
                            return None;
                        };

                        Filled::Structure(raw)
                    }

                    Bound::Sampler(sampler) => Filled::Image(
                        vk::DescriptorImageInfo::default().sampler(self.device.sampler(*sampler)),
                    ),
                };

                Some((*binding, filled))
            })
            .collect()
    }

    fn recorded_into(
        &mut self,
        flight: usize,
        plan: &Plan<Shape>,
        works: &[Work<'_>],
        frame: Option<&Frame<'_>>,
        homes: &Homes,
        moves: &mut Option<Moves>,
    ) -> Result<Recorded> {
        let given = self.given(flight, plan, works)?;
        let mut pictured = frame.map(|frame| Pictured {
            place: Place::Image {
                raw: frame.image(),
                view: frame.view(),
                format: None,
                extent: frame.extent(),
            },
            state: State::ACQUIRED,
        });
        let mut read_into = Vec::new();
        let mut lands = Vec::new();

        let raw = self.device.raw().clone();
        let commands = self.flights[flight].commands;
        let begun = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        unsafe {
            raw.reset_command_buffer(commands, vk::CommandBufferResetFlags::empty())
                .and_then(|()| raw.begin_command_buffer(commands, &begun))
        }
        .map_err(Op::RecordingCommands.failed())?;

        self.flights[flight]
            .clock
            .starts(commands, plan.order.len())?;

        for pass in &plan.order {
            let work = &works[*pass];

            self.reached(commands, work, homes, pictured.as_mut(), moves.as_mut());

            let mut bound = Vec::new();

            if let Some(laid) = work.laid() {
                let filled = self.filled(*pass, work, homes, &given);

                bound = self.flights[flight].sets.filled(laid, &filled)?;
                laid.bind(commands, &bound, &work.pushed);
            }

            let place_of = |resource: usize| match homes.of[resource] {
                Some(home) => Some(self.pool[home].place()),
                None => pictured.as_ref().map(|pictured| pictured.place),
            };

            match &work.does {
                Does::Fill { into, pipeline } => {
                    let Some(Place::Image { view, extent, .. }) = place_of(*into) else {
                        continue;
                    };
                    let drawn_into = [vk::RenderingAttachmentInfo::default()
                        .image_view(view)
                        .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                        .load_op(vk::AttachmentLoadOp::DONT_CARE)
                        .store_op(vk::AttachmentStoreOp::STORE)];

                    let rendered = vk::RenderingInfo::default()
                        .render_area(vk::Rect2D {
                            offset: vk::Offset2D::default(),
                            extent,
                        })
                        .layer_count(1)
                        .color_attachments(&drawn_into);

                    unsafe { raw.cmd_begin_rendering(commands, &rendered) };

                    pipeline.fill(commands, extent);

                    unsafe { raw.cmd_end_rendering(commands) };
                }

                Does::Raster {
                    pipeline,
                    drawing,
                    onto,
                    depth,
                } => {
                    let targets = Targets::of(onto, depth.as_ref(), &place_of)
                        .filter(|targets| pipeline.draws_into(&targets.formats, targets.depth_of))
                        .ok_or(Error::DrawsIntoOthers)?;

                    drawing.stays_within_its_indices()?;
                    drawing
                        .draws_no_more_at_once_than(self.device.limits().max_draw_indirect_count)?;
                    targets.begin(&raw, commands);

                    match drawing {
                        Drawing::Indexed {
                            indices,
                            draws,
                            as_counted,
                        } => {
                            let counted = as_counted.as_ref().and_then(|counted| {
                                match [counted.draws, counted.counts].map(&place_of) {
                                    [
                                        Some(Place::Buffer { raw: draws, .. }),
                                        Some(Place::Buffer { raw: counts, .. }),
                                    ] => Some(([draws, counts], counted.of)),

                                    _ => None,
                                }
                            });

                            pipeline.draw(commands, targets.extent, (indices, draws), counted);
                        }

                        Drawing::Flat(draws) => {
                            pipeline.draw_flat(commands, targets.extent, draws);
                        }
                    }

                    unsafe { raw.cmd_end_rendering(commands) };
                }

                Does::Build { into, standing } => {
                    let thing_of =
                        |resource: usize| homes.of[resource].map(|home| &self.pool[home].thing);
                    let from = match standing {
                        Standing::Given(instances) => given.of(*pass, THE_INSTANCES).map(|at| {
                            (
                                given.address + at.offset,
                                u32::try_from(instances.len()).unwrap_or(u32::MAX),
                            )
                        }),

                        Standing::Written { records, count, .. } => match thing_of(*records) {
                            Some(Thing::Buffer(buffer)) => Some((buffer.address(), *count)),
                            _ => None,
                        },
                    };

                    if let Some(Thing::Structure(top)) = thing_of(*into)
                        && let Some((address, count)) = from
                    {
                        top.build(commands, address, count);
                    }
                }

                Does::Compute { pipeline, over } => self.dispatched(commands, pipeline, *over)?,

                Does::Bend {
                    pipeline, bends, ..
                } => self.bent(commands, pipeline, &bound, bends)?,

                Does::Upscale(upscales) => {
                    let image_of = |resource: usize| match place_of(resource) {
                        Some(Place::Image { raw, .. }) => Ok(raw),
                        _ => Err(Error::NotUpscaledFrom),
                    };
                    let handed = Handed {
                        light: image_of(upscales.light)?,
                        depth: image_of(upscales.depth)?,
                        motion: image_of(upscales.motion)?,
                        output: image_of(upscales.into)?,
                        rendered: upscales.rendered,
                        shown: upscales.shown,
                    };

                    upscales
                        .with
                        .record(commands, &handed, &upscales.upscaled)?;
                }

                Does::Read { from, into } => {
                    let Some(home) = homes.of[*from] else {
                        continue;
                    };
                    let bytes = self.pool[home].shape.bytes();
                    let buffer = match into {
                        ReadInto::WhatRan(_) => read_back_into(&self.device, bytes)?,

                        ReadInto::WhatLands { .. } => {
                            self.flights[flight].lands_in(&self.device, bytes)?
                        }
                    };

                    copied(&raw, commands, self.pool[home].place(), &buffer);

                    match into {
                        ReadInto::WhatRan(reading) => read_into.push((*reading, buffer)),
                        ReadInto::WhatLands { named } => lands.push((*named, buffer)),
                    }
                }
            }

            self.flights[flight].clock.passed(commands, work.name());
        }

        if let Some(Pictured { place, state }) = &mut pictured
            && let Some(moved) = state.moved_to(Use::PRESENTED)
        {
            let mut barriers = Barriers::default();

            if let Some(moves) = moves {
                moves.presented = Some(moved);
            }

            barriers.add(*place, moved);
            barriers.record(&raw, commands);
        }

        unsafe { raw.end_command_buffer(commands) }.map_err(Op::RecordingCommands.failed())?;

        Ok(Recorded {
            flight,
            read_into,
            lands,
            account: None,
            passes: plan.order.len(),
            images: plan.shapes.len(),
            waited: Duration::ZERO,
        })
    }

    fn dispatched(
        &self,
        commands: vk::CommandBuffer,
        pipeline: &Compute,
        over: Size,
    ) -> Result<()> {
        let [across, down] = pipeline.groups_over(over);
        let [most_across, most_down, _] = self.device.limits().max_compute_work_group_count;

        let is_computed = (1..=most_across).contains(&across) && (1..=most_down).contains(&down);

        if !is_computed {
            return Err(Error::NotComputedOver {
                width: over.width,
                height: over.height,
            });
        }

        unsafe {
            self.device.raw().cmd_dispatch(commands, across, down, 1);
        }

        Ok(())
    }

    fn scratch_for(&mut self, bytes: u64) -> Result<vk::DeviceAddress> {
        let scratch = match self.scratch_for_bends.take() {
            Some(scratch) if scratch.bytes() >= bytes + self.device.scratch_alignment() => scratch,
            _ => scratch_of(&self.device, bytes.next_power_of_two())?,
        };

        Ok(aligned_for_scratch(
            &self.device,
            self.scratch_for_bends.insert(scratch),
        ))
    }

    fn bent(
        &mut self,
        commands: vk::CommandBuffer,
        pipeline: &Compute,
        sets: &[vk::DescriptorSet],
        bends: &[Bend<'_>],
    ) -> Result<()> {
        if bends.iter().any(|bend| !bend.of.fits_over(&bend.into)) {
            return Err(Error::BentIntoTooLittle);
        }

        for bend in bends {
            pipeline.laid().bind(commands, sets, &bend.pushed);
            self.dispatched(commands, pipeline, bend.over)?;
        }

        let built_from_what_was_bent = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR)
            .dst_access_mask(vk::AccessFlags2::SHADER_READ)];

        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().memory_barriers(&built_from_what_was_bent),
            );
        }

        let most_refitted = bends
            .iter()
            .enumerate()
            .filter_map(|(index, bend)| Some((bend.of.refitted()?, index)))
            .max()
            .filter(|(refitted, _)| *refitted >= MOST_REFITS)
            .map(|(_, index)| index);
        let mut at = self.scratch_for(bends.iter().map(|bend| bend.of.scratch()).sum())?;

        for (index, bend) in bends.iter().enumerate() {
            let from_nothing = bend.of.refitted().is_none() || most_refitted == Some(index);

            bend.of.record(commands, &bend.into, at, from_nothing);
            at += bend.of.scratch();
        }

        Ok(())
    }

    fn reached(
        &mut self,
        commands: vk::CommandBuffer,
        work: &Work<'_>,
        homes: &Homes,
        mut pictured: Option<&mut Pictured>,
        moves: Option<&mut Moves>,
    ) {
        let mut barriers = Barriers::default();
        let mut noted = moves.is_some().then(Vec::new);

        for Touch { resource, used, .. } in work.uses() {
            let (place, state) = match homes.of[resource] {
                Some(home) => {
                    let pooled = &mut self.pool[home];

                    (pooled.place(), &mut pooled.state)
                }

                None => match pictured.as_deref_mut() {
                    Some(pictured) => (pictured.place, &mut pictured.state),
                    None => continue,
                },
            };

            let moved = state.moved_to(used);

            if let Some(noted) = &mut noted {
                noted.push(moved);
            }

            if let Some(moved) = moved {
                barriers.add(place, moved);
            }
        }

        barriers.record(self.device.raw(), commands);

        if let Some((moves, noted)) = moves.zip(noted) {
            moves.of_a_pass.push(noted);
        }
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
            lands,
            account,
            passes,
            images,
            waited,
        } = recorded;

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

        let submission = self.device.submit(
            Lane::Frames,
            self.flights[flight].commands,
            &waited_for,
            &signalled,
        )?;

        self.flights[flight].recorded_for = submission;
        self.flights[flight].lands = lands;
        self.flights[flight].account = account;

        let presented = frame.map(Frame::present).transpose();
        let read = self.read_back(submission, &read_into, readings);

        Ok(Ran {
            waited,
            presented: presented?,
            read: read?,
            passes,
            images,
        })
    }

    fn read_back(
        &self,
        submission: Submission,
        read_into: &[(usize, Buffer)],
        readings: usize,
    ) -> Result<Vec<Vec<u8>>> {
        let mut read = vec![Vec::new(); readings];

        if read_into.is_empty() {
            return Ok(read);
        }

        self.device.wait_for(submission)?;

        for (reading, buffer) in read_into {
            read[*reading] = buffer.read()?;
        }

        Ok(read)
    }
}

struct Targets {
    formats: Vec<vk::Format>,
    depth_of: vk::Format,
    extent: vk::Extent2D,
    views: Vec<(vk::ImageView, Over)>,
    depth: Option<(vk::ImageView, Over)>,
}

impl Targets {
    fn of(
        onto: &[Onto],
        depth: Option<&Onto>,
        place_of: &impl Fn(usize) -> Option<Place>,
    ) -> Option<Self> {
        let mut extents = Vec::new();

        let mut viewed = |onto: &Onto| match place_of(onto.resource)? {
            Place::Image {
                view,
                format,
                extent,
                ..
            } => {
                extents.push(extent);

                Some((format.map(Format::in_vulkan)?, (view, onto.over)))
            }

            _ => None,
        };

        let (formats, views) = onto
            .iter()
            .map(&mut viewed)
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .unzip();
        let (depth_of, depth) = match depth {
            Some(depth) => {
                let (format, depth) = viewed(depth)?;

                (format, Some(depth))
            }

            None => (vk::Format::UNDEFINED, None),
        };
        let extent = *extents.first()?;

        extents
            .iter()
            .all(|other| *other == extent)
            .then_some(Self {
                formats,
                depth_of,
                extent,
                views,
                depth,
            })
    }

    fn begin(&self, raw: &ash::Device, commands: vk::CommandBuffer) {
        let attached = |(view, over): &(vk::ImageView, Over), layout| {
            vk::RenderingAttachmentInfo::default()
                .image_view(*view)
                .image_layout(layout)
                .load_op(match over {
                    Over::Nothing => vk::AttachmentLoadOp::CLEAR,
                    Over::WhatIsThere => vk::AttachmentLoadOp::LOAD,
                })
                .store_op(vk::AttachmentStoreOp::STORE)
        };
        let colours: Vec<_> = self
            .views
            .iter()
            .map(|view| attached(view, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL))
            .collect();
        let depth = self
            .depth
            .as_ref()
            .map(|view| attached(view, vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL));
        let rendered = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: self.extent,
            })
            .layer_count(1)
            .color_attachments(&colours);
        let rendered = match &depth {
            Some(depth) => rendered.depth_attachment(depth),
            None => rendered,
        };

        unsafe { raw.cmd_begin_rendering(commands, &rendered) };
    }
}

fn copied(raw: &ash::Device, commands: vk::CommandBuffer, from: Place, into: &Buffer) {
    match from {
        Place::Image {
            raw: image,
            format,
            extent,
            ..
        } => {
            let region = [vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: format.map_or(vk::ImageAspectFlags::COLOR, Format::aspect),
                    ..ONE_LAYER
                })
                .image_extent(extent.into())];

            unsafe {
                raw.cmd_copy_image_to_buffer(
                    commands,
                    image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    into.raw(),
                    &region,
                );
            }
        }

        Place::Structure { .. } | Place::Bent => {}

        Place::Buffer { raw: buffer, bytes } => {
            let region = [vk::BufferCopy::default().size(bytes)];

            unsafe { raw.cmd_copy_buffer(commands, buffer, into.raw(), &region) };
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.device.wait_until_idle().ok();

        unsafe { self.device.raw().destroy_command_pool(self.commands, None) };
    }
}
