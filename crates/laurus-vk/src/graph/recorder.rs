use std::{
    collections::BTreeSet,
    iter, mem,
    sync::Arc,
    time::{Duration, Instant},
};

use ash::vk;
use laurus_core::{are_spans_recorded, span, waiting};
use laurus_platform::Size;
use parking_lot::Mutex;

use super::{
    AsCounted, BYTES_OF_A_COUNT, Bend, Bound, Clip, Clock, Counted, Does, Drawing, Graph, Left,
    Measured, Onto, Over, ReadInto, Reading, Shared, Standing, THE_FRAME, Timed, Work,
    account::{Account, Lies, Moves},
    placing::{Extent, Lying, Placing, Wanted},
    plan::{Declared, Lived, Plan, Version},
    state::{Done, Moved, State, UNDONE, Use},
    trail::Trail,
};
use crate::{
    binding::{Filled, Laid, Sets, is_the_devices_own},
    device::{self, Device},
    error::{Error, Memory, Op, Result},
    format::Format,
    memory::{Buffer, HeldFor, Image, Needed, Stretch, WHOLE_COLOUR_IMAGE},
    pipeline::{Compute, clipped},
    queue::{Lane, Submission},
    shader::{Binding, Kind},
    structure::{
        BYTES_OF_AN_INSTANCE, Built, HOLDS_A_STRUCTURE, IS_SCRATCH, aligned_for_scratch, build_top,
        bytes_of_scratch, sizes_of_a_top,
    },
    swapchain::{Frame, NOTHING_DRAWN, Presented},
    upscaled::{Between, Handed, Lent, Takes},
};

const FRAMES_IN_FLIGHT: usize = 2;
const MOST_REFITS: u32 = 24;
const THE_INSTANCES: usize = usize::MAX;
const LEAST_GIVEN_UP: u64 = 16 << 20;
const SO_MANY_TIMES_TOO_LARGE: u64 = 8;
const RUNS_A_PLACE_OUTLIVES_ITS_USE: u32 = 16;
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
const SPOILT: Done = (
    vk::PipelineStageFlags2::ALL_TRANSFER,
    vk::AccessFlags2::TRANSFER_WRITE,
);
const WHAT_A_LATER_GRAPH_MAY_DO: vk::ImageUsageFlags = vk::ImageUsageFlags::from_raw(
    vk::ImageUsageFlags::SAMPLED.as_raw() | vk::ImageUsageFlags::TRANSFER_SRC.as_raw(),
);
const HOLDS_RECORDS: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::TRANSFER_SRC.as_raw()
        | vk::BufferUsageFlags::INDIRECT_BUFFER.as_raw()
        | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS.as_raw()
        | vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR.as_raw(),
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Picture { format: Format, size: Size },
    Records { bytes: u64 },
    Structure { most: u32 },
    ScratchToBuild { most: u32 },
    ScratchToBend { bytes: u64 },
    Bent,
}

impl Shape {
    fn bytes(self) -> u64 {
        match self {
            Self::Picture { format, size } => format.bytes_of(size),

            Self::Records { bytes } => bytes,

            Self::Structure { .. }
            | Self::ScratchToBuild { .. }
            | Self::ScratchToBend { .. }
            | Self::Bent => 0,
        }
    }

    fn as_a_buffer(self, device: &device::Shared) -> Option<(u64, vk::BufferUsageFlags)> {
        match self {
            Self::Records { bytes } => Some((bytes, HOLDS_RECORDS)),

            Self::Structure { most } => {
                Some((sizes_of_a_top(device, most).structure, HOLDS_A_STRUCTURE))
            }

            Self::ScratchToBuild { most } => Some((
                bytes_of_scratch(device, sizes_of_a_top(device, most).scratch),
                IS_SCRATCH,
            )),

            Self::ScratchToBend { bytes } => Some((bytes_of_scratch(device, bytes), IS_SCRATCH)),
            Self::Picture { .. } | Self::Bent => None,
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
    Structure(Built),
    Bent,
}

impl Thing {
    fn new(
        device: &Arc<device::Shared>,
        shape: Shape,
        usage: vk::ImageUsageFlags,
        laid: Option<(&Arc<Stretch>, u64)>,
    ) -> Result<Self> {
        if let Shape::Picture { format, size } = shape {
            let extent = extent_of(size);

            return Ok(Self::Image(match laid {
                Some((stretch, at)) => Image::upon(stretch, at, format, extent, usage)?,
                None => Image::new(device, format, extent, usage, HeldFor::Apart)?,
            }));
        }

        let Some((bytes, holds)) = shape.as_a_buffer(device) else {
            return Ok(Self::Bent);
        };

        let buffer = match laid {
            Some((stretch, at)) => Buffer::upon(stretch, at, bytes, holds)?,
            None => Buffer::new(device, bytes, holds, (Memory::OnTheDevice, HeldFor::Apart))?,
        };

        Ok(match shape {
            Shape::Structure { .. } => Self::Structure(Built::within(
                buffer,
                vk::AccelerationStructureTypeKHR::TOP_LEVEL,
            )?),
            _ => Self::Buffer(buffer),
        })
    }

    fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        match self {
            Self::Image(image) => image.is_of(device),
            Self::Buffer(buffer) => buffer.is_of(device),
            Self::Structure(built) => built.is_of(device),
            Self::Bent => true,
        }
    }

    fn bytes(&self) -> u64 {
        match self {
            Self::Image(image) => image.bytes(),
            Self::Buffer(buffer) => buffer.bytes(),
            Self::Structure(built) => built.bytes(),
            Self::Bent => 0,
        }
    }
}

struct Pooled {
    shape: Shape,
    usage: vk::ImageUsageFlags,
    thing: Thing,
    state: State,
    laid: Option<(Lying, Needed)>,
    until: Option<usize>,
    idle_for: u32,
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

    pub fn holds_a_picture_of(&self, size: Size, format: Format) -> bool {
        self.holds(Shape::Picture { format, size })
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
            (Thing::Structure(built), _) => Place::Structure { raw: built.raw() },
            (Thing::Bent, _) => Place::Bent,
        }
    }

    fn bytes(&self) -> u64 {
        self.laid
            .map_or_else(|| self.thing.bytes(), |(lying, _)| lying.bytes)
    }

    fn is_worth_holding(&mut self) -> bool {
        self.idle_for = match self.until {
            Some(_) => 0,
            None => self.idle_for + 1,
        };

        self.until.is_some()
            || (self.laid.is_some() && self.idle_for <= RUNS_A_PLACE_OUTLIVES_ITS_USE)
    }
}

struct Footing {
    states: Vec<State>,
    trails: Vec<Trail>,
}

struct Trodden {
    memory: Arc<Stretch>,
    trail: Trail,
    whole: Option<Buffer>,
}

impl Trodden {
    fn spoil(&mut self, commands: vk::CommandBuffer, lying: Lying, with: u32) -> Result<()> {
        let mut barriers = Barriers::default();

        let whole = match self.whole.take() {
            Some(whole) => whole,
            None => Buffer::upon(
                &self.memory,
                0,
                self.memory.bytes(),
                vk::BufferUsageFlags::TRANSFER_DST,
            )?,
        };
        let raw = whole.device().raw();

        barriers.over_all_memory(self.trail.over(lying), SPOILT);
        barriers.record(raw, commands);

        unsafe {
            raw.cmd_fill_buffer(commands, whole.raw(), lying.offset, lying.bytes, with);
        }

        self.trail.marks(lying, SPOILT);
        self.whole = Some(whole);

        Ok(())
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
    made_anew: usize,
    waited: Duration,
}

#[derive(Debug)]
pub struct Ran {
    run: u64,
    waited: Duration,
    presented: Option<Presented>,
    read: Vec<Vec<u8>>,
    passes: usize,
    images: usize,
    made_anew: usize,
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
    pub const fn run(&self) -> u64 {
        self.run
    }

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

    pub const fn made_anew(&self) -> usize {
        self.made_anew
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
    stretches: Vec<Trodden>,
    spoiled_with: Option<u32>,
    flights: Vec<Flight>,
    next: usize,
    measured: Measured,
    runs: u64,
    account: Option<Account>,
    landed: Vec<Landed>,
    commands: vk::CommandPool,
    device: Arc<device::Shared>,
}

struct Living {
    resource: usize,
    shape: Shape,
    usage: vk::ImageUsageFlags,
    lived: Lived,
    is_kept: bool,
}

struct Homes {
    of: Vec<Option<usize>>,
    places: usize,
    made_anew: usize,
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
        (Memory::ReadByTheHost, HeldFor::Staging),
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
            Does::Bend { bends, .. } => bends.iter().all(|bend| {
                bend.of.is_none_or(|of| of.is_of(device)) && bend.into.heap().is_of(device)
            }),
            Does::Upscale(upscales) => upscales.with.is_of(device),
            Does::Generate(generates) => generates.with.is_of(device),
            _ => true,
        };

        bound && indexed && self.laid().is_none_or(|laid| laid.is_of(device))
    }

    pub(super) fn name(&self) -> &'static str {
        match &self.does {
            Does::Read { .. } => "read",
            Does::Build { .. } => "build",
            Does::Upscale(_) => "upscaled",
            Does::Generate(_) => "generated",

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

    fn laid(&self) -> Option<&Laid> {
        match &self.does {
            Does::Fill { pipeline, .. } => Some(pipeline.laid()),
            Does::Compute { pipeline, .. }
            | Does::ComputeAsWritten { pipeline, .. }
            | Does::Bend { pipeline, .. } => Some(pipeline.laid()),
            Does::Raster { pipeline, .. } => Some(pipeline.laid()),
            Does::Read { .. } | Does::Build { .. } | Does::Upscale(_) | Does::Generate(_) => None,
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
            .filter(|wanted| !is_the_devices_own(wanted, declared))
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

    fn shaders_run_at(&self) -> vk::PipelineStageFlags2 {
        match &self.does {
            Does::Compute { pipeline, .. } => pipeline.runs_at(),

            Does::ComputeAsWritten { .. }
            | Does::Bend { .. }
            | Does::Upscale(_)
            | Does::Generate(_) => vk::PipelineStageFlags2::COMPUTE_SHADER,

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

            Does::Build {
                into,
                scratch,
                standing,
            } => {
                let built = [
                    own("structure", *into, Use::BUILT),
                    own("scratch", *scratch, Use::BUILT),
                ];

                match standing {
                    Standing::Given(_) => built.into(),

                    Standing::Written { records, .. } => {
                        iter::once(own("standing", *records, Use::BUILT_FROM))
                            .chain(built)
                            .collect()
                    }
                }
            }

            Does::Bend { into, scratch, .. } => vec![
                own("bodies", *into, Use::BENT),
                own("scratch", *scratch, Use::BUILT),
            ],
            Does::Compute { .. } => Vec::new(),

            Does::ComputeAsWritten { groups, .. } => {
                vec![own("groups", *groups, Use::DRAWN_AS_WRITTEN)]
            }

            Does::Upscale(upscales) => {
                let handed_in = match upscales.with.takes() {
                    Takes::InGeneral => Use::HANDED_OVER,
                    Takes::ToBeSampled => Use::sampled_at(vk::PipelineStageFlags2::COMPUTE_SHADER),
                };

                vec![
                    own("light", upscales.light, handed_in),
                    own("depth", upscales.depth, handed_in),
                    own("motion", upscales.motion, handed_in),
                    own(
                        "shown",
                        upscales.into,
                        Use::HANDED_OVER.and_what_is_there(false),
                    ),
                ]
            }

            Does::Generate(generates) => vec![
                own("shown", generates.shown, Use::HANDED_OVER_TO_COPY),
                own("depth", generates.depth, Use::HANDED_OVER),
                own("motion", generates.motion, Use::HANDED_OVER),
                own(
                    "generated",
                    generates.into,
                    Use::HANDED_OVER_TO_COPY.and_what_is_there(false),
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
        let past = self
            .as_counted()
            .into_iter()
            .flat_map(|counted| &counted.each)
            .find(|counted| counted.most > limit);

        match past {
            Some(Counted { most, .. }) => {
                Err(Error::MoreIsCountedThanIsDrawnAtOnce { most: *most, limit })
            }

            None => Ok(()),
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

        vk::ImageLayout::GENERAL => [
            (
                vk::AccessFlags2::SHADER_SAMPLED_READ,
                vk::ImageUsageFlags::SAMPLED,
            ),
            (
                vk::AccessFlags2::TRANSFER_READ,
                vk::ImageUsageFlags::TRANSFER_SRC,
            ),
            (
                vk::AccessFlags2::TRANSFER_WRITE,
                vk::ImageUsageFlags::TRANSFER_DST,
            ),
        ]
        .into_iter()
        .filter(|(access, _)| used.access.contains(*access))
        .fold(vk::ImageUsageFlags::STORAGE, |usage, (_, also)| {
            usage | also
        }),
        _ => vk::ImageUsageFlags::empty(),
    }
}

fn usages(plan: &Plan, works: &[Work<'_>], kept: &[(Version, &Kept)]) -> Vec<vk::ImageUsageFlags> {
    let mut usages = vec![vk::ImageUsageFlags::empty(); plan.lives.len()];

    for touch in plan.order.iter().flat_map(|pass| works[*pass].uses()) {
        usages[touch.resource] |= usage_of(touch.used);
    }

    for pass in &plan.order {
        if let Does::Upscale(upscales) = &works[*pass].does {
            usages[upscales.light] |= vk::ImageUsageFlags::TRANSFER_SRC;
            usages[upscales.into] |= vk::ImageUsageFlags::TRANSFER_DST;
        }
    }

    for (version, _) in kept {
        usages[version.resource()] |= WHAT_A_LATER_GRAPH_MAY_DO;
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
            Place::Structure { .. } | Place::Bent => self.over_all_memory(moved.from, moved.to),
        }
    }

    fn over_all_memory(&mut self, from: Done, to: Done) {
        self.memory.push(
            vk::MemoryBarrier2::default()
                .src_stage_mask(from.0)
                .src_access_mask(from.1)
                .dst_stage_mask(to.0)
                .dst_access_mask(to.1),
        );
    }

    fn take_over(&mut self, place: Place, moved: Moved) {
        let writes_through_other_things = moved.from != UNDONE;
        let is_of_all_memory = matches!(place, Place::Structure { .. } | Place::Bent);

        self.add(place, moved);

        if writes_through_other_things && !is_of_all_memory {
            self.over_all_memory(moved.from, moved.to);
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
            stretches: Vec::new(),
            spoiled_with: None,
            flights: Vec::new(),
            next: 0,
            measured: Measured::default(),
            runs: 0,
            account: None,
            landed: Vec::new(),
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

    pub const fn spoils_what_is_taken_over(&mut self, with: Option<u32>) {
        self.spoiled_with = with;
    }

    pub fn timed(&self) -> &[Timed] {
        &self.measured.passes
    }

    pub const fn measured(&self) -> &Measured {
        &self.measured
    }

    pub const fn account(&self) -> Option<&Account> {
        self.account.as_ref()
    }

    pub fn waits_for_the_account_of_the_last(&mut self) -> Result<Option<Account>> {
        let last = (self.next + self.flights.len() - 1) % self.flights.len();
        let flight = &mut self.flights[last];

        self.device.wait_for(flight.recorded_for)?;

        let measured = flight.clock.read(None)?;

        Ok(flight
            .account
            .take()
            .map(|account| account.timed(&measured.passes)))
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

    fn home_apart(
        &mut self,
        shape: Shape,
        usage: vk::ImageUsageFlags,
        lived: Lived,
    ) -> Result<usize> {
        let free = self.pool.iter().position(|pooled| {
            pooled.laid.is_none()
                && pooled.shape == shape
                && pooled.usage == usage
                && pooled.until.is_none_or(|until| until < lived.first)
        });

        match free {
            Some(free) => self.pool[free].until = Some(lived.last),

            None => self.pool.push(Pooled {
                shape,
                usage,
                thing: Thing::new(&self.device, shape, usage, None)?,
                state: match shape {
                    Shape::Bent => State::AFTER_ANYTHING,
                    _ => State::UNWRITTEN,
                },
                laid: None,
                until: Some(lived.last),
                idle_for: 0,
            }),
        }

        Ok(free.unwrap_or(self.pool.len() - 1))
    }

    fn home_laid(
        &mut self,
        shape: Shape,
        usage: vk::ImageUsageFlags,
        lived: Lived,
        (lying, needed): (Lying, Needed),
    ) -> Result<usize> {
        let there = self.pool.iter().position(|pooled| {
            pooled.laid.is_some_and(|(laid, _)| laid == lying)
                && pooled.shape == shape
                && pooled.usage == usage
        });

        match there {
            Some(there) => self.pool[there].until = Some(lived.last),

            None => {
                let stretch = &self.stretches[lying.stretch].memory;

                self.pool.push(Pooled {
                    shape,
                    usage,
                    thing: Thing::new(&self.device, shape, usage, Some((stretch, lying.offset)))?,
                    state: State::UNWRITTEN,
                    laid: Some((lying, needed)),
                    until: Some(lived.last),
                    idle_for: 0,
                });
            }
        }

        Ok(there.unwrap_or(self.pool.len() - 1))
    }

    fn needs(&self, shape: Shape, usage: vk::ImageUsageFlags) -> Result<Option<Needed>> {
        let known = self
            .pool
            .iter()
            .filter(|pooled| pooled.shape == shape && pooled.usage == usage)
            .find_map(|pooled| Some(pooled.laid?.1));

        if known.is_some() {
            return Ok(known);
        }

        if let Shape::Picture { format, size } = shape {
            return Image::needs(&self.device, format, extent_of(size), usage);
        }

        Ok(shape
            .as_a_buffer(&self.device)
            .and_then(|(bytes, holds)| Buffer::needs(&self.device, bytes, holds)))
    }

    fn stretched_for(&mut self, extents: &[Extent]) -> Result<()> {
        let had = mem::take(&mut self.stretches);
        let mut gone: BTreeSet<usize> = (extents.len()..had.len()).collect();

        for (index, (extent, had)) in extents
            .iter()
            .zip(had.into_iter().map(Some).chain(iter::repeat_with(|| None)))
            .enumerate()
        {
            let Extent {
                kind,
                bytes,
                alignment,
            } = *extent;

            let stays = had.filter(|had| had.memory.serves(bytes, alignment, kind));

            if stays.is_none() {
                gone.insert(index);
            }

            self.stretches.push(match stays {
                Some(stays) => stays,
                None => Trodden {
                    memory: Arc::new(Stretch::new(&self.device, bytes, alignment, kind)?),
                    trail: Trail::default(),
                    whole: None,
                },
            });
        }

        self.pool.retain(|pooled| {
            pooled
                .laid
                .is_none_or(|(lying, _)| !gone.contains(&lying.stretch))
        });

        Ok(())
    }

    fn taken_in(&mut self, kept: &Kept, shape: Shape) -> Result<usize> {
        let mut slot = kept.pooled.lock();

        let is_whole = slot
            .as_ref()
            .is_some_and(|pooled| pooled.shape == shape && pooled.thing.is_of(&self.device));

        if !is_whole {
            return Err(Error::OfAnotherDevice);
        }

        self.pool.extend(slot.take().map(|pooled| Pooled {
            until: Some(usize::MAX),
            ..pooled
        }));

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
            .filter_map(|mut pooled| pooled.is_worth_holding().then_some(pooled))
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

        let _recording = span("record the frame");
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
        self.runs += 1;

        let arrived = Instant::now();

        {
            let _waits = waiting("wait for the card");

            self.device.wait_for(self.flights[flight].recorded_for)?;
        }

        let waited = arrived.elapsed();

        self.flights[flight].sets.start_over()?;
        self.measured = self.flights[flight]
            .clock
            .read(are_spans_recorded().then(|| self.device.ticks()).flatten())?;
        self.account = self.flights[flight]
            .account
            .take()
            .map(|account| account.timed(&self.measured.passes));
        self.landed = self.flights[flight].what_landed()?;

        for pooled in &mut self.pool {
            pooled.until = None;
        }

        let mut taken_in = Vec::with_capacity(left.len());

        let homed = self.homed(declared, &plan, works, (left, keeps), &mut taken_in);
        let recorded = homed.and_then(|homes| {
            let mut moves = is_accounted_for.then(Moves::default);

            let footing = self.footing();
            let recorded = self
                .recorded_into(flight, &plan, works, frame, &homes, &mut moves)
                .inspect_err(|_| self.steps_back_to(footing))?;
            let account = moves.map(|moves| {
                Account::of(
                    declared,
                    &plan,
                    works,
                    &moves,
                    frame.map(|frame| size_of_extent(frame.extent())),
                    (
                        |resource| {
                            let pooled = &self.pool[homes.of[resource]?];

                            Some(Lies {
                                shape: pooled.shape,
                                bytes: pooled.bytes(),
                                laid: pooled.laid.map(|(lying, _)| lying),
                            })
                        },
                        self.stretches
                            .iter()
                            .map(|stretch| stretch.memory.bytes())
                            .collect(),
                    ),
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
        declared: &Declared<Shape>,
        plan: &Plan,
        works: &[Work<'_>],
        (left, keeps): (&[Left<'k>], &[(Version, &Kept)]),
        taken_in: &mut Vec<(usize, &'k Kept)>,
    ) -> Result<Homes> {
        let usages = usages(plan, works, keeps);
        let mut made: Vec<Living> = declared
            .resources()
            .zip(&plan.lives)
            .zip(usages.iter().copied())
            .enumerate()
            .filter_map(|(resource, (((_, shape, is_kept), lived), usage))| {
                Some(Living {
                    resource,
                    shape: *shape?,
                    usage,
                    lived: (*lived)?,
                    is_kept,
                })
            })
            .collect();

        made.sort_by_key(|living| (living.lived.first, living.resource));

        let mut shared = Vec::new();
        let mut apart = Vec::new();

        for living in made {
            let needed = if living.is_kept {
                None
            } else {
                self.needs(living.shape, living.usage)?
            };

            match needed {
                Some(needed) => shared.push((living, needed)),
                None => apart.push(living),
            }
        }

        let placing = self.placed(&shared)?;
        let mut of = vec![None; plan.lives.len()];

        self.stretched_for(&placing.stretches)?;

        let had = self.pool.len();

        for ((living, needed), lying) in shared.into_iter().zip(placing.lies) {
            let laid = (lying, needed);

            of[living.resource] =
                Some(self.home_laid(living.shape, living.usage, living.lived, laid)?);
        }

        for living in apart {
            of[living.resource] =
                Some(self.home_apart(living.shape, living.usage, living.lived)?);
        }

        let places = of.iter().flatten().collect::<BTreeSet<_>>().len();
        let made_anew = self.pool.len() - had;

        for Left {
            version,
            kept,
            shape,
            ..
        } in left
        {
            let index = self.taken_in(kept, *shape)?;

            taken_in.push((index, *kept));

            let is_a_picture = matches!(shape, Shape::Picture { .. });

            if is_a_picture && !self.pool[index].usage.contains(usages[version.resource()]) {
                return Err(Error::StaysForOtherUses);
            }

            of[version.resource()] = Some(index);
        }

        Ok(Homes {
            of,
            places,
            made_anew,
        })
    }

    fn placed(&self, shared: &[(Living, Needed)]) -> Result<Placing> {
        let granularity = self.device.limits().buffer_image_granularity;
        let fits_all = shared
            .iter()
            .fold(u32::MAX, |fitting, (_, needed)| fitting & needed.kinds);
        let kind_for_all = self.device.kind_on_the_device(fits_all);

        let wanted = shared
            .iter()
            .map(|(living, needed)| {
                let kind = kind_for_all
                    .or_else(|| self.device.kind_on_the_device(needed.kinds))
                    .ok_or(Error::NoMemoryOfTheKind {
                        wanted: Memory::OnTheDevice,
                    })?;

                Ok(Wanted {
                    lived: living.lived,
                    bytes: needed.size,
                    alignment: needed.alignment,
                    kind,
                }
                .in_whole_pages_of(granularity))
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(Placing::of(&wanted, self.device.largest_allocation()))
    }

    fn given(&mut self, flight: usize, plan: &Plan, works: &[Work<'_>]) -> Result<Given> {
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
                (Memory::OnTheDeviceWrittenByTheHost, HeldFor::HandedOver),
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
        plan: &Plan,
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
            .starts(commands, plan.order.len(), self.runs)?;

        for (at, pass) in plan.order.iter().enumerate() {
            let work = &works[*pass];

            if let Some(with) = self.spoiled_with {
                self.spoiled(commands, at, (plan, homes), with)?;
            }

            self.reached(
                commands,
                (at, work),
                (plan, homes),
                pictured.as_mut(),
                moves.as_mut(),
            );

            let mut bound = Vec::new();

            if let Some(laid) = work.laid() {
                let filled = self.filled(*pass, work, homes, &given);

                bound = self.flights[flight].sets.filled(laid, &filled)?;
                laid.bind(commands, &bound, &work.pushed)?;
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
                    wiped,
                } => {
                    let targets = Targets::of(onto, depth.as_ref(), &place_of)
                        .filter(|targets| pipeline.draws_into(&targets.formats, targets.depth_of))
                        .ok_or(Error::DrawsIntoOthers)?;

                    drawing.stays_within_its_indices()?;
                    drawing
                        .draws_no_more_at_once_than(self.device.limits().max_draw_indirect_count)?;
                    targets.begin(&raw, commands);
                    targets.wipe_the_depth(&raw, commands, wiped);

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
                                    ] => Some(([draws, counts], &counted.each[..])),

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

                Does::Build {
                    into,
                    scratch,
                    standing,
                } => {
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

                    if let Some(Thing::Structure(built)) = thing_of(*into)
                        && let Some(Thing::Buffer(scratch)) = thing_of(*scratch)
                        && let Some((address, count)) = from
                    {
                        build_top(commands, (built, scratch), address, count);
                    }
                }

                Does::Compute { pipeline, over } => self.dispatched(commands, pipeline, *over)?,

                Does::ComputeAsWritten { groups, at, .. } => {
                    if let Some(home) = homes.of[*groups]
                        && let Thing::Buffer(groups) = &self.pool[home].thing
                    {
                        let at = u64::from(*at) * BYTES_OF_A_COUNT;

                        unsafe {
                            self.device
                                .raw()
                                .cmd_dispatch_indirect(commands, groups.raw(), at);
                        }
                    }
                }

                Does::Bend {
                    pipeline,
                    bends,
                    scratch,
                    ..
                } => {
                    if let Some(home) = homes.of[*scratch]
                        && let Thing::Buffer(scratch) = &self.pool[home].thing
                    {
                        self.bent(commands, pipeline, &bound, bends, scratch)?;
                    }
                }

                Does::Upscale(upscales) => {
                    let image_of = |resource: usize| match place_of(resource) {
                        Some(Place::Image { raw, view, .. }) => Ok(Lent { image: raw, view }),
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

                Does::Generate(generates) => {
                    let image_of = |resource: usize| match place_of(resource) {
                        Some(Place::Image { raw, .. }) => Ok(raw),
                        _ => Err(Error::NotGeneratedFrom),
                    };
                    let between = Between {
                        shown: image_of(generates.shown)?,
                        depth: image_of(generates.depth)?,
                        motion: image_of(generates.motion)?,
                        output: image_of(generates.into)?,
                        rendered: generates.rendered,
                        size: generates.size,
                    };

                    generates
                        .with
                        .record(commands, &between, &generates.generated)?;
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
            images: homes.places,
            made_anew: homes.made_anew,
            waited: Duration::ZERO,
        })
    }

    fn dispatched(
        &self,
        commands: vk::CommandBuffer,
        pipeline: &Compute,
        over: Size,
    ) -> Result<()> {
        let groups = pipeline.groups_over(over);
        let [across, down] = groups;
        let [most_across, most_down, _] = self.device.limits().max_compute_work_group_count;

        let threads = pipeline.threads_of(groups);

        let is_computed = if pipeline.launches() {
            across > 0 && down > 0 && self.device.launches().takes(threads)
        } else {
            (1..=most_across).contains(&across) && (1..=most_down).contains(&down)
        };

        if !is_computed {
            return Err(Error::NotComputedOver {
                width: over.width,
                height: over.height,
            });
        }

        match pipeline.regions() {
            Some(regions) => {
                self.device.launches().launch(commands, &regions, threads);
            }

            None => unsafe {
                self.device.raw().cmd_dispatch(commands, across, down, 1);
            },
        }

        Ok(())
    }

    fn waits_between_two_steps_of_bending(&self, commands: vk::CommandBuffer) {
        let steps_after_one_another = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .src_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
            .dst_access_mask(
                vk::AccessFlags2::SHADER_STORAGE_READ | vk::AccessFlags2::SHADER_STORAGE_WRITE,
            )];

        unsafe {
            self.device.raw().cmd_pipeline_barrier2(
                commands,
                &vk::DependencyInfo::default().memory_barriers(&steps_after_one_another),
            );
        }
    }

    fn bent(
        &self,
        commands: vk::CommandBuffer,
        pipeline: &Compute,
        sets: &[vk::DescriptorSet],
        bends: &[Bend<'_>],
        scratch: &Buffer,
    ) -> Result<()> {
        let is_too_little = |bend: &Bend<'_>| bend.of.is_some_and(|of| !of.fits_over(&bend.into));

        if bends.iter().any(is_too_little) {
            return Err(Error::BentIntoTooLittle);
        }

        for bend in bends {
            pipeline.laid().bind(commands, sets, &bend.pushed)?;
            self.dispatched(commands, pipeline, bend.over)?;
        }

        let rounds = bends.iter().map(|bend| bend.then.len()).max().unwrap_or(0);

        for round in 0..rounds {
            self.waits_between_two_steps_of_bending(commands);

            for then in bends.iter().filter_map(|bend| bend.then.get(round)) {
                pipeline.laid().bind(commands, sets, &then.pushed)?;
                self.dispatched(commands, pipeline, then.over)?;
            }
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
            .filter_map(|(index, bend)| Some((bend.of?.refitted()?, index)))
            .max()
            .filter(|(refitted, _)| *refitted >= MOST_REFITS)
            .map(|(_, index)| index);
        let mut at = aligned_for_scratch(&self.device, scratch);

        for (index, bend) in bends.iter().enumerate() {
            let Some(of) = bend.of else {
                continue;
            };
            let from_nothing = of.refitted().is_none() || most_refitted == Some(index);

            of.record(commands, &bend.into, at, from_nothing);
            at += of.scratch();
        }

        Ok(())
    }

    fn trodden_by(&mut self, home: usize, used: Use, begins: bool) -> (Place, Option<Moved>, bool) {
        let pooled = &mut self.pool[home];
        let place = pooled.place();

        let Some((lying, _)) = pooled.laid else {
            return (place, pooled.state.moved_to(used), false);
        };
        let trail = &mut self.stretches[lying.stretch].trail;

        if begins {
            pooled.state = State::over(trail.over(lying));
        }

        let moved = pooled.state.moved_to(used);

        trail.marks(lying, pooled.state.done());

        (place, moved, begins)
    }

    fn spoiled(
        &mut self,
        commands: vk::CommandBuffer,
        at: usize,
        (plan, homes): (&Plan, &Homes),
        with: u32,
    ) -> Result<()> {
        for (lived, home) in plan.lives.iter().zip(&homes.of) {
            if lived.is_some_and(|lived| lived.first == at)
                && let Some(home) = home
                && let Some((lying, _)) = self.pool[*home].laid
            {
                self.stretches[lying.stretch].spoil(commands, lying, with)?;
            }
        }

        Ok(())
    }

    fn footing(&self) -> Footing {
        Footing {
            states: self.pool.iter().map(|pooled| pooled.state).collect(),
            trails: self
                .stretches
                .iter()
                .map(|stretch| stretch.trail.clone())
                .collect(),
        }
    }

    fn steps_back_to(&mut self, footing: Footing) {
        for (pooled, state) in self.pool.iter_mut().zip(footing.states) {
            pooled.state = state;
        }

        for (stretch, trail) in self.stretches.iter_mut().zip(footing.trails) {
            stretch.trail = trail;
        }
    }

    fn reached(
        &mut self,
        commands: vk::CommandBuffer,
        (at, work): (usize, &Work<'_>),
        (plan, homes): (&Plan, &Homes),
        mut pictured: Option<&mut Pictured>,
        moves: Option<&mut Moves>,
    ) {
        let mut barriers = Barriers::default();
        let mut noted = moves.is_some().then(Vec::new);

        for Touch { resource, used, .. } in work.uses() {
            let begins = plan.lives[resource].is_some_and(|lived| lived.first == at);

            let (place, moved, takes_over) = match homes.of[resource] {
                Some(home) => self.trodden_by(home, used, begins),

                None => match pictured.as_deref_mut() {
                    Some(pictured) => (pictured.place, pictured.state.moved_to(used), false),
                    None => continue,
                },
            };

            if let Some(noted) = &mut noted {
                noted.push(moved);
            }

            match moved {
                Some(moved) if takes_over => barriers.take_over(place, moved),
                Some(moved) => barriers.add(place, moved),
                None => {}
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
            made_anew,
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

        let submission = {
            let _submits = span("submit");

            self.device.submit(
                Lane::Frames,
                self.flights[flight].commands,
                &waited_for,
                &signalled,
            )?
        };

        self.flights[flight].recorded_for = submission;
        self.flights[flight].lands = lands;
        self.flights[flight].account = account;

        let presented = {
            let _presents = frame.is_some().then(|| span("present"));

            frame.map(Frame::present).transpose()
        };
        let read = self.read_back(submission, &read_into, readings);

        Ok(Ran {
            run: self.runs,
            waited,
            presented: presented?,
            read: read?,
            passes,
            images,
            made_anew,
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

        let _waits = waiting("wait for the card");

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

    fn wipe_the_depth(&self, raw: &ash::Device, commands: vk::CommandBuffer, wiped: &[Clip]) {
        let within: Vec<vk::ClearRect> = wiped
            .iter()
            .map(|clip| clipped(*clip, self.extent))
            .filter(|rect| rect.extent.width > 0 && rect.extent.height > 0)
            .map(|rect| vk::ClearRect {
                rect,
                base_array_layer: 0,
                layer_count: 1,
            })
            .collect();

        if self.depth.is_none() || within.is_empty() {
            return;
        }

        let farthest = [vk::ClearAttachment {
            aspect_mask: vk::ImageAspectFlags::DEPTH,
            color_attachment: 0,
            clear_value: vk::ClearValue::default(),
        }];

        unsafe { raw.cmd_clear_attachments(commands, &farthest, &within) };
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
