use std::{
    mem,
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
    memory::Buffer,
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

#[derive(Clone, Default)]
pub struct Landing(Arc<AtomicBool>);

impl Landing {
    pub fn has_landed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub fn lands(&self) {
        self.0.store(true, Ordering::Release);
    }
}

pub struct Heap {
    buffer: Arc<Buffer>,
    spans: Arc<Mutex<Spans>>,
}

struct Taken {
    heap: Arc<Buffer>,
    spans: Arc<Mutex<Spans>>,
    span: Span,
    landing: Landing,
}

#[derive(Clone)]
pub struct Placed(Arc<Taken>);

impl Heap {
    pub fn new(device: &Device, bytes: u64) -> Result<Self> {
        let device = device.shared();
        let most = u64::from(device.limits().max_storage_buffer_range);

        if bytes == 0 || bytes > most {
            return Err(Error::HeapOfNoSize { bytes, most });
        }

        Ok(Self {
            buffer: Arc::new(Buffer::new(
                device,
                bytes,
                WHAT_A_HEAP_IS_FOR,
                Memory::OnTheDevice,
            )?),
            spans: Arc::new(Mutex::new(Spans::of(bytes))),
        })
    }

    pub fn bytes(&self) -> u64 {
        self.buffer.bytes()
    }

    pub fn free_bytes(&self) -> u64 {
        self.spans.lock().free_bytes()
    }

    pub(crate) fn buffer(&self) -> &Arc<Buffer> {
        &self.buffer
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        self.buffer.is_of(device)
    }

    pub(crate) fn place(&self, bytes: u64, alignment: u64, landing: &Landing) -> Result<Placed> {
        let mut spans = self.spans.lock();

        let span = spans.take(bytes, alignment).ok_or(Error::HeapFull {
            wanted: bytes,
            free: spans.free_bytes(),
        })?;

        drop(spans);

        Ok(Placed(Arc::new(Taken {
            heap: Arc::clone(&self.buffer),
            spans: Arc::clone(&self.spans),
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

    pub(crate) fn heap(&self) -> &Arc<Buffer> {
        &self.0.heap
    }

    pub(crate) fn is_waiting_for(&self, landing: &Landing) -> bool {
        Arc::ptr_eq(&self.0.landing.0, &landing.0)
    }
}

impl Drop for Taken {
    fn drop(&mut self) {
        let span = mem::replace(&mut self.span, Span::NOWHERE);

        self.heap.device().retire(
            Retired::Placed {
                spans: Arc::clone(&self.spans),
                span,
            },
            None,
        );
    }
}
