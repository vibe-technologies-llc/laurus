use std::{ffi::c_void, ptr};

use ash::vk;

use crate::require::{Feature, Features};

#[repr(C)]
struct SmallFloatFeatures {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    shader_float8: vk::Bool32,
    shader_float8_cooperative_matrix: vk::Bool32,
}

impl SmallFloatFeatures {
    const TAG: vk::StructureType = vk::StructureType::from_raw(1_000_567_000);
}

impl Default for SmallFloatFeatures {
    fn default() -> Self {
        Self {
            s_type: Self::TAG,
            p_next: ptr::null_mut(),
            shader_float8: vk::FALSE,
            shader_float8_cooperative_matrix: vk::FALSE,
        }
    }
}

unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for SmallFloatFeatures {}

#[repr(C)]
#[derive(Default)]
struct CoreSince14 {
    global_priority_query: vk::Bool32,
    shader_subgroup_rotate: vk::Bool32,
    shader_subgroup_rotate_clustered: vk::Bool32,
    shader_float_controls2: vk::Bool32,
    shader_expect_assume: vk::Bool32,
    rectangular_lines: vk::Bool32,
    bresenham_lines: vk::Bool32,
    smooth_lines: vk::Bool32,
    stippled_rectangular_lines: vk::Bool32,
    stippled_bresenham_lines: vk::Bool32,
    stippled_smooth_lines: vk::Bool32,
    vertex_attribute_instance_rate_divisor: vk::Bool32,
    vertex_attribute_instance_rate_zero_divisor: vk::Bool32,
    index_type_uint8: vk::Bool32,
    dynamic_rendering_local_read: vk::Bool32,
    maintenance5: vk::Bool32,
    maintenance6: vk::Bool32,
    pipeline_protected_access: vk::Bool32,
    pipeline_robustness: vk::Bool32,
    host_image_copy: vk::Bool32,
    push_descriptor: vk::Bool32,
}

#[repr(C)]
struct Vulkan14Features {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    core: CoreSince14,
}

impl Vulkan14Features {
    const TAG: vk::StructureType = vk::StructureType::from_raw(55);
}

impl Default for Vulkan14Features {
    fn default() -> Self {
        Self {
            s_type: Self::TAG,
            p_next: ptr::null_mut(),
            core: CoreSince14::default(),
        }
    }
}

unsafe impl vk::ExtendsPhysicalDeviceFeatures2 for Vulkan14Features {}

#[derive(Default)]
struct Chain {
    of_1_0: vk::PhysicalDeviceFeatures,
    of_1_1: vk::PhysicalDeviceVulkan11Features<'static>,
    of_1_2: vk::PhysicalDeviceVulkan12Features<'static>,
    of_1_3: vk::PhysicalDeviceVulkan13Features<'static>,
    of_1_4: Vulkan14Features,
    structures: vk::PhysicalDeviceAccelerationStructureFeaturesKHR<'static>,
    pipelines: vk::PhysicalDeviceRayTracingPipelineFeaturesKHR<'static>,
    queries: vk::PhysicalDeviceRayQueryFeaturesKHR<'static>,
    matrices: vk::PhysicalDeviceCooperativeMatrixFeaturesKHR<'static>,
    small_floats: SmallFloatFeatures,
    knows_of_matrices: bool,
}

impl Chain {
    const fn slot(&mut self, feature: Feature) -> &mut vk::Bool32 {
        match feature {
            Feature::ShaderStorageImageReadWithoutFormat => {
                &mut self.of_1_0.shader_storage_image_read_without_format
            }

            Feature::ShaderStorageImageWriteWithoutFormat => {
                &mut self.of_1_0.shader_storage_image_write_without_format
            }

            Feature::MultiDrawIndirect => &mut self.of_1_0.multi_draw_indirect,

            Feature::DrawIndirectFirstInstance => &mut self.of_1_0.draw_indirect_first_instance,
            Feature::DrawIndirectCount => &mut self.of_1_2.draw_indirect_count,
            Feature::Maintenance5 => &mut self.of_1_4.core.maintenance5,

            Feature::SparseBinding => &mut self.of_1_0.sparse_binding,
            Feature::SparseResidencyBuffer => &mut self.of_1_0.sparse_residency_buffer,
            Feature::TextureCompressionBc => &mut self.of_1_0.texture_compression_bc,
            Feature::SamplerAnisotropy => &mut self.of_1_0.sampler_anisotropy,
            Feature::GeometryShader => &mut self.of_1_0.geometry_shader,

            Feature::DescriptorBindingUpdateUnusedWhilePending => {
                &mut self.of_1_2.descriptor_binding_update_unused_while_pending
            }

            Feature::ShaderDrawParameters => &mut self.of_1_1.shader_draw_parameters,
            Feature::BufferDeviceAddress => &mut self.of_1_2.buffer_device_address,
            Feature::DescriptorIndexing => &mut self.of_1_2.descriptor_indexing,
            Feature::RuntimeDescriptorArray => &mut self.of_1_2.runtime_descriptor_array,

            Feature::DescriptorBindingPartiallyBound => {
                &mut self.of_1_2.descriptor_binding_partially_bound
            }

            Feature::DescriptorBindingVariableDescriptorCount => {
                &mut self.of_1_2.descriptor_binding_variable_descriptor_count
            }

            Feature::DescriptorBindingSampledImageUpdateAfterBind => {
                &mut self
                    .of_1_2
                    .descriptor_binding_sampled_image_update_after_bind
            }

            Feature::ShaderSampledImageArrayNonUniformIndexing => {
                &mut self.of_1_2.shader_sampled_image_array_non_uniform_indexing
            }

            Feature::TimelineSemaphore => &mut self.of_1_2.timeline_semaphore,
            Feature::ScalarBlockLayout => &mut self.of_1_2.scalar_block_layout,
            Feature::DynamicRendering => &mut self.of_1_3.dynamic_rendering,
            Feature::Synchronization2 => &mut self.of_1_3.synchronization2,
            Feature::AccelerationStructure => &mut self.structures.acceleration_structure,
            Feature::RayTracingPipeline => &mut self.pipelines.ray_tracing_pipeline,
            Feature::RayQuery => &mut self.queries.ray_query,
            Feature::ShaderInt8 => &mut self.of_1_2.shader_int8,
            Feature::ShaderFloat16 => &mut self.of_1_2.shader_float16,
            Feature::StorageBuffer16BitAccess => &mut self.of_1_1.storage_buffer16_bit_access,
            Feature::VariablePointers => &mut self.of_1_1.variable_pointers,

            Feature::VariablePointersStorageBuffer => {
                &mut self.of_1_1.variable_pointers_storage_buffer
            }

            Feature::VulkanMemoryModel => &mut self.of_1_2.vulkan_memory_model,

            Feature::VulkanMemoryModelDeviceScope => {
                &mut self.of_1_2.vulkan_memory_model_device_scope
            }

            Feature::SubgroupSizeControl => &mut self.of_1_3.subgroup_size_control,
            Feature::ComputeFullSubgroups => &mut self.of_1_3.compute_full_subgroups,
            Feature::CooperativeMatrix => &mut self.matrices.cooperative_matrix,
            Feature::ShaderFloat8 => &mut self.small_floats.shader_float8,

            Feature::ShaderFloat8CooperativeMatrix => {
                &mut self.small_floats.shader_float8_cooperative_matrix
            }
        }
    }

    fn asking_for(features: Features) -> Self {
        let mut chain = Self {
            knows_of_matrices: features.has(Feature::CooperativeMatrix),
            ..Self::default()
        };

        for feature in Feature::every().filter(|feature| features.has(*feature)) {
            *chain.slot(feature) = vk::TRUE;
        }

        chain
    }

    fn answered(mut self) -> Features {
        Feature::every()
            .filter(|feature| *self.slot(*feature) == vk::TRUE)
            .collect()
    }

    fn linked_once(&mut self) -> vk::PhysicalDeviceFeatures2<'_> {
        let linked = vk::PhysicalDeviceFeatures2::default()
            .features(self.of_1_0)
            .push_next(&mut self.of_1_1)
            .push_next(&mut self.of_1_2)
            .push_next(&mut self.of_1_3)
            .push_next(&mut self.of_1_4)
            .push_next(&mut self.structures)
            .push_next(&mut self.pipelines)
            .push_next(&mut self.queries);

        if self.knows_of_matrices {
            linked
                .push_next(&mut self.matrices)
                .push_next(&mut self.small_floats)
        } else {
            linked
        }
    }
}

pub fn offered_by(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    knows_of_matrices: bool,
) -> Features {
    let mut chain = Chain {
        knows_of_matrices,
        ..Chain::default()
    };

    let mut asked = chain.linked_once();

    unsafe { instance.get_physical_device_features2(physical, &mut asked) };

    let of_1_0 = asked.features;

    chain.of_1_0 = of_1_0;
    chain.answered()
}

pub fn while_asking_for<T>(
    features: Features,
    create: impl FnOnce(&mut vk::PhysicalDeviceFeatures2<'_>) -> T,
) -> T {
    let mut chain = Chain::asking_for(features);

    let mut asked = chain.linked_once();

    create(&mut asked)
}

#[cfg(test)]
mod tests {
    use super::Chain;
    use crate::require::{Feature, Features};

    #[test]
    fn every_feature_asked_for_is_the_one_answered() {
        for feature in Feature::every() {
            let alone = Features::NONE.with(feature);

            assert_eq!(Chain::asking_for(alone).answered(), alone);
        }
    }

    #[test]
    fn a_chain_asking_for_nothing_answers_nothing() {
        assert_eq!(Chain::default().answered(), Features::NONE);

        let everything = Features::required().and(Features::of_an_upscaler());

        assert_eq!(Chain::asking_for(everything).answered(), everything);
    }
}
