use std::{mem, slice, sync::Arc};

use ash::vk;
use laurus_core::{Edge, Edges, Filter, Sampling};
use parking_lot::Mutex;

use crate::{
    device,
    error::{Error, Op, Result},
    launch::Regions,
    pipeline::{Made, Recipe},
    retired::Retired,
    shader::{Binding, Count, Kind, Program, Words},
    texture,
};

const ANISOTROPY: f32 = 8.0;
const HELD: Edges = Edges {
    across: Edge::Held,
    down: Edge::Held,
};
pub const SEEN_BY: vk::ShaderStageFlags = vk::ShaderStageFlags::ALL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampler {
    SmoothHeldAtTheEdge,
    SmoothRepeated,
    ExactHeldAtTheEdge,
}

impl Sampler {
    pub(crate) const ALL: [Self; 3] = [
        Self::SmoothHeldAtTheEdge,
        Self::SmoothRepeated,
        Self::ExactHeldAtTheEdge,
    ];

    pub(crate) fn created(self, device: &ash::Device) -> Result<vk::Sampler> {
        match self {
            Self::SmoothHeldAtTheEdge => made(device, &smooth_past(HELD)),
            Self::SmoothRepeated => of_a_texture(device, Sampling::SMOOTH_AND_REPEATED),

            Self::ExactHeldAtTheEdge => made(
                device,
                &nearest_past(HELD).mipmap_mode(vk::SamplerMipmapMode::NEAREST),
            ),
        }
    }
}

const fn address_past(edge: Edge) -> vk::SamplerAddressMode {
    match edge {
        Edge::Repeated => vk::SamplerAddressMode::REPEAT,
        Edge::Held => vk::SamplerAddressMode::CLAMP_TO_EDGE,
        Edge::Mirrored => vk::SamplerAddressMode::MIRRORED_REPEAT,
    }
}

fn smooth_past(edges: Edges) -> vk::SamplerCreateInfo<'static> {
    vk::SamplerCreateInfo::default()
        .mag_filter(vk::Filter::LINEAR)
        .min_filter(vk::Filter::LINEAR)
        .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
        .address_mode_u(address_past(edges.across))
        .address_mode_v(address_past(edges.down))
        .address_mode_w(address_past(edges.down))
        .max_lod(vk::LOD_CLAMP_NONE)
}

fn made(device: &ash::Device, asked: &vk::SamplerCreateInfo<'_>) -> Result<vk::Sampler> {
    unsafe { device.create_sampler(asked, None) }.map_err(Op::CreatingASampler.failed())
}

fn nearest_past(edges: Edges) -> vk::SamplerCreateInfo<'static> {
    smooth_past(edges)
        .mag_filter(vk::Filter::NEAREST)
        .min_filter(vk::Filter::NEAREST)
}

pub fn of_a_texture(device: &ash::Device, sampling: Sampling) -> Result<vk::Sampler> {
    match sampling.filter {
        Filter::Smooth => made(
            device,
            &smooth_past(sampling.edges)
                .anisotropy_enable(true)
                .max_anisotropy(ANISOTROPY),
        ),

        Filter::Nearest => made(device, &nearest_past(sampling.edges)),
    }
}

pub fn is_the_table_of_textures(binding: &Binding) -> bool {
    binding.count == Count::Unbounded
        && binding.kind == Kind::SampledImage
        && binding.binding == texture::TEXTURES_AT
}

fn is_how_textures_go_on(binding: &Binding) -> bool {
    binding.count == Count::Many(u32::from(Sampling::COUNT))
        && binding.kind == Kind::Sampler
        && binding.binding == texture::SAMPLERS_AT
}

fn is_in_the_set_of_the_table(binding: &Binding, bindings: &[Binding]) -> bool {
    bindings
        .iter()
        .any(|other| other.set == binding.set && is_the_table_of_textures(other))
}

pub fn is_the_devices_own(binding: &Binding, bindings: &[Binding]) -> bool {
    (is_the_table_of_textures(binding) || is_how_textures_go_on(binding))
        && is_in_the_set_of_the_table(binding, bindings)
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
    made: Mutex<Option<Made>>,
    recipe: Recipe,
    pub spirv: Words,
    pub layout: vk::PipelineLayout,
    pub sets: Vec<vk::DescriptorSetLayout>,
    pub textures_at: Option<usize>,
    pub bindings: &'static [Binding],
    pub names: &'static [&'static str],
    pub used: &'static [Binding],
    pub program: &'static str,
    pub pushed_bytes: u32,
    pub device: Arc<device::Shared>,
}

impl Laid {
    pub fn out(
        device: &Arc<device::Shared>,
        program: &Program,
        spirv: Words,
        recipe: Recipe,
    ) -> Result<Self> {
        for binding in program.bindings {
            let is_fit = if is_in_the_set_of_the_table(binding, program.bindings) {
                is_the_devices_own(binding, program.bindings)
            } else {
                binding.count == Count::One
            };

            if !is_fit {
                return Err(Error::BindsMoreThanOne {
                    set: binding.set,
                    binding: binding.binding,
                });
            }
        }

        let raw = device.raw();
        let mut laid = Self {
            made: Mutex::default(),
            recipe,
            spirv,
            layout: vk::PipelineLayout::null(),
            sets: Vec::new(),
            textures_at: None,
            bindings: program.bindings,
            names: program.names,
            used: program.used,
            program: program.name,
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
            if program
                .bindings
                .iter()
                .any(|binding| binding.set == set && is_the_table_of_textures(binding))
            {
                laid.sets
                    .push(device.with_the_textures(|table, raw| table.layout_alike(raw))?);
                laid.textures_at = Some(set as usize);

                continue;
            }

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

    pub fn name_of(&self, binding: &Binding) -> Option<&'static str> {
        let at = self.bindings.iter().position(|bound| bound == binding)?;

        self.names.get(at).copied()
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

    pub fn compiled(&self) -> Result<vk::Pipeline> {
        let mut made = self.made.lock();

        match &*made {
            Some(made) => Ok(made.raw),
            None => Ok(made.insert(self.recipe.compiled(self)?).raw),
        }
    }

    pub fn regions(&self) -> Option<Regions> {
        let made = self.made.lock();

        Some(made.as_ref()?.table.as_ref()?.regions())
    }

    pub fn runs_at(&self) -> vk::PipelineStageFlags2 {
        match self.recipe.bound_at() {
            vk::PipelineBindPoint::RAY_TRACING_KHR => {
                vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR
            }

            vk::PipelineBindPoint::GRAPHICS => vk::PipelineStageFlags2::ALL_GRAPHICS,
            _ => vk::PipelineStageFlags2::COMPUTE_SHADER,
        }
    }

    pub fn bind(
        &self,
        commands: vk::CommandBuffer,
        sets: &[vk::DescriptorSet],
        pushed: &[u8],
    ) -> Result<()> {
        let compiled = self.compiled()?;
        let point = self.recipe.bound_at();
        let raw = self.device.raw();

        unsafe {
            raw.cmd_bind_pipeline(commands, point, compiled);

            if !sets.is_empty() {
                raw.cmd_bind_descriptor_sets(commands, point, self.layout, 0, sets, &[]);
            }

            if !pushed.is_empty() {
                raw.cmd_push_constants(commands, self.layout, SEEN_BY, 0, pushed);
            }
        }

        Ok(())
    }
}

impl Drop for Laid {
    fn drop(&mut self) {
        self.device.retire(
            Retired::Pipeline {
                raw: self
                    .made
                    .get_mut()
                    .take()
                    .map_or_else(vk::Pipeline::null, |made| made.raw),
                layout: self.layout,
                sets: mem::take(&mut self.sets),
            },
            None,
        );
    }
}

pub enum Filled {
    Image(vk::DescriptorImageInfo),
    Buffer(vk::DescriptorBufferInfo),
    Structure(vk::AccelerationStructureKHR),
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

        let table = laid.textures_at;
        let asked: Vec<_> = laid
            .sets
            .iter()
            .enumerate()
            .filter(|(index, _)| Some(*index) != table)
            .map(|(_, set)| *set)
            .collect();
        let mut sets = if asked.is_empty() {
            Vec::new()
        } else {
            self.allocated(&asked)?
        };

        if let Some(index) = table {
            sets.insert(index, self.device.with_the_textures(|table, _| table.set()));
        }

        let structures: Vec<_> = with
            .iter()
            .map(|(_, filled)| match filled {
                Filled::Structure(structure) => *structure,
                _ => vk::AccelerationStructureKHR::null(),
            })
            .collect();
        let mut traced: Vec<_> = structures
            .iter()
            .map(|structure| {
                vk::WriteDescriptorSetAccelerationStructureKHR::default()
                    .acceleration_structures(slice::from_ref(structure))
            })
            .collect();
        let written: Vec<_> = with
            .iter()
            .zip(&mut traced)
            .map(|((binding, filled), traced)| {
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(sets[binding.set as usize])
                    .dst_binding(binding.binding)
                    .descriptor_type(descriptor_of(binding.kind));

                match filled {
                    Filled::Image(image) => write.image_info(slice::from_ref(image)),
                    Filled::Buffer(buffer) => write.buffer_info(slice::from_ref(buffer)),
                    Filled::Structure(_) => write.descriptor_count(1).push_next(traced),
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
