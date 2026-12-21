use std::{
    collections::BTreeSet,
    ffi::{CStr, CString, c_void},
    ptr,
};

use ash::vk;

use crate::{
    brand::{Brand, Brands},
    require::{
        ANTI_LAG, EXTENSIONS_TO_WAIT_FOR_PRESENTS, EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND, Feature,
        Features,
    },
};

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
struct OneFeature<const TAG: i32> {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    feature: vk::Bool32,
}

impl<const TAG: i32> Default for OneFeature<TAG> {
    fn default() -> Self {
        Self {
            s_type: vk::StructureType::from_raw(TAG),
            p_next: ptr::null_mut(),
            feature: vk::FALSE,
        }
    }
}

unsafe impl<const TAG: i32> vk::ExtendsPhysicalDeviceFeatures2 for OneFeature<TAG> {}

type PresentId2Features = OneFeature<1_000_479_002>;
type PresentWait2Features = OneFeature<1_000_480_001>;
type AntiLagFeatures = OneFeature<1_000_476_000>;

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
    mutable: vk::PhysicalDeviceMutableDescriptorTypeFeaturesEXT<'static>,
    present_ids: vk::PhysicalDevicePresentIdFeaturesKHR<'static>,
    present_waits: vk::PhysicalDevicePresentWaitFeaturesKHR<'static>,
    present_ids_second: PresentId2Features,
    present_waits_second: PresentWait2Features,
    anti_lag: AntiLagFeatures,
    knows_of: KnownExtensions,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct KnownExtensions {
    brands: Brands,
    present_waits: bool,
    present_waits_second: bool,
    anti_lag: bool,
}

impl KnownExtensions {
    fn among(extensions: &BTreeSet<CString>) -> Self {
        let all = |names: &[&CStr]| names.iter().all(|name| extensions.contains(*name));

        Self {
            brands: Brand::ALL
                .into_iter()
                .filter(|brand| all(brand.extensions()))
                .collect(),
            present_waits: all(&EXTENSIONS_TO_WAIT_FOR_PRESENTS),
            present_waits_second: all(&EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND),
            anti_lag: extensions.contains(ANTI_LAG),
        }
    }

    fn asked_by(features: Features) -> Self {
        Self {
            brands: Brand::ALL
                .into_iter()
                .filter(|brand| {
                    brand
                        .features()
                        .iter()
                        .any(|feature| features.has(*feature) && needs_an_extension(*feature))
                })
                .collect(),
            present_waits: features.has(Feature::PresentId) || features.has(Feature::PresentWait),
            present_waits_second: features.has(Feature::PresentId2)
                || features.has(Feature::PresentWait2),
            anti_lag: features.has(Feature::AntiLag),
        }
    }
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
            Feature::ShaderClipDistance => &mut self.of_1_0.shader_clip_distance,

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

            Feature::PresentId => &mut self.present_ids.present_id,
            Feature::PresentWait => &mut self.present_waits.present_wait,
            Feature::PresentId2 => &mut self.present_ids_second.feature,
            Feature::PresentWait2 => &mut self.present_waits_second.feature,
            Feature::AntiLag => &mut self.anti_lag.feature,
            Feature::ShaderIntegerDotProduct => &mut self.of_1_3.shader_integer_dot_product,
            Feature::MutableDescriptorType => &mut self.mutable.mutable_descriptor_type,
            Feature::PushDescriptor => &mut self.of_1_4.core.push_descriptor,
        }
    }

    fn asking_for(features: Features) -> Self {
        let mut chain = Self {
            knows_of: KnownExtensions::asked_by(features),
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
        let mut linked = vk::PhysicalDeviceFeatures2::default()
            .features(self.of_1_0)
            .push_next(&mut self.of_1_1)
            .push_next(&mut self.of_1_2)
            .push_next(&mut self.of_1_3)
            .push_next(&mut self.of_1_4)
            .push_next(&mut self.structures)
            .push_next(&mut self.pipelines)
            .push_next(&mut self.queries);

        if self.knows_of.brands.has(Brand::Fsr) {
            linked = linked
                .push_next(&mut self.matrices)
                .push_next(&mut self.small_floats);
        }

        if self.knows_of.brands.has(Brand::Xess) {
            linked = linked.push_next(&mut self.mutable);
        }

        if self.knows_of.present_waits {
            linked = linked
                .push_next(&mut self.present_ids)
                .push_next(&mut self.present_waits);
        }

        if self.knows_of.present_waits_second {
            linked = linked
                .push_next(&mut self.present_ids_second)
                .push_next(&mut self.present_waits_second);
        }

        if self.knows_of.anti_lag {
            linked = linked.push_next(&mut self.anti_lag);
        }

        linked
    }
}

const fn needs_an_extension(feature: Feature) -> bool {
    matches!(
        feature,
        Feature::CooperativeMatrix
            | Feature::ShaderFloat8
            | Feature::ShaderFloat8CooperativeMatrix
            | Feature::MutableDescriptorType
    )
}

pub fn offered_by(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    extensions: &BTreeSet<CString>,
) -> Features {
    let mut chain = Chain {
        knows_of: KnownExtensions::among(extensions),
        ..Chain::default()
    };

    let mut asked = chain.linked_once();

    unsafe { instance.get_physical_device_features2(physical, &mut asked) };

    let of_1_0 = asked.features;

    chain.of_1_0 = of_1_0;
    chain.answered()
}

const MOST_STRUCTURES_WANTED: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    Structure(vk::StructureType),
    Endless,
}

pub unsafe fn wanted_in(chain: *const c_void) -> Result<Features, Unread> {
    let mut wanted = Chain {
        knows_of: KnownExtensions {
            brands: Brand::ALL.into_iter().collect(),
            ..KnownExtensions::default()
        },
        ..Chain::default()
    };
    let mut at = chain.cast::<vk::BaseInStructure<'_>>();

    for _ in 0..MOST_STRUCTURES_WANTED {
        if at.is_null() {
            return Ok(wanted.answered());
        }

        let structure = unsafe { (*at).s_type };

        match structure {
            vk::StructureType::PHYSICAL_DEVICE_FEATURES_2 => {
                wanted.of_1_0 =
                    unsafe { at.cast::<vk::PhysicalDeviceFeatures2<'_>>().read() }.features;
            }

            vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_1_FEATURES => {
                wanted.of_1_1 = unsafe { read_alone(at) };
            }

            vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_2_FEATURES => {
                wanted.of_1_2 = unsafe { read_alone(at) };
            }

            vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES => {
                wanted.of_1_3 = unsafe { read_alone(at) };
            }

            vk::StructureType::PHYSICAL_DEVICE_MUTABLE_DESCRIPTOR_TYPE_FEATURES_EXT => {
                wanted.mutable = unsafe { read_alone(at) };
            }

            unknown => return Err(Unread::Structure(unknown)),
        }

        at = unsafe { (*at).p_next };
    }

    Err(Unread::Endless)
}

unsafe fn read_alone<T: vk::TaggedStructure>(at: *const vk::BaseInStructure<'_>) -> T {
    let mut read = unsafe { at.cast::<T>().read() };

    unsafe { (*(&raw mut read).cast::<vk::BaseOutStructure<'_>>()).p_next = ptr::null_mut() };

    read
}

pub fn beyond(wanted: Features, granted: Features) -> Option<Feature> {
    Feature::every().find(|feature| wanted.has(*feature) && !granted.has(*feature))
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

        let everything: Features = Feature::every().collect();

        assert_eq!(Chain::asking_for(everything).answered(), everything);
    }
}
