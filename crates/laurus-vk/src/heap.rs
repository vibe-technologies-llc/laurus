use std::{
    mem,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use ash::vk;
use parking_lot::Mutex;

use crate::{
    device::{self, Device},
    error::{Error, Memory, Result},
    memory::{Buffer, Held, HeldFor, Holding},
    queue::Lane,
    retired::Retired,
    spans::{Span, Spans},
};

const WHAT_A_HEAP_IS_FOR: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::INDEX_BUFFER.as_raw()
        | vk::BufferUsageFlags::TRANSFER_DST.as_raw()
        | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS.as_raw()
        | vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR.as_raw(),
);

pub const BYTES_OF_A_CHUNK: u64 = 16 << 20;
const EMPTY_CHUNKS_KEPT: usize = 2;

#[derive(Clone, Default)]
pub struct Landing(Arc<AtomicBool>);

impl Landing {
    pub fn has_landed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn lands(&self) {
        self.0.store(true, Ordering::Release);
    }
}

#[derive(Default)]
struct Chunk {
    held: Option<Held>,
    stretches: u32,
}

impl Chunk {
    const fn is_held_for_nothing(&self) -> bool {
        self.stretches == 0 && self.held.is_some()
    }
}

pub struct Ground {
    buffer: vk::Buffer,
    needed: vk::MemoryRequirements,
    spans: Spans,
    chunks: Vec<Chunk>,
}

struct Reserve {
    buffer: Buffer,
    ground: Arc<Mutex<Ground>>,
}

#[derive(Clone)]
pub struct Heap {
    reserve: Arc<Reserve>,
    bytes: u64,
}

struct Taken {
    reserve: Arc<Reserve>,
    span: Span,
    landing: Landing,
}

#[derive(Clone)]
pub struct Placed(Arc<Taken>);

impl Ground {
    fn chunks_under(&self, span: &Span) -> Range<usize> {
        let each = self.needed.size;
        let first = span.offset() / each;
        let past = (span.offset() + span.bytes()).div_ceil(each);

        first as usize..(past as usize).min(self.chunks.len())
    }

    fn bound(&self, chunk: usize, held: Option<&Held>) -> vk::SparseMemoryBind {
        let bound = vk::SparseMemoryBind::default()
            .resource_offset(chunk as u64 * self.needed.size)
            .size(self.needed.size);

        held.map_or(bound, |held| {
            bound.memory(held.raw()).memory_offset(held.offset())
        })
    }

    fn hold_what_is_under(&mut self, device: &device::Shared, span: &Span) -> Result<()> {
        let mut bound = Vec::new();
        let mut held = Vec::new();

        for chunk in self.chunks_under(span) {
            if self.chunks[chunk].held.is_none() {
                match device.hold(
                    self.needed.into(),
                    Memory::OnTheDevice,
                    (Holding::Buffers, HeldFor::Meshes),
                ) {
                    Ok(memory) => {
                        bound.push(self.bound(chunk, Some(&memory)));
                        held.push((chunk, memory));
                    }

                    Err(error) => {
                        device.let_go(held.into_iter().map(|(_, memory)| memory));

                        return Err(error);
                    }
                }
            }
        }

        if !bound.is_empty()
            && let Err(error) = device.bind(Lane::Loads, self.buffer, &bound)
        {
            device.let_go(held.into_iter().map(|(_, memory)| memory));

            return Err(error);
        }

        for (chunk, memory) in held {
            self.chunks[chunk].held = Some(memory);
        }

        for chunk in self.chunks_under(span) {
            self.chunks[chunk].stretches += 1;
        }

        Ok(())
    }

    fn take(&mut self, device: &device::Shared, bytes: u64, alignment: u64) -> Result<Span> {
        let span = self
            .spans
            .take(bytes, alignment)
            .ok_or_else(|| Error::HeapFull {
                wanted: bytes,
                free: self.spans.free_bytes(),
            })?;

        match self.hold_what_is_under(device, &span) {
            Ok(()) => Ok(span),

            Err(error) => {
                self.spans.give_back(span);

                Err(error)
            }
        }
    }

    pub fn give_back(&mut self, device: &device::Shared, span: Span) {
        for chunk in self.chunks_under(&span) {
            self.chunks[chunk].stretches -= 1;
        }

        self.spans.give_back(span);

        let for_nothing: Vec<_> = (0..self.chunks.len())
            .filter(|chunk| self.chunks[*chunk].is_held_for_nothing())
            .skip(EMPTY_CHUNKS_KEPT)
            .collect();
        let unbound: Vec<_> = for_nothing
            .iter()
            .map(|chunk| self.bound(*chunk, None))
            .collect();

        if !unbound.is_empty() && device.bind(Lane::Loads, self.buffer, &unbound).is_ok() {
            device.let_go(
                for_nothing
                    .into_iter()
                    .filter_map(|chunk| self.chunks[chunk].held.take()),
            );
        }
    }
}

impl Drop for Reserve {
    fn drop(&mut self) {
        let mut ground = self.ground.lock();

        self.buffer.device().let_go(
            ground
                .chunks
                .iter_mut()
                .filter_map(|chunk| chunk.held.take()),
        );
    }
}

impl Heap {
    pub fn new(device: &Device) -> Result<Self> {
        Self::no_larger_than(device, device.shared().largest_heap())
    }

    pub fn no_larger_than(device: &Device, bytes: u64) -> Result<Self> {
        let device = device.shared();
        let most = device.largest_heap();

        if bytes == 0 || bytes > most {
            return Err(Error::HeapOfNoSize { bytes, most });
        }

        let reserved = bytes.next_multiple_of(BYTES_OF_A_CHUNK);
        let (buffer, needed) = Buffer::holding_nothing(device, reserved, WHAT_A_HEAP_IS_FOR)?;
        let needed = vk::MemoryRequirements {
            size: BYTES_OF_A_CHUNK.next_multiple_of(needed.alignment),
            ..needed
        };

        let ground = Ground {
            buffer: buffer.raw(),
            needed,
            spans: Spans::of(bytes),
            chunks: (0..reserved.div_ceil(needed.size))
                .map(|_| Chunk::default())
                .collect(),
        };

        Ok(Self {
            reserve: Arc::new(Reserve {
                buffer,
                ground: Arc::new(Mutex::new(ground)),
            }),
            bytes,
        })
    }

    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn free_bytes(&self) -> u64 {
        self.reserve.ground.lock().spans.free_bytes()
    }

    pub fn held_bytes(&self) -> u64 {
        let ground = self.reserve.ground.lock();
        let held = ground.chunks.iter().filter(|chunk| chunk.held.is_some());

        held.count() as u64 * ground.needed.size
    }

    pub(crate) fn buffer(&self) -> &Buffer {
        &self.reserve.buffer
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        self.buffer().is_of(device)
    }

    pub fn room(&self, bytes: u64, alignment: u64) -> Result<Placed> {
        let landing = Landing::default();
        let placed = self.place(bytes, alignment, &landing)?;

        landing.lands();

        Ok(placed)
    }

    pub(crate) fn place(&self, bytes: u64, alignment: u64, landing: &Landing) -> Result<Placed> {
        let device = self.buffer().device();
        let span = self.reserve.ground.lock().take(device, bytes, alignment)?;

        Ok(Placed(Arc::new(Taken {
            reserve: Arc::clone(&self.reserve),
            span,
            landing: landing.clone(),
        })))
    }
}

impl Placed {
    pub fn offset(&self) -> u64 {
        self.0.span.offset()
    }

    pub fn bytes(&self) -> u64 {
        self.0.span.bytes()
    }

    pub fn has_landed(&self) -> bool {
        self.0.landing.has_landed()
    }

    pub(crate) fn heap(&self) -> &Buffer {
        &self.0.reserve.buffer
    }

    pub(crate) fn is_waiting_for(&self, landing: &Landing) -> bool {
        self.0.landing.is(landing)
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        let span = mem::replace(&mut self.span, Span::NOWHERE);

        self.reserve.buffer.device().retire(
            Retired::Placed {
                ground: Arc::clone(&self.reserve.ground),
                span,
            },
            None,
        );
    }
}
