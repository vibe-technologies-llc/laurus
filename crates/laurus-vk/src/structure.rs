use std::{
    collections::BTreeMap,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU32, Ordering},
    },
};

use ash::vk;

use crate::{
    device::{self, Device},
    error::{Error, Memory, Op, Result},
    heap::Placed,
    memory::{Buffer, HeldFor},
    retired::Retired,
};

const POSITIONS: vk::Format = vk::Format::R16G16B16A16_SNORM;
const BYTES_OF_A_POSITION: u64 = 8;
const BYTES_OF_A_WORD: u64 = 4;
const BYTES_OF_A_TRIANGLE: u64 = 3 * BYTES_OF_A_WORD;
pub const BYTES_OF_AN_INSTANCE: usize = 64;

pub const STAYS_AS_BUILT: vk::BuildAccelerationStructureFlagsKHR =
    vk::BuildAccelerationStructureFlagsKHR::from_raw(
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE.as_raw()
            | vk::BuildAccelerationStructureFlagsKHR::ALLOW_COMPACTION.as_raw(),
    );
const IS_REFITTED: vk::BuildAccelerationStructureFlagsKHR =
    vk::BuildAccelerationStructureFlagsKHR::from_raw(
        vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE.as_raw()
            | vk::BuildAccelerationStructureFlagsKHR::ALLOW_UPDATE.as_raw(),
    );
const IS_BUILT_EVERY_FRAME: vk::BuildAccelerationStructureFlagsKHR =
    vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE;

#[derive(Clone, Copy)]
pub struct Triangles<'a> {
    pub vertices: &'a Placed,
    pub bytes_a_vertex: u32,
    pub indices: &'a Placed,
    pub first_triangle: u32,
    pub triangles: u32,
    pub is_opaque: bool,
}

pub struct Asked {
    pub vertices: Placed,
    pub bytes_a_vertex: u32,
    pub highest_vertex: u32,
    pub indices: Placed,
    pub first_triangle: u32,
    pub triangles: u32,
    pub is_opaque: bool,
    pub into: Arc<OnceLock<Built>>,
}

fn address_of(placed: &Placed) -> vk::DeviceAddress {
    placed.heap().address() + placed.offset()
}

impl Asked {
    pub fn of(triangles: &Triangles<'_>) -> Result<Self> {
        let Triangles {
            vertices,
            bytes_a_vertex,
            indices,
            first_triangle,
            triangles,
            is_opaque,
        } = *triangles;

        let stride = u64::from(bytes_a_vertex);
        let count = vertices.bytes().checked_div(stride).unwrap_or(0);
        let ends = u64::from(first_triangle) + u64::from(triangles);
        let highest = count
            .checked_sub(1)
            .and_then(|last| u32::try_from(last).ok());

        match highest {
            Some(highest_vertex)
                if triangles > 0
                    && ends * BYTES_OF_A_TRIANGLE <= indices.bytes()
                    && stride >= BYTES_OF_A_POSITION =>
            {
                Ok(Self {
                    vertices: vertices.clone(),
                    bytes_a_vertex,
                    highest_vertex,
                    indices: indices.clone(),
                    first_triangle,
                    triangles,
                    is_opaque,
                    into: Arc::default(),
                })
            }

            _ => Err(Error::NoTriangles),
        }
    }

    pub fn geometry(&self) -> vk::AccelerationStructureGeometryKHR<'static> {
        self.geometry_over(&self.vertices)
    }

    fn geometry_over(&self, vertices: &Placed) -> vk::AccelerationStructureGeometryKHR<'static> {
        vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .flags(if self.is_opaque {
                vk::GeometryFlagsKHR::OPAQUE
            } else {
                vk::GeometryFlagsKHR::NO_DUPLICATE_ANY_HIT_INVOCATION
            })
            .geometry(vk::AccelerationStructureGeometryDataKHR {
                triangles: vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                    .vertex_format(POSITIONS)
                    .vertex_data(vk::DeviceOrHostAddressConstKHR {
                        device_address: address_of(vertices),
                    })
                    .vertex_stride(u64::from(self.bytes_a_vertex))
                    .max_vertex(self.highest_vertex)
                    .index_type(vk::IndexType::UINT32)
                    .index_data(vk::DeviceOrHostAddressConstKHR {
                        device_address: address_of(&self.indices)
                            + u64::from(self.first_triangle) * BYTES_OF_A_TRIANGLE,
                    }),
            })
    }
}

pub const HOLDS_A_STRUCTURE: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR.as_raw()
        | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS.as_raw(),
);
pub const IS_SCRATCH: vk::BufferUsageFlags = vk::BufferUsageFlags::from_raw(
    vk::BufferUsageFlags::STORAGE_BUFFER.as_raw()
        | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS.as_raw(),
);

pub struct Built {
    raw: vk::AccelerationStructureKHR,
    address: vk::DeviceAddress,
    buffer: Buffer,
    device: Arc<device::Shared>,
}

impl Built {
    pub fn new(
        device: &Arc<device::Shared>,
        bytes: u64,
        level: vk::AccelerationStructureTypeKHR,
    ) -> Result<Self> {
        Self::within(
            Buffer::new(
                device,
                bytes,
                HOLDS_A_STRUCTURE,
                (Memory::OnTheDevice, HeldFor::Structures),
            )?,
            level,
        )
    }

    pub fn within(buffer: Buffer, level: vk::AccelerationStructureTypeKHR) -> Result<Self> {
        let device = Arc::clone(buffer.device());

        let asked = vk::AccelerationStructureCreateInfoKHR::default()
            .buffer(buffer.raw())
            .size(buffer.bytes())
            .ty(level);
        let calls = device.structures();

        let raw = unsafe { calls.create_acceleration_structure(&asked, None) }
            .map_err(Op::CreatingAStructure.failed())?;
        let addressed =
            vk::AccelerationStructureDeviceAddressInfoKHR::default().acceleration_structure(raw);

        Ok(Self {
            raw,
            address: unsafe { calls.get_acceleration_structure_device_address(&addressed) },
            buffer,
            device,
        })
    }

    pub const fn raw(&self) -> vk::AccelerationStructureKHR {
        self.raw
    }

    pub const fn bytes(&self) -> u64 {
        self.buffer.bytes()
    }

    pub fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }
}

impl Drop for Built {
    fn drop(&mut self) {
        self.device.retire(Retired::Structure(self.raw), None);
    }
}

#[derive(Clone)]
pub struct Bottom {
    pub(crate) built: Arc<OnceLock<Built>>,
}

impl Bottom {
    pub fn has_landed(&self) -> bool {
        self.built.get().is_some()
    }

    pub fn bytes(&self) -> u64 {
        self.built.get().map_or(0, Built::bytes)
    }

    pub fn address(&self) -> Option<u64> {
        self.built.get().map(|built| built.address)
    }

    pub(crate) fn stands_on(&self, device: &Arc<device::Shared>) -> Result<()> {
        let built = self.built.get().ok_or(Error::NotLoadedYet)?;

        if built.is_of(device) {
            Ok(())
        } else {
            Err(Error::OfAnotherDevice)
        }
    }
}

pub struct Bottoms {
    device: Arc<device::Shared>,
    of: BTreeMap<u64, Arc<OnceLock<Built>>>,
}

impl Bottoms {
    pub fn new(device: &Device) -> Self {
        Self {
            device: Arc::clone(device.shared()),
            of: BTreeMap::new(),
        }
    }

    pub fn hold(&mut self, bottom: &Bottom) -> Result<()> {
        bottom.stands_on(&self.device)?;

        let address = bottom.address().ok_or(Error::NotLoadedYet)?;

        self.of.insert(address, Arc::clone(&bottom.built));

        Ok(())
    }

    pub fn let_go(&mut self, bottom: &Bottom) {
        if let Some(address) = bottom.address() {
            self.of.remove(&address);
        }
    }

    pub(crate) fn stand_on(&self, device: &Arc<device::Shared>) -> Result<()> {
        if Arc::ptr_eq(&self.device, device) {
            Ok(())
        } else {
            Err(Error::OfAnotherDevice)
        }
    }
}

pub struct Bending {
    bottom: Bottom,
    asked: Asked,
    scratch: u64,
    refitted: AtomicU32,
}

const NEVER_BUILT: u32 = u32::MAX;

impl Bending {
    pub fn new(device: &Device, triangles: &Triangles<'_>) -> Result<Self> {
        let device = device.shared();
        let asked = Asked::of(triangles)?;

        for placed in [&asked.vertices, &asked.indices] {
            if !placed.heap().is_of(device) {
                return Err(Error::OfAnotherDevice);
            }
        }

        let level = vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL;
        let geometries = [asked.geometry()];

        let sizes = sizes_of(
            device,
            &asking(level, IS_REFITTED, &geometries),
            asked.triangles,
        );

        asked
            .into
            .set(Built::new(device, sizes.structure, level)?)
            .ok();

        Ok(Self {
            bottom: Bottom {
                built: Arc::clone(&asked.into),
            },
            asked,
            scratch: sizes.scratch.next_multiple_of(device.scratch_alignment()),
            refitted: AtomicU32::new(NEVER_BUILT),
        })
    }

    pub const fn bottom(&self) -> &Bottom {
        &self.bottom
    }

    pub(crate) fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        self.asked.indices.heap().is_of(device)
    }

    pub(crate) const fn scratch(&self) -> u64 {
        self.scratch
    }

    pub(crate) fn refitted(&self) -> Option<u32> {
        let refitted = self.refitted.load(Ordering::Relaxed);

        (refitted != NEVER_BUILT).then_some(refitted)
    }

    pub(crate) fn fits_over(&self, vertices: &Placed) -> bool {
        vertices.bytes() >= self.asked.vertices.bytes()
            && vertices.offset().is_multiple_of(BYTES_OF_A_WORD)
    }

    pub(crate) fn record(
        &self,
        commands: vk::CommandBuffer,
        vertices: &Placed,
        scratch: vk::DeviceAddress,
        from_nothing: bool,
    ) {
        let Some(built) = self.bottom.built.get() else {
            return;
        };
        let geometries = [self.asked.geometry_over(vertices)];

        let asked = asking(
            vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL,
            IS_REFITTED,
            &geometries,
        )
        .dst_acceleration_structure(built.raw())
        .scratch_data(vk::DeviceOrHostAddressKHR {
            device_address: scratch,
        });
        let asked = if from_nothing {
            asked
        } else {
            asked
                .mode(vk::BuildAccelerationStructureModeKHR::UPDATE)
                .src_acceleration_structure(built.raw())
        };
        let range = [vk::AccelerationStructureBuildRangeInfoKHR::default()
            .primitive_count(self.asked.triangles)];

        unsafe {
            built.device.structures().cmd_build_acceleration_structures(
                commands,
                &[asked],
                &[&range],
            );
        }

        let refitted = if from_nothing {
            0
        } else {
            self.refitted().unwrap_or(0).saturating_add(1)
        };

        self.refitted
            .store(refitted.min(NEVER_BUILT - 1), Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
pub struct Instance<'a> {
    pub of: &'a Bottom,
    pub rows: [[f32; 4]; 3],
    pub number: u32,
    pub mask: u8,
}

const BITS_OF_A_NUMBER: u32 = 24;
const IS_SEEN_FROM_BOTH_SIDES: u32 =
    vk::GeometryInstanceFlagsKHR::TRIANGLE_FACING_CULL_DISABLE.as_raw();

impl Instance<'_> {
    pub fn written(&self, device: &Device) -> Result<[u8; BYTES_OF_AN_INSTANCE]> {
        self.written_for(device.shared())
    }

    pub(crate) fn written_for(
        &self,
        device: &Arc<device::Shared>,
    ) -> Result<[u8; BYTES_OF_AN_INSTANCE]> {
        self.of.stands_on(device)?;

        let address = self.of.address().ok_or(Error::NotLoadedYet)?;

        if self.number >> BITS_OF_A_NUMBER != 0 {
            return Err(Error::InstanceNumberTooLarge {
                number: self.number,
            });
        }

        let mut bytes = [0; BYTES_OF_AN_INSTANCE];

        let (rows, rest) = bytes.split_at_mut(48);

        for (part, into) in self.rows.iter().flatten().zip(rows.as_chunks_mut::<4>().0) {
            into.copy_from_slice(&part.to_ne_bytes());
        }

        rest[..4].copy_from_slice(
            &(self.number | (u32::from(self.mask) << BITS_OF_A_NUMBER)).to_ne_bytes(),
        );
        rest[4..8].copy_from_slice(&(IS_SEEN_FROM_BOTH_SIDES << BITS_OF_A_NUMBER).to_ne_bytes());
        rest[8..].copy_from_slice(&address.to_ne_bytes());

        Ok(bytes)
    }
}

pub fn placed_at(address: vk::DeviceAddress) -> vk::AccelerationStructureGeometryKHR<'static> {
    vk::AccelerationStructureGeometryKHR::default()
        .geometry_type(vk::GeometryTypeKHR::INSTANCES)
        .geometry(vk::AccelerationStructureGeometryDataKHR {
            instances: vk::AccelerationStructureGeometryInstancesDataKHR::default().data(
                vk::DeviceOrHostAddressConstKHR {
                    device_address: address,
                },
            ),
        })
}

pub fn asking<'a>(
    level: vk::AccelerationStructureTypeKHR,
    flags: vk::BuildAccelerationStructureFlagsKHR,
    geometries: &'a [vk::AccelerationStructureGeometryKHR<'a>],
) -> vk::AccelerationStructureBuildGeometryInfoKHR<'a> {
    vk::AccelerationStructureBuildGeometryInfoKHR::default()
        .ty(level)
        .flags(flags)
        .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
        .geometries(geometries)
}

#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    pub structure: u64,
    pub scratch: u64,
}

pub fn sizes_of(
    device: &device::Shared,
    asked: &vk::AccelerationStructureBuildGeometryInfoKHR<'_>,
    most: u32,
) -> Sizes {
    let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();

    unsafe {
        device.structures().get_acceleration_structure_build_sizes(
            vk::AccelerationStructureBuildTypeKHR::DEVICE,
            asked,
            &[most],
            &mut sizes,
        );
    }

    Sizes {
        structure: sizes.acceleration_structure_size,
        scratch: sizes.build_scratch_size.max(sizes.update_scratch_size),
    }
}

pub fn sizes_of_a_top(device: &device::Shared, most: u32) -> Sizes {
    sizes_of(
        device,
        &asking(
            vk::AccelerationStructureTypeKHR::TOP_LEVEL,
            IS_BUILT_EVERY_FRAME,
            &[placed_at(0)],
        ),
        most,
    )
}

pub fn build_top(
    commands: vk::CommandBuffer,
    (built, scratch): (&Built, &Buffer),
    instances: vk::DeviceAddress,
    count: u32,
) {
    let device = &built.device;
    let geometries = [placed_at(instances)];

    let asked = asking(
        vk::AccelerationStructureTypeKHR::TOP_LEVEL,
        IS_BUILT_EVERY_FRAME,
        &geometries,
    )
    .dst_acceleration_structure(built.raw())
    .scratch_data(vk::DeviceOrHostAddressKHR {
        device_address: aligned_for_scratch(device, scratch),
    });
    let range = [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(count)];

    unsafe {
        device
            .structures()
            .cmd_build_acceleration_structures(commands, &[asked], &[&range]);
    }
}

pub const fn bytes_of_scratch(device: &device::Shared, bytes: u64) -> u64 {
    bytes + device.scratch_alignment()
}

pub fn scratch_of(device: &Arc<device::Shared>, bytes: u64) -> Result<Buffer> {
    Buffer::new(
        device,
        bytes_of_scratch(device, bytes),
        IS_SCRATCH,
        (Memory::OnTheDevice, HeldFor::Staging),
    )
}

pub fn aligned_for_scratch(device: &device::Shared, scratch: &Buffer) -> vk::DeviceAddress {
    scratch
        .address()
        .next_multiple_of(device.scratch_alignment())
}
