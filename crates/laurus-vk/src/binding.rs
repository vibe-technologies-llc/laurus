use std::sync::Arc;

use ash::vk;

use crate::{
    device,
    error::{Error, Op, Result},
    retired::Retired,
    shader::{Binding, Count, Kind, Program},
};

pub const SEEN_BY: vk::ShaderStageFlags = vk::ShaderStageFlags::ALL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampler {
    SmoothHeldAtTheEdge,
}

impl Sampler {
    pub(crate) const ALL: [Self; 1] = [Self::SmoothHeldAtTheEdge];

    pub(crate) fn created(self, device: &ash::Device) -> Result<vk::Sampler> {
        let asked = match self {
            Self::SmoothHeldAtTheEdge => vk::SamplerCreateInfo::default()
                .mag_filter(vk::Filter::LINEAR)
                .min_filter(vk::Filter::LINEAR)
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .max_lod(vk::LOD_CLAMP_NONE),
        };

        unsafe { device.create_sampler(&asked, None) }.map_err(Op::CreatingASampler.failed())
    }
}

const fn descriptor_of(kind: Kind) -> vk::DescriptorType {
    match kind {
        Kind::UniformBuffer => vk::DescriptorType::UNIFORM_BUFFER,
        Kind::StorageBuffer { .. } => vk::DescriptorType::STORAGE_BUFFER,
        Kind::SampledImage => vk::DescriptorType::SAMPLED_IMAGE,
        Kind::StorageImage => vk::DescriptorType::STORAGE_IMAGE,
        Kind::CombinedImageSampler => vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
        Kind::Sampler => vk::DescriptorType::SAMPLER,
        Kind::AccelerationStructure => vk::DescriptorType::ACCELERATION_STRUCTURE_KHR,
    }
}

pub struct Laid {
    pub raw: vk::Pipeline,
    pub point: vk::PipelineBindPoint,
    pub layout: vk::PipelineLayout,
    pub sets: Vec<vk::DescriptorSetLayout>,
    pub bindings: &'static [Binding],
    pub pushed_bytes: u32,
    pub device: Arc<device::Shared>,
}

impl Laid {
    pub fn out(
        device: &Arc<device::Shared>,
        program: &Program,
        point: vk::PipelineBindPoint,
    ) -> Result<Self> {
        for binding in program.bindings {
            if binding.count != Count::One {
                return Err(Error::BindsMoreThanOne {
                    set: binding.set,
                    binding: binding.binding,
                });
            }
        }

        let raw = device.raw();
        let mut laid = Self {
            raw: vk::Pipeline::null(),
            point,
            layout: vk::PipelineLayout::null(),
            sets: Vec::new(),
            bindings: program.bindings,
            pushed_bytes: program.push_constant_bytes,
            device: Arc::clone(device),
        };
        let sets = program
            .bindings
            .iter()
            .map(|binding| binding.set + 1)
            .max()
            .unwrap_or(0);

        for set in 0..sets {
            let bindings: Vec<_> = program
                .bindings
                .iter()
                .filter(|binding| binding.set == set)
                .map(|binding| {
                    vk::DescriptorSetLayoutBinding::default()
                        .binding(binding.binding)
                        .descriptor_type(descriptor_of(binding.kind))
                        .descriptor_count(1)
                        .stage_flags(SEEN_BY)
                })
                .collect();
            let asked = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);

            laid.sets.push(
                unsafe { raw.create_descriptor_set_layout(&asked, None) }
                    .map_err(Op::CreatingADescriptorSetLayout.failed())?,
            );
        }

        let pushed = [vk::PushConstantRange::default()
            .stage_flags(SEEN_BY)
            .size(program.push_constant_bytes)];
        let pushed = if program.push_constant_bytes == 0 {
            &pushed[..0]
        } else {
            &pushed[..]
        };
        let asked = vk::PipelineLayoutCreateInfo::default()
            .set_layouts(&laid.sets)
            .push_constant_ranges(pushed);

        laid.layout = unsafe { raw.create_pipeline_layout(&asked, None) }
            .map_err(Op::CreatingAPipelineLayout.failed())?;

        Ok(laid)
    }

    pub fn is_of(&self, device: &Arc<device::Shared>) -> bool {
        Arc::ptr_eq(&self.device, device)
    }

    pub const fn takes(&self, pushed: &[u8]) -> Result<()> {
        if pushed.len() != self.pushed_bytes as usize {
            return Err(Error::PushedBytesDiffer {
                given: pushed.len(),
                wanted: self.pushed_bytes,
            });
        }

        Ok(())
    }

    pub fn bind(&self, commands: vk::CommandBuffer, sets: &[vk::DescriptorSet], pushed: &[u8]) {
        let raw = self.device.raw();

        unsafe {
            raw.cmd_bind_pipeline(commands, self.point, self.raw);

            if !sets.is_empty() {
                raw.cmd_bind_descriptor_sets(commands, self.point, self.layout, 0, sets, &[]);
            }

            if !pushed.is_empty() {
                raw.cmd_push_constants(commands, self.layout, SEEN_BY, 0, pushed);
            }
        }
    }
}

impl Drop for Laid {
    fn drop(&mut self) {
        self.device.retire(
            Retired::Pipeline {
                raw: self.raw,
                layout: self.layout,
                sets: std::mem::take(&mut self.sets),
            },
            None,
        );
    }
}

pub enum Filled {
    Image(vk::DescriptorImageInfo),
    Buffer(vk::DescriptorBufferInfo),
}

const SETS_OF_A_POOL: u32 = 64;
const DESCRIPTORS_OF_A_KIND_IN_A_POOL: u32 = 256;
const KINDS: [vk::DescriptorType; 7] = [
    vk::DescriptorType::UNIFORM_BUFFER,
    vk::DescriptorType::STORAGE_BUFFER,
    vk::DescriptorType::SAMPLED_IMAGE,
    vk::DescriptorType::STORAGE_IMAGE,
    vk::DescriptorType::COMBINED_IMAGE_SAMPLER,
    vk::DescriptorType::SAMPLER,
    vk::DescriptorType::ACCELERATION_STRUCTURE_KHR,
];

pub struct Sets {
    pools: Vec<vk::DescriptorPool>,
    current: usize,
    device: Arc<device::Shared>,
}

impl Sets {
    pub fn new(device: &Arc<device::Shared>) -> Self {
        Self {
            pools: Vec::new(),
            current: 0,
            device: Arc::clone(device),
        }
    }

    pub fn start_over(&mut self) -> Result<()> {
        self.current = 0;

        for pool in &self.pools {
            unsafe {
                self.device
                    .raw()
                    .reset_descriptor_pool(*pool, vk::DescriptorPoolResetFlags::empty())
            }
            .map_err(Op::CreatingADescriptorPool.failed())?;
        }

        Ok(())
    }

    fn pool(&mut self) -> Result<vk::DescriptorPool> {
        if let Some(pool) = self.pools.get(self.current) {
            return Ok(*pool);
        }

        let sizes = KINDS.map(|kind| {
            vk::DescriptorPoolSize::default()
                .ty(kind)
                .descriptor_count(DESCRIPTORS_OF_A_KIND_IN_A_POOL)
        });
        let asked = vk::DescriptorPoolCreateInfo::default()
            .max_sets(SETS_OF_A_POOL)
            .pool_sizes(&sizes);
        let pool = unsafe { self.device.raw().create_descriptor_pool(&asked, None) }
            .map_err(Op::CreatingADescriptorPool.failed())?;

        self.pools.push(pool);

        Ok(pool)
    }

    fn allocated(&mut self, layouts: &[vk::DescriptorSetLayout]) -> Result<Vec<vk::DescriptorSet>> {
        loop {
            let is_untouched = self.current == self.pools.len();
            let asked = vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(self.pool()?)
                .set_layouts(layouts);

            match unsafe { self.device.raw().allocate_descriptor_sets(&asked) } {
                Err(vk::Result::ERROR_OUT_OF_POOL_MEMORY | vk::Result::ERROR_FRAGMENTED_POOL)
                    if !is_untouched =>
                {
                    self.current += 1;
                }

                allocated => return allocated.map_err(Op::AllocatingDescriptorSets.failed()),
            }
        }
    }

    pub fn filled(
        &mut self,
        laid: &Laid,
        with: &[(Binding, Filled)],
    ) -> Result<Vec<vk::DescriptorSet>> {
        if laid.sets.is_empty() {
            return Ok(Vec::new());
        }

        let sets = self.allocated(&laid.sets)?;
        let written: Vec<_> = with
            .iter()
            .map(|(binding, filled)| {
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(sets[binding.set as usize])
                    .dst_binding(binding.binding)
                    .descriptor_type(descriptor_of(binding.kind));

                match filled {
                    Filled::Image(image) => write.image_info(std::slice::from_ref(image)),
                    Filled::Buffer(buffer) => write.buffer_info(std::slice::from_ref(buffer)),
                }
            })
            .collect();

        unsafe { self.device.raw().update_descriptor_sets(&written, &[]) };

        Ok(sets)
    }
}

impl Drop for Sets {
    fn drop(&mut self) {
        for pool in self.pools.drain(..) {
            self.device.retire(Retired::DescriptorPool(pool), None);
        }
    }
}
