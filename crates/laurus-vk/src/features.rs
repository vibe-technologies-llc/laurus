use ash::vk;

use crate::require::{Feature, Features};

#[derive(Default)]
struct Chain {
    of_1_0: vk::PhysicalDeviceFeatures,
    of_1_1: vk::PhysicalDeviceVulkan11Features<'static>,
    of_1_2: vk::PhysicalDeviceVulkan12Features<'static>,
    of_1_3: vk::PhysicalDeviceVulkan13Features<'static>,
    structures: vk::PhysicalDeviceAccelerationStructureFeaturesKHR<'static>,
    pipelines: vk::PhysicalDeviceRayTracingPipelineFeaturesKHR<'static>,
    queries: vk::PhysicalDeviceRayQueryFeaturesKHR<'static>,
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
        }
    }

    fn asking_for(features: Features) -> Self {
        let mut chain = Self::default();

        for feature in Feature::ALL
            .into_iter()
            .filter(|feature| features.has(*feature))
        {
            *chain.slot(feature) = vk::TRUE;
        }

        chain
    }

    fn answered(mut self) -> Features {
        Feature::ALL
            .into_iter()
            .filter(|feature| *self.slot(*feature) == vk::TRUE)
            .collect()
    }

    fn linked_once(&mut self) -> vk::PhysicalDeviceFeatures2<'_> {
        vk::PhysicalDeviceFeatures2::default()
            .features(self.of_1_0)
            .push_next(&mut self.of_1_1)
            .push_next(&mut self.of_1_2)
            .push_next(&mut self.of_1_3)
            .push_next(&mut self.structures)
            .push_next(&mut self.pipelines)
            .push_next(&mut self.queries)
    }
}

pub fn offered_by(instance: &ash::Instance, physical: vk::PhysicalDevice) -> Features {
    let mut chain = Chain::default();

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
        for feature in Feature::ALL {
            let alone = Features::NONE.with(feature);

            assert_eq!(Chain::asking_for(alone).answered(), alone);
        }
    }

    #[test]
    fn a_chain_asking_for_nothing_answers_nothing() {
        assert_eq!(Chain::default().answered(), Features::NONE);
        assert_eq!(
            Chain::asking_for(Features::all()).answered(),
            Features::all()
        );
    }
}
