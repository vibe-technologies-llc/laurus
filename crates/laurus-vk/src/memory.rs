use std::{
    collections::BTreeSet,
    ptr::{self, NonNull},
    slice,
    sync::Arc,
    time::{Duration, Instant},
};

use ash::vk;

use crate::{
    device,
    emptying::{Divided, Resident, to_empty},
    error::{Error, Memory, Op, Result},
    format::Format,
    retired::Retired,
    spans::{Span, Spans},
};

const BYTES_OF_A_BLOCK: u64 = 64 << 20;
const A_LARGE_STRETCH_GROWS_BY: u64 = 16 << 20;
const KEPT_AFTER_IT_EMPTIES: Duration = Duration::from_secs(2);
const SHARE_SPOKEN_FOR_BY_OTHERS: u64 = 5;
pub const WHOLE_COLOUR_IMAGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: vk::REMAINING_MIP_LEVELS,
    base_array_layer: 0,
    layer_count: 1,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holding {
    Buffers,
    Images,
    Stretches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeldFor {
    Textures,
    Meshes,
    Structures,
    TheFrame,
    Apart,
    Tables,
    HandedOver,
    Staging,
    Films,
}

impl HeldFor {
    pub const ALL: [Self; 9] = [
        Self::Textures,
        Self::Meshes,
        Self::Structures,
        Self::TheFrame,
        Self::Apart,
        Self::Tables,
        Self::HandedOver,
        Self::Staging,
        Self::Films,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryUse {
    pub reserved: u64,
    pub used: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Room {
    pub most: u64,
    pub used: u64,
}

impl Room {
    pub const fn spare(self) -> u64 {
        self.most.saturating_sub(self.used)
    }
}

#[derive(Clone, Copy)]
pub struct Needed {
    pub size: u64,
    pub alignment: u64,
    pub kinds: u32,
    pub alone: Option<vk::Image>,
}

impl From<vk::MemoryRequirements> for Needed {
    fn from(needed: vk::MemoryRequirements) -> Self {
        Self {
            size: needed.size,
            alignment: needed.alignment,
            kinds: needed.memory_type_bits,
            alone: None,
        }
    }
}

fn is_better_alone(dedicated: &vk::MemoryDedicatedRequirements<'_>) -> bool {
    dedicated.prefers_dedicated_allocation == vk::TRUE
        || dedicated.requires_dedicated_allocation == vk::TRUE
}

impl Needed {
    fn by(device: &ash::Device, image: vk::Image) -> Self {
        let asked = vk::ImageMemoryRequirementsInfo2::default().image(image);
        let mut dedicated = vk::MemoryDedicatedRequirements::default();

        let mut needed = vk::MemoryRequirements2::default().push_next(&mut dedicated);

        unsafe { device.get_image_memory_requirements2(&asked, &mut needed) };

        let needed = needed.memory_requirements;
        let is_alone = is_better_alone(&dedicated) || needed.size > BYTES_OF_A_BLOCK;

        Self {
            alone: is_alone.then_some(image),
            ..needed.into()
        }
    }

    pub const fn fits_at(&self, offset: u64, within: u64) -> bool {
        match offset.checked_add(self.size) {
            Some(end) => end <= within && offset.is_multiple_of(self.alignment),
            None => false,
        }
    }
}

fn bytes_of_a_stretch(needed: u64, most: u64) -> u64 {
    if needed > BYTES_OF_A_BLOCK {
        needed
            .next_multiple_of(A_LARGE_STRETCH_GROWS_BY)
            .min(most.max(needed))
    } else {
        needed
    }
}

pub struct Stretch {
    held: Option<Held>,
    raw: vk::DeviceMemory,
    offset: u64,
    bytes: u64,
    kind: u32,
    device: Arc<device::Shared>,
}

impl Stretch {
    pub fn new(
        device: &Arc<device::Shared>,
        bytes: u64,
        alignment: u64,
        kind: u32,
    ) -> Result<Self> {
        let bytes = bytes_of_a_stretch(bytes, device.largest_allocation());
        let needed = Needed {
            size: bytes,
            alignment,
            kinds: 1 << kind,
            alone: None,
        };
        let held = device.hold(
            needed,
            Memory::OnTheDevice,
            (Holding::Stretches, HeldFor::TheFrame),
        )?;

        Ok(Self {
            raw: held.raw(),
            offset: held.offset(),
            held: Some(held),
            bytes,
            kind,
            device: Arc::clone(device),
        })
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn serves(&self, bytes: u64, alignment: u64, kind: u32) -> bool {
        self.kind == kind
            && self.offset.is_multiple_of(alignment)
            && bytes <= self.bytes
            && bytes_of_a_stretch(bytes, self.bytes) >= self.bytes / 4 * 3
    }

    fn at(&self, offset: u64, needed: &Needed) -> Result<u64> {
        let is_of_a_kind_that_fits = needed.kinds & (1 << self.kind) != 0;

        if is_of_a_kind_that_fits
            && needed.fits_at(offset, self.bytes)
            && self.offset.is_multiple_of(needed.alignment)
        {
            Ok(self.offset + offset)
        } else {
            Err(Error::LaidWhereItDoesNotFit {
                at: offset,
                bytes: needed.size,
            })
        }
    }
}

impl Drop for Stretch {
    fn drop(&mut self) {
        self.device.retire(Retired::Memory, self.held.take());
    }
}

#[derive(Clone, Copy)]
struct Mapped(NonNull<u8>);

unsafe impl Send for Mapped {}
unsafe impl Sync for Mapped {}

struct Block {
    raw: vk::DeviceMemory,
    kind: u32,
    holding: Holding,
    spans: Spans,
    bytes: u64,
    mapped: Option<Mapped>,
    is_of_one_thing: bool,
    is_emptying: bool,
    emptied: Option<Instant>,
}

impl Block {
    fn divided(&self) -> Option<Divided<'_>> {
        (self.holding == Holding::Images && !self.is_of_one_thing).then_some(Divided {
            kind: self.kind,
            spans: &self.spans,
        })
    }
}

pub struct Held {
    block: usize,
    span: Span,
    alignment: u64,
    held_for: HeldFor,
    raw: vk::DeviceMemory,
    mapped: Option<Mapped>,
}

impl Held {
    fn within(
        index: usize,
        block: &Block,
        span: Span,
        (alignment, held_for): (u64, HeldFor),
    ) -> Self {
        let offset = usize::try_from(span.offset()).unwrap_or(usize::MAX);

        Self {
            block: index,
            alignment,
            held_for,
            raw: block.raw,
            mapped: block
                .mapped
                .map(|start| Mapped(unsafe { start.0.add(offset) })),
            span,
        }
    }

    pub const fn raw(&self) -> vk::DeviceMemory {
        self.raw
    }

    pub const fn offset(&self) -> u64 {
        self.span.offset()
    }

    const fn resident(&self) -> Resident {
        Resident {
            block: self.block,
            offset: self.span.offset(),
            bytes: self.span.bytes(),
            alignment: self.alignment,
        }
    }
}

pub struct Allocator {
    blocks: Vec<Option<Block>>,
    held: [u64; HeldFor::ALL.len()],
    offered: vk::PhysicalDeviceMemoryProperties,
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

fn heap_textures_go_to(offered: &vk::PhysicalDeviceMemoryProperties) -> usize {
    kind_of(offered, u32::MAX, vk::MemoryPropertyFlags::DEVICE_LOCAL).map_or(0, |kind| {
        offered.memory_types[kind as usize].heap_index as usize
    })
}

const fn bytes_of_a_block_holding(needed: u64) -> u64 {
    if needed > BYTES_OF_A_BLOCK {
        needed
    } else {
        BYTES_OF_A_BLOCK
    }
}

impl Allocator {
    pub const fn new(offered: vk::PhysicalDeviceMemoryProperties) -> Self {
        Self {
            blocks: Vec::new(),
            held: [0; HeldFor::ALL.len()],
            offered,
        }
    }

    pub fn in_use(&self) -> MemoryUse {
        self.blocks
            .iter()
            .flatten()
            .filter(|block| block.emptied.is_none())
            .fold(MemoryUse::default(), |sum, block| MemoryUse {
                reserved: sum.reserved + block.bytes,
                used: sum.used + block.bytes - block.spans.free_bytes(),
            })
    }

    pub fn held(&self) -> [(HeldFor, u64); HeldFor::ALL.len()] {
        HeldFor::ALL.map(|held_for| (held_for, self.held[held_for as usize]))
    }

    pub fn kept_empty(&self) -> u64 {
        self.blocks
            .iter()
            .flatten()
            .filter(|block| block.emptied.is_some())
            .map(|block| block.bytes)
            .sum()
    }

    fn reserved_in(&self, heap: usize, is_counted: impl Fn(&Block) -> bool) -> u64 {
        self.blocks
            .iter()
            .flatten()
            .filter(|block| {
                let kind = self.offered.memory_types[block.kind as usize];

                kind.heap_index as usize == heap && is_counted(block)
            })
            .map(|block| block.bytes)
            .sum()
    }

    pub fn room(&self, told: Option<&vk::PhysicalDeviceMemoryBudgetPropertiesEXT<'_>>) -> Room {
        let heap = heap_textures_go_to(&self.offered);
        let kept_for_nothing = self.reserved_in(heap, |block| block.emptied.is_some());

        match told {
            Some(told) => Room {
                most: told.heap_budget[heap],
                used: told.heap_usage[heap].saturating_sub(kept_for_nothing),
            },

            None => {
                let whole = self.offered.memory_heaps[heap].size;

                Room {
                    most: whole - whole / SHARE_SPOKEN_FOR_BY_OTHERS,
                    used: self.reserved_in(heap, |block| block.emptied.is_none()),
                }
            }
        }
    }

    pub fn kind_on_the_device(&self, fitting: u32) -> Option<u32> {
        Memory::OnTheDevice
            .in_order_of_preference()
            .into_iter()
            .find_map(|wanted| kind_of(&self.offered, fitting, wanted))
    }

    pub fn hold(
        &mut self,
        device: &ash::Device,
        needed: Needed,
        wanted: Memory,
        (holding, held_for): (Holding, HeldFor),
    ) -> Result<Held> {
        let mut held = Err(Error::NoMemoryOfTheKind { wanted });

        for properties in wanted.in_order_of_preference() {
            if let Some(kind) = kind_of(&self.offered, needed.kinds, properties) {
                held = self.held_in(device, needed, kind, wanted, (holding, held_for));

                if held.is_ok() {
                    break;
                }
            }
        }

        if let Ok(held) = &held {
            self.held[held_for as usize] += held.span.bytes();
        }

        held
    }

    fn held_in(
        &mut self,
        device: &ash::Device,
        needed: Needed,
        kind: u32,
        wanted: Memory,
        (holding, held_for): (Holding, HeldFor),
    ) -> Result<Held> {
        let already = self
            .blocks
            .iter_mut()
            .enumerate()
            .filter(|_| needed.alone.is_none())
            .find_map(|(index, block)| {
                let block = block.as_mut().filter(|block| {
                    block.kind == kind
                        && block.holding == holding
                        && !block.is_emptying
                        && (block.mapped.is_some() || !wanted.is_seen_by_the_host())
                })?;
                let span = block.spans.take(needed.size, needed.alignment)?;

                block.emptied = None;

                Some(Held::within(
                    index,
                    block,
                    span,
                    (needed.alignment, held_for),
                ))
            });

        match already {
            Some(held) => Ok(held),
            None => self.reserved(device, needed, kind, wanted, (holding, held_for)),
        }
    }

    fn reserved(
        &mut self,
        device: &ash::Device,
        needed: Needed,
        kind: u32,
        wanted: Memory,
        (holding, held_for): (Holding, HeldFor),
    ) -> Result<Held> {
        let bytes = match needed.alone {
            Some(_) => needed.size,
            None => bytes_of_a_block_holding(needed.size),
        };
        let mut alone =
            vk::MemoryDedicatedAllocateInfo::default().image(needed.alone.unwrap_or_default());
        let mut addressed =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let allocated = vk::MemoryAllocateInfo::default()
            .allocation_size(bytes)
            .memory_type_index(kind);

        let allocated = match (holding, needed.alone) {
            (Holding::Buffers | Holding::Stretches, _) => allocated.push_next(&mut addressed),
            (Holding::Images, Some(_)) => allocated.push_next(&mut alone),
            (Holding::Images, None) => allocated,
        };
        let raw = unsafe { device.allocate_memory(&allocated, None) }
            .or_else(|failed| {
                if self.give_up_what_is_empty(device, Duration::ZERO) {
                    unsafe { device.allocate_memory(&allocated, None) }
                } else {
                    Err(failed)
                }
            })
            .map_err(Op::AllocatingMemory.failed())?;

        let mapped = if wanted.is_seen_by_the_host() {
            let start =
                unsafe { device.map_memory(raw, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()) }
                    .and_then(|start| {
                        NonNull::new(start.cast::<u8>()).ok_or(vk::Result::ERROR_MEMORY_MAP_FAILED)
                    });

            match start {
                Ok(start) => Some(Mapped(start)),

                Err(source) => {
                    unsafe { device.free_memory(raw, None) };

                    return Err(Op::MappingMemory.failed()(source));
                }
            }
        } else {
            None
        };

        let (spans, first) = Spans::holding_first(bytes, needed.size);
        let block = Block {
            raw,
            kind,
            holding,
            spans,
            bytes,
            mapped,
            is_of_one_thing: needed.alone.is_some(),
            is_emptying: false,
            emptied: None,
        };
        let index = self
            .blocks
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.blocks.len());

        let held = Held::within(index, &block, first, (needed.alignment, held_for));

        if index == self.blocks.len() {
            self.blocks.push(Some(block));
        } else {
            self.blocks[index] = Some(block);
        }

        Ok(held)
    }

    pub fn give_back(&mut self, device: &ash::Device, held: Held) {
        self.held[held.held_for as usize] -= held.span.bytes();

        let Some(slot) = self.blocks.get_mut(held.block) else {
            return;
        };
        let Some(block) = slot else {
            return;
        };

        block.spans.give_back(held.span);

        if !block.spans.is_whole() {
            return;
        }

        block.is_emptying = false;

        if block.bytes == BYTES_OF_A_BLOCK && !block.is_of_one_thing {
            block.emptied = Some(Instant::now());
        } else {
            unsafe { device.free_memory(block.raw, None) };

            *slot = None;
        }
    }

    pub fn emptying(&mut self, movable: &[Resident]) -> BTreeSet<usize> {
        for block in self.blocks.iter_mut().flatten() {
            block.is_emptying = false;
        }

        let divided: Vec<_> = self
            .blocks
            .iter()
            .map(|block| block.as_ref().and_then(Block::divided))
            .collect();

        let emptied = to_empty(&divided, movable);

        self.stays_emptying(&emptied, true);

        emptied
    }

    pub fn stops_emptying(&mut self, blocks: &BTreeSet<usize>) {
        self.stays_emptying(blocks, false);
    }

    fn stays_emptying(&mut self, blocks: &BTreeSet<usize>, is_emptying: bool) {
        for index in blocks {
            if let Some(Some(block)) = self.blocks.get_mut(*index) {
                block.is_emptying = is_emptying;
            }
        }
    }

    pub fn give_up_what_stayed_empty(&mut self, device: &ash::Device) {
        self.give_up_what_is_empty(device, KEPT_AFTER_IT_EMPTIES);
    }

    fn give_up_what_is_empty(&mut self, device: &ash::Device, for_so_long: Duration) -> bool {
        let mut gave_up = false;

        for slot in &mut self.blocks {
            let block = slot.take_if(|block| {
                block
                    .emptied
                    .is_some_and(|emptied| emptied.elapsed() >= for_so_long)
            });

            if let Some(block) = block {
                unsafe { device.free_memory(block.raw, None) };

                gave_up = true;
            }
        }

        gave_up
    }

    pub fn release_all(&mut self, device: &ash::Device) {
        for block in self.blocks.drain(..).flatten() {
            unsafe { device.free_memory(block.raw, None) };
        }
    }
}

const NOT_SHARED: (vk::SharingMode, &[u32]) = (vk::SharingMode::EXCLUSIVE, &[]);

const fn shared_between(families: &[u32]) -> (vk::SharingMode, &[u32]) {
    match families {
        [] | [_] => NOT_SHARED,
        _ => (vk::SharingMode::CONCURRENT, families),
    }
}

fn asked_of_a_buffer(
    bytes: u64,
    usage: vk::BufferUsageFlags,
    sharing: vk::SharingMode,
    families: &[u32],
) -> vk::BufferCreateInfo<'_> {
    vk::BufferCreateInfo::default()
        .size(bytes)
        .usage(usage)
        .sharing_mode(sharing)
        .queue_family_indices(families)
}

pub struct Buffer {
    raw: vk::Buffer,
    held: Option<Held>,
    upon: Option<Arc<Stretch>>,
    bytes: u64,
    device: Arc<device::Shared>,
}

impl Buffer {
    fn unbound(
        device: &Arc<device::Shared>,
        bytes: u64,
        usage: vk::BufferUsageFlags,
        flags: vk::BufferCreateFlags,
    ) -> Result<(Self, vk::MemoryRequirements)> {
        let (sharing, families) = shared_between(device.families());

        Self::unbound_as(
            device,
            &asked_of_a_buffer(bytes, usage, sharing, families).flags(flags),
        )
    }

    fn unbound_as(
        device: &Arc<device::Shared>,
        asked: &vk::BufferCreateInfo<'_>,
    ) -> Result<(Self, vk::MemoryRequirements)> {
        let buffer = Self {
            raw: unsafe { device.raw().create_buffer(asked, None) }
                .map_err(Op::CreatingABuffer.failed())?,
            held: None,
            upon: None,
            bytes: asked.size,
            device: Arc::clone(device),
        };

        let needed = unsafe { device.raw().get_buffer_memory_requirements(buffer.raw) };

        Ok((buffer, needed))
    }

    pub fn holding_nothing(
        device: &Arc<device::Shared>,
        bytes: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<(Self, vk::MemoryRequirements)> {
        Self::unbound(
            device,
            bytes,
            usage,
            vk::BufferCreateFlags::SPARSE_BINDING | vk::BufferCreateFlags::SPARSE_RESIDENCY,
        )
    }

    pub fn new(
        device: &Arc<device::Shared>,
        bytes: u64,
        usage: vk::BufferUsageFlags,
        kept: (Memory, HeldFor),
    ) -> Result<Self> {
        let (sharing, families) = shared_between(device.families());

        Self::made_as(
            device,
            &asked_of_a_buffer(bytes, usage, sharing, families),
            kept,
        )
    }

    pub fn made_as(
        device: &Arc<device::Shared>,
        asked: &vk::BufferCreateInfo<'_>,
        (wanted, held_for): (Memory, HeldFor),
    ) -> Result<Self> {
        let (mut buffer, needed) = Self::unbound_as(device, asked)?;
        let held = device.hold(needed.into(), wanted, (Holding::Buffers, held_for))?;

        let bound = unsafe {
            device
                .raw()
                .bind_buffer_memory(buffer.raw, held.raw(), held.offset())
        };

        buffer.held = Some(held);
        bound.map_err(Op::BindingMemory.failed())?;

        Ok(buffer)
    }

    pub fn needs(
        device: &device::Shared,
        bytes: u64,
        usage: vk::BufferUsageFlags,
    ) -> Option<Needed> {
        let (sharing, families) = shared_between(device.families());

        let asked = asked_of_a_buffer(bytes, usage, sharing, families);
        let asked = vk::DeviceBufferMemoryRequirements::default().create_info(&asked);
        let mut dedicated = vk::MemoryDedicatedRequirements::default();

        let mut needed = vk::MemoryRequirements2::default().push_next(&mut dedicated);

        unsafe {
            device
                .raw()
                .get_device_buffer_memory_requirements(&asked, &mut needed);
        }

        let needed = needed.memory_requirements.into();

        (!is_better_alone(&dedicated)).then_some(needed)
    }

    pub fn upon(
        stretch: &Arc<Stretch>,
        at: u64,
        bytes: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self> {
        let device = &stretch.device;
        let (mut buffer, needed) =
            Self::unbound(device, bytes, usage, vk::BufferCreateFlags::empty())?;
        let offset = stretch.at(at, &needed.into())?;

        buffer.upon = Some(Arc::clone(stretch));

        unsafe {
            device
                .raw()
                .bind_buffer_memory(buffer.raw, stretch.raw, offset)
        }
        .map_err(Op::BindingMemory.failed())?;

        Ok(buffer)
    }

    pub const fn raw(&self) -> vk::Buffer {
        self.raw
    }

    pub fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    fn mapped(&self) -> Result<Mapped> {
        self.held
            .as_ref()
            .and_then(|held| held.mapped)
            .ok_or(Error::NotSeenByTheHost)
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub const fn device(&self) -> &Arc<device::Shared> {
        &self.device
    }

    pub fn address(&self) -> vk::DeviceAddress {
        let asked = vk::BufferDeviceAddressInfo::default().buffer(self.raw);

        unsafe { self.device.raw().get_buffer_device_address(&asked) }
    }

    pub fn write(&mut self, at: u64, written: &[u8]) -> Result<()> {
        let mapped = self.mapped()?;
        let fits = at
            .checked_add(written.len() as u64)
            .is_some_and(|end| end <= self.bytes);

        if !fits {
            return Err(Error::WrittenPastTheEnd {
                at,
                bytes: written.len(),
            });
        }

        let at = usize::try_from(at).unwrap_or(usize::MAX);

        unsafe {
            ptr::copy_nonoverlapping(written.as_ptr(), mapped.0.as_ptr().add(at), written.len());
        }

        Ok(())
    }

    pub fn read(&self) -> Result<Vec<u8>> {
        let mapped = self.mapped()?;
        let bytes = usize::try_from(self.bytes).unwrap_or(usize::MAX);

        Ok(unsafe { slice::from_raw_parts(mapped.0.as_ptr(), bytes) }.to_vec())
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.device
            .retire(Retired::Buffer { raw: self.raw }, self.held.take());
    }
}

fn asked_of_an_image(
    format: Format,
    extent: vk::Extent2D,
    levels: u32,
    usage: vk::ImageUsageFlags,
) -> vk::ImageCreateInfo<'static> {
    vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format.in_vulkan())
        .extent(extent.into())
        .mip_levels(levels)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(usage)
        .sharing_mode(vk::SharingMode::EXCLUSIVE)
        .initial_layout(vk::ImageLayout::UNDEFINED)
}

fn is_no_larger_than_is_drawn(device: &device::Shared, extent: vk::Extent2D) -> Result<()> {
    let most = device.largest_picture();

    if extent.width > most || extent.height > most {
        return Err(Error::PictureTooLarge {
            width: extent.width,
            height: extent.height,
            most,
        });
    }

    Ok(())
}

pub struct Image {
    raw: vk::Image,
    view: vk::ImageView,
    held: Option<Held>,
    upon: Option<Arc<Stretch>>,
    bytes: u64,
    device: Arc<device::Shared>,
}

impl Image {
    pub fn new(
        device: &Arc<device::Shared>,
        format: Format,
        extent: vk::Extent2D,
        usage: vk::ImageUsageFlags,
        held_for: HeldFor,
    ) -> Result<Self> {
        Self::with_levels(device, format, (extent, 1), usage, held_for)
    }

    pub fn with_levels(
        device: &Arc<device::Shared>,
        format: Format,
        (extent, levels): (vk::Extent2D, u32),
        usage: vk::ImageUsageFlags,
        held_for: HeldFor,
    ) -> Result<Self> {
        is_no_larger_than_is_drawn(device, extent)?;

        let (sharing, families) = if usage.contains(vk::ImageUsageFlags::TRANSFER_DST) {
            shared_between(device.families())
        } else {
            NOT_SHARED
        };

        let asked = asked_of_an_image(format, extent, levels, usage)
            .sharing_mode(sharing)
            .queue_family_indices(families);

        Self::unviewed(device, &asked, held_for)?.viewed(format)
    }

    pub fn unviewed(
        device: &Arc<device::Shared>,
        asked: &vk::ImageCreateInfo<'_>,
        held_for: HeldFor,
    ) -> Result<Self> {
        let mut image = Self::unbound(device, asked)?;

        let needed = Needed::by(device.raw(), image.raw);
        let held = device.hold(needed, Memory::OnTheDevice, (Holding::Images, held_for))?;
        let bound = unsafe {
            device
                .raw()
                .bind_image_memory(image.raw, held.raw(), held.offset())
        };

        image.bytes = held.span.bytes();
        image.held = Some(held);
        bound.map_err(Op::BindingMemory.failed())?;

        Ok(image)
    }

    pub fn needs(
        device: &device::Shared,
        format: Format,
        extent: vk::Extent2D,
        usage: vk::ImageUsageFlags,
    ) -> Result<Option<Needed>> {
        is_no_larger_than_is_drawn(device, extent)?;

        let asked = asked_of_an_image(format, extent, 1, usage);
        let asked = vk::DeviceImageMemoryRequirements::default().create_info(&asked);
        let mut dedicated = vk::MemoryDedicatedRequirements::default();

        let mut needed = vk::MemoryRequirements2::default().push_next(&mut dedicated);

        unsafe {
            device
                .raw()
                .get_device_image_memory_requirements(&asked, &mut needed);
        }

        let needed = needed.memory_requirements.into();

        Ok((!is_better_alone(&dedicated)).then_some(needed))
    }

    pub fn upon(
        stretch: &Arc<Stretch>,
        at: u64,
        format: Format,
        extent: vk::Extent2D,
        usage: vk::ImageUsageFlags,
    ) -> Result<Self> {
        let device = &stretch.device;

        is_no_larger_than_is_drawn(device, extent)?;

        let mut image = Self::unbound(device, &asked_of_an_image(format, extent, 1, usage))?;

        let needed = Needed::by(device.raw(), image.raw);
        let offset = stretch.at(at, &needed)?;

        image.bytes = needed.size;
        image.upon = Some(Arc::clone(stretch));

        unsafe {
            device
                .raw()
                .bind_image_memory(image.raw, stretch.raw, offset)
        }
        .map_err(Op::BindingMemory.failed())?;

        image.viewed(format)
    }

    fn unbound(device: &Arc<device::Shared>, asked: &vk::ImageCreateInfo<'_>) -> Result<Self> {
        Ok(Self {
            raw: unsafe { device.raw().create_image(asked, None) }
                .map_err(Op::CreatingAnImage.failed())?,
            view: vk::ImageView::null(),
            held: None,
            upon: None,
            bytes: 0,
            device: Arc::clone(device),
        })
    }

    fn viewed(mut self, format: Format) -> Result<Self> {
        let viewed = vk::ImageViewCreateInfo::default()
            .image(self.raw)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format.in_vulkan())
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: format.aspect(),
                ..WHOLE_COLOUR_IMAGE
            });

        self.view = unsafe { self.device.raw().create_image_view(&viewed, None) }
            .map_err(Op::CreatingAnImageView.failed())?;

        Ok(self)
    }

    pub const fn raw(&self) -> vk::Image {
        self.raw
    }

    pub fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    pub const fn device(&self) -> &Arc<device::Shared> {
        &self.device
    }

    pub fn taken_apart(mut self) -> (vk::Image, vk::ImageView) {
        let parts = (self.raw, self.view);

        self.raw = vk::Image::null();
        self.view = vk::ImageView::null();
        self.held = None;

        parts
    }

    pub const fn view(&self) -> vk::ImageView {
        self.view
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn resident(&self) -> Option<Resident> {
        self.held.as_ref().map(Held::resident)
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        self.device.retire(
            Retired::Image {
                raw: self.raw,
                view: self.view,
            },
            self.held.take(),
        );
    }
}

#[cfg(test)]
mod tests {
    use ash::vk;

    use super::{
        A_LARGE_STRETCH_GROWS_BY, BYTES_OF_A_BLOCK, Needed, bytes_of_a_block_holding,
        bytes_of_a_stretch, kind_of,
    };
    use crate::error::Memory;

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
    fn what_a_frame_is_given_lies_on_the_device_where_the_host_can_write_there() {
        let host = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        let near = host | vk::MemoryPropertyFlags::DEVICE_LOCAL;
        let first_of = |kinds: &[vk::MemoryPropertyFlags]| {
            let offered = offering(kinds);

            Memory::OnTheDeviceWrittenByTheHost
                .in_order_of_preference()
                .into_iter()
                .find_map(|wanted| kind_of(&offered, u32::MAX, wanted))
        };

        assert_eq!(first_of(&[host, near]), Some(1));
        assert_eq!(first_of(&[host]), Some(0));
        assert_eq!(first_of(&[vk::MemoryPropertyFlags::DEVICE_LOCAL]), None);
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

    #[test]
    fn a_block_is_a_fixed_size_unless_one_thing_needs_more() {
        assert_eq!(bytes_of_a_block_holding(1), BYTES_OF_A_BLOCK);
        assert_eq!(bytes_of_a_block_holding(BYTES_OF_A_BLOCK), BYTES_OF_A_BLOCK);
        assert_eq!(
            bytes_of_a_block_holding(BYTES_OF_A_BLOCK + 1),
            BYTES_OF_A_BLOCK + 1
        );
    }

    #[test]
    fn a_stretch_is_what_is_asked_for_until_it_is_larger_than_a_block_and_then_grows_by_steps() {
        const MOST: u64 = BYTES_OF_A_BLOCK * 2 + 5;

        assert_eq!(bytes_of_a_stretch(1, MOST), 1);
        assert_eq!(bytes_of_a_stretch(BYTES_OF_A_BLOCK, MOST), BYTES_OF_A_BLOCK);
        assert_eq!(
            bytes_of_a_stretch(BYTES_OF_A_BLOCK + 1, MOST),
            BYTES_OF_A_BLOCK + A_LARGE_STRETCH_GROWS_BY
        );
        assert_eq!(bytes_of_a_stretch(MOST - 1, MOST), MOST);
        assert_eq!(bytes_of_a_stretch(MOST + 1, MOST), MOST + 1);
    }

    #[test]
    fn a_thing_fits_only_on_its_alignment_and_before_the_end() {
        let needed = Needed {
            size: 100,
            alignment: 64,
            kinds: 1,
            alone: None,
        };

        assert!(needed.fits_at(0, 100) && needed.fits_at(128, 228));
        assert!(!needed.fits_at(0, 99) && !needed.fits_at(128, 227));
        assert!(!needed.fits_at(32, 1000) && !needed.fits_at(u64::MAX - 63, u64::MAX));
    }
}
