use std::{
    ptr::{self, NonNull},
    slice,
    sync::Arc,
};

use ash::vk;

use crate::{
    device,
    error::{Error, Memory, Op, Result},
    format::Format,
    retired::Retired,
    spans::{Span, Spans},
};

const BYTES_OF_A_BLOCK: u64 = 64 << 20;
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
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryUse {
    pub reserved: u64,
    pub used: u64,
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
}

pub struct Held {
    block: usize,
    span: Span,
    raw: vk::DeviceMemory,
    mapped: Option<Mapped>,
}

impl Held {
    fn within(index: usize, block: &Block, span: Span) -> Self {
        let offset = usize::try_from(span.offset()).unwrap_or(usize::MAX);

        Self {
            block: index,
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
}

pub struct Allocator {
    blocks: Vec<Option<Block>>,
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
            offered,
        }
    }

    pub fn in_use(&self) -> MemoryUse {
        self.blocks
            .iter()
            .flatten()
            .fold(MemoryUse::default(), |sum, block| MemoryUse {
                reserved: sum.reserved + block.bytes,
                used: sum.used + block.bytes - block.spans.free_bytes(),
            })
    }

    pub fn hold(
        &mut self,
        device: &ash::Device,
        needed: vk::MemoryRequirements,
        wanted: Memory,
        holding: Holding,
    ) -> Result<Held> {
        let kind = wanted
            .in_order_of_preference()
            .into_iter()
            .find_map(|wanted| kind_of(&self.offered, needed.memory_type_bits, wanted))
            .ok_or(Error::NoMemoryOfTheKind { wanted })?;
        let already = self
            .blocks
            .iter_mut()
            .enumerate()
            .find_map(|(index, block)| {
                let block = block
                    .as_mut()
                    .filter(|block| block.kind == kind && block.holding == holding)?;
                let span = block.spans.take(needed.size, needed.alignment)?;

                Some(Held::within(index, block, span))
            });

        match already {
            Some(held) => Ok(held),
            None => self.reserved(device, needed.size, kind, wanted, holding),
        }
    }

    fn reserved(
        &mut self,
        device: &ash::Device,
        needed: u64,
        kind: u32,
        wanted: Memory,
        holding: Holding,
    ) -> Result<Held> {
        let bytes = bytes_of_a_block_holding(needed);
        let mut addressed =
            vk::MemoryAllocateFlagsInfo::default().flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
        let allocated = vk::MemoryAllocateInfo::default()
            .allocation_size(bytes)
            .memory_type_index(kind);

        let allocated = match holding {
            Holding::Buffers => allocated.push_next(&mut addressed),
            Holding::Images => allocated,
        };
        let raw = unsafe { device.allocate_memory(&allocated, None) }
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

        let (spans, first) = Spans::holding_first(bytes, needed);
        let block = Block {
            raw,
            kind,
            holding,
            spans,
            bytes,
            mapped,
        };
        let index = self
            .blocks
            .iter()
            .position(Option::is_none)
            .unwrap_or(self.blocks.len());

        let held = Held::within(index, &block, first);

        if index == self.blocks.len() {
            self.blocks.push(Some(block));
        } else {
            self.blocks[index] = Some(block);
        }

        Ok(held)
    }

    pub fn give_back(&mut self, device: &ash::Device, held: Held) {
        let Some(slot) = self.blocks.get_mut(held.block) else {
            return;
        };
        let Some(block) = slot else {
            return;
        };

        block.spans.give_back(held.span);

        if block.spans.is_whole() {
            unsafe { device.free_memory(block.raw, None) };

            *slot = None;
        }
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

pub struct Buffer {
    raw: vk::Buffer,
    held: Option<Held>,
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

        let asked = vk::BufferCreateInfo::default()
            .flags(flags)
            .size(bytes)
            .usage(usage)
            .sharing_mode(sharing)
            .queue_family_indices(families);
        let buffer = Self {
            raw: unsafe { device.raw().create_buffer(&asked, None) }
                .map_err(Op::CreatingABuffer.failed())?,
            held: None,
            bytes,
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
        wanted: Memory,
    ) -> Result<Self> {
        let (mut buffer, needed) =
            Self::unbound(device, bytes, usage, vk::BufferCreateFlags::empty())?;
        let held = device.hold(needed, wanted, Holding::Buffers)?;

        let bound = unsafe {
            device
                .raw()
                .bind_buffer_memory(buffer.raw, held.raw(), held.offset())
        };

        buffer.held = Some(held);
        bound.map_err(Op::BindingMemory.failed())?;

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

pub struct Image {
    raw: vk::Image,
    view: vk::ImageView,
    held: Option<Held>,
    device: Arc<device::Shared>,
}

impl Image {
    pub fn new(
        device: &Arc<device::Shared>,
        format: Format,
        extent: vk::Extent2D,
        usage: vk::ImageUsageFlags,
    ) -> Result<Self> {
        Self::with_levels(device, format, extent, 1, usage)
    }

    pub fn with_levels(
        device: &Arc<device::Shared>,
        format: Format,
        extent: vk::Extent2D,
        levels: u32,
        usage: vk::ImageUsageFlags,
    ) -> Result<Self> {
        let most = device.largest_picture();

        if extent.width > most || extent.height > most {
            return Err(Error::PictureTooLarge {
                width: extent.width,
                height: extent.height,
                most,
            });
        }

        let (sharing, families) = if usage.contains(vk::ImageUsageFlags::TRANSFER_DST) {
            shared_between(device.families())
        } else {
            NOT_SHARED
        };

        let asked = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format.in_vulkan())
            .extent(extent.into())
            .mip_levels(levels)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(sharing)
            .queue_family_indices(families)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let mut image = Self {
            raw: unsafe { device.raw().create_image(&asked, None) }
                .map_err(Op::CreatingAnImage.failed())?,
            view: vk::ImageView::null(),
            held: None,
            device: Arc::clone(device),
        };

        let needed = unsafe { device.raw().get_image_memory_requirements(image.raw) };
        let held = device.hold(needed, Memory::OnTheDevice, Holding::Images)?;
        let bound = unsafe {
            device
                .raw()
                .bind_image_memory(image.raw, held.raw(), held.offset())
        };

        image.held = Some(held);
        bound.map_err(Op::BindingMemory.failed())?;

        let viewed = vk::ImageViewCreateInfo::default()
            .image(image.raw)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format.in_vulkan())
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: format.aspect(),
                ..WHOLE_COLOUR_IMAGE
            });

        image.view = unsafe { device.raw().create_image_view(&viewed, None) }
            .map_err(Op::CreatingAnImageView.failed())?;

        Ok(image)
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

    use super::{BYTES_OF_A_BLOCK, bytes_of_a_block_holding, kind_of};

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
}
