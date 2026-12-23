use std::{
    collections::BTreeSet,
    ffi::{CStr, CString},
    fmt,
};

use ash::{ext, khr, nv};

use crate::{
    brand::{Brand, Brands},
    version::Version,
};

pub const BASELINE: Version = Version::new(1, 4, 0);
pub const EXTENSIONS: [&CStr; 6] = [
    khr::swapchain::NAME,
    khr::acceleration_structure::NAME,
    khr::ray_tracing_pipeline::NAME,
    khr::pipeline_library::NAME,
    khr::ray_query::NAME,
    khr::deferred_host_operations::NAME,
];
pub const TELLS_THE_ROOM_LEFT: &CStr = ext::memory_budget::NAME;
pub const EXTENSIONS_THAT_TELL_THE_TIME: [&CStr; 2] = [
    khr::calibrated_timestamps::NAME,
    ext::calibrated_timestamps::NAME,
];
pub const EXTENSIONS_TO_WAIT_FOR_PRESENTS: [&CStr; 2] =
    [khr::present_id::NAME, khr::present_wait::NAME];
pub const EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND: [&CStr; 2] =
    [c"VK_KHR_present_id2", c"VK_KHR_present_wait2"];
pub const ANTI_LAG: &CStr = c"VK_AMD_anti_lag";
pub const REFLEX: &CStr = nv::low_latency2::NAME;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feature {
    MultiDrawIndirect,
    DrawIndirectFirstInstance,
    DrawIndirectCount,
    Maintenance5,
    SparseBinding,
    SparseResidencyBuffer,
    TextureCompressionBc,
    SamplerAnisotropy,
    GeometryShader,
    ShaderClipDistance,
    DescriptorBindingUpdateUnusedWhilePending,
    ShaderStorageImageReadWithoutFormat,
    ShaderStorageImageWriteWithoutFormat,
    ShaderDrawParameters,
    BufferDeviceAddress,
    DescriptorIndexing,
    RuntimeDescriptorArray,
    DescriptorBindingPartiallyBound,
    DescriptorBindingVariableDescriptorCount,
    DescriptorBindingSampledImageUpdateAfterBind,
    ShaderSampledImageArrayNonUniformIndexing,
    TimelineSemaphore,
    ScalarBlockLayout,
    DynamicRendering,
    Synchronization2,
    AccelerationStructure,
    RayTracingPipeline,
    RayQuery,
    ShaderInt8,
    ShaderFloat16,
    StorageBuffer16BitAccess,
    VariablePointers,
    VariablePointersStorageBuffer,
    VulkanMemoryModel,
    VulkanMemoryModelDeviceScope,
    SubgroupSizeControl,
    ComputeFullSubgroups,
    CooperativeMatrix,
    ShaderFloat8,
    ShaderFloat8CooperativeMatrix,
    PresentId,
    PresentWait,
    PresentId2,
    PresentWait2,
    AntiLag,
    ShaderIntegerDotProduct,
    MutableDescriptorType,
    PushDescriptor,
}

impl Feature {
    pub const REQUIRED: [Self; 28] = [
        Self::MultiDrawIndirect,
        Self::DrawIndirectFirstInstance,
        Self::DrawIndirectCount,
        Self::Maintenance5,
        Self::SparseBinding,
        Self::SparseResidencyBuffer,
        Self::TextureCompressionBc,
        Self::SamplerAnisotropy,
        Self::GeometryShader,
        Self::ShaderClipDistance,
        Self::DescriptorBindingUpdateUnusedWhilePending,
        Self::ShaderStorageImageReadWithoutFormat,
        Self::ShaderStorageImageWriteWithoutFormat,
        Self::ShaderDrawParameters,
        Self::BufferDeviceAddress,
        Self::DescriptorIndexing,
        Self::RuntimeDescriptorArray,
        Self::DescriptorBindingPartiallyBound,
        Self::DescriptorBindingVariableDescriptorCount,
        Self::DescriptorBindingSampledImageUpdateAfterBind,
        Self::ShaderSampledImageArrayNonUniformIndexing,
        Self::TimelineSemaphore,
        Self::ScalarBlockLayout,
        Self::DynamicRendering,
        Self::Synchronization2,
        Self::AccelerationStructure,
        Self::RayTracingPipeline,
        Self::RayQuery,
    ];
    pub const OF_FSR: [Self; 12] = [
        Self::ShaderInt8,
        Self::ShaderFloat16,
        Self::StorageBuffer16BitAccess,
        Self::VariablePointers,
        Self::VariablePointersStorageBuffer,
        Self::VulkanMemoryModel,
        Self::VulkanMemoryModelDeviceScope,
        Self::SubgroupSizeControl,
        Self::ComputeFullSubgroups,
        Self::CooperativeMatrix,
        Self::ShaderFloat8,
        Self::ShaderFloat8CooperativeMatrix,
    ];
    pub const OF_XESS: [Self; 3] = [
        Self::ShaderInt8,
        Self::ShaderIntegerDotProduct,
        Self::MutableDescriptorType,
    ];
    pub const OF_DLSS: [Self; 1] = [Self::PushDescriptor];

    pub const TO_WAIT_FOR_PRESENTS: [Self; 2] = [Self::PresentId, Self::PresentWait];
    pub const TO_WAIT_FOR_PRESENTS_SECOND: [Self; 2] = [Self::PresentId2, Self::PresentWait2];

    pub fn every() -> impl Iterator<Item = Self> {
        let only_of_xess = Self::OF_XESS
            .into_iter()
            .filter(|feature| !Self::OF_FSR.contains(feature));

        Self::REQUIRED
            .into_iter()
            .chain(Self::OF_FSR)
            .chain(only_of_xess)
            .chain(Self::OF_DLSS)
            .chain(Self::TO_WAIT_FOR_PRESENTS)
            .chain(Self::TO_WAIT_FOR_PRESENTS_SECOND)
            .chain([Self::AntiLag])
    }

    pub const fn as_vulkan_spells_it(self) -> &'static str {
        match self {
            Self::ShaderStorageImageReadWithoutFormat => "shaderStorageImageReadWithoutFormat",
            Self::ShaderStorageImageWriteWithoutFormat => "shaderStorageImageWriteWithoutFormat",
            Self::MultiDrawIndirect => "multiDrawIndirect",
            Self::DrawIndirectFirstInstance => "drawIndirectFirstInstance",
            Self::DrawIndirectCount => "drawIndirectCount",
            Self::Maintenance5 => "maintenance5",
            Self::SparseBinding => "sparseBinding",
            Self::SparseResidencyBuffer => "sparseResidencyBuffer",
            Self::TextureCompressionBc => "textureCompressionBC",
            Self::SamplerAnisotropy => "samplerAnisotropy",
            Self::GeometryShader => "geometryShader",
            Self::ShaderClipDistance => "shaderClipDistance",

            Self::DescriptorBindingUpdateUnusedWhilePending => {
                "descriptorBindingUpdateUnusedWhilePending"
            }

            Self::BufferDeviceAddress => "bufferDeviceAddress",
            Self::DescriptorIndexing => "descriptorIndexing",
            Self::RuntimeDescriptorArray => "runtimeDescriptorArray",
            Self::DescriptorBindingPartiallyBound => "descriptorBindingPartiallyBound",

            Self::DescriptorBindingVariableDescriptorCount => {
                "descriptorBindingVariableDescriptorCount"
            }

            Self::DescriptorBindingSampledImageUpdateAfterBind => {
                "descriptorBindingSampledImageUpdateAfterBind"
            }

            Self::ShaderSampledImageArrayNonUniformIndexing => {
                "shaderSampledImageArrayNonUniformIndexing"
            }

            Self::TimelineSemaphore => "timelineSemaphore",
            Self::ScalarBlockLayout => "scalarBlockLayout",
            Self::ShaderDrawParameters => "shaderDrawParameters",
            Self::DynamicRendering => "dynamicRendering",
            Self::Synchronization2 => "synchronization2",
            Self::AccelerationStructure => "accelerationStructure",
            Self::RayTracingPipeline => "rayTracingPipeline",
            Self::RayQuery => "rayQuery",
            Self::ShaderInt8 => "shaderInt8",
            Self::ShaderFloat16 => "shaderFloat16",
            Self::StorageBuffer16BitAccess => "storageBuffer16BitAccess",
            Self::VariablePointers => "variablePointers",
            Self::VariablePointersStorageBuffer => "variablePointersStorageBuffer",
            Self::VulkanMemoryModel => "vulkanMemoryModel",
            Self::VulkanMemoryModelDeviceScope => "vulkanMemoryModelDeviceScope",
            Self::SubgroupSizeControl => "subgroupSizeControl",
            Self::ComputeFullSubgroups => "computeFullSubgroups",
            Self::CooperativeMatrix => "cooperativeMatrix",
            Self::ShaderFloat8 => "shaderFloat8",
            Self::ShaderFloat8CooperativeMatrix => "shaderFloat8CooperativeMatrix",
            Self::PresentId => "presentId",
            Self::PresentWait => "presentWait",
            Self::PresentId2 => "presentId2",
            Self::PresentWait2 => "presentWait2",
            Self::AntiLag => "antiLag",
            Self::ShaderIntegerDotProduct => "shaderIntegerDotProduct",
            Self::MutableDescriptorType => "mutableDescriptorType",
            Self::PushDescriptor => "pushDescriptor",
        }
    }

    const fn bit(self) -> u64 {
        1 << self as u32
    }
}

impl fmt::Display for Feature {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_vulkan_spells_it())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Features {
    bits: u64,
}

impl Features {
    pub const NONE: Self = Self { bits: 0 };

    pub fn required() -> Self {
        Feature::REQUIRED.into_iter().collect()
    }

    pub fn of(brand: Brand) -> Self {
        brand.features().iter().copied().collect()
    }

    pub fn of_each(brands: Brands) -> Self {
        brands
            .each()
            .flat_map(|brand| brand.features().iter().copied())
            .collect()
    }

    pub const fn and(self, others: Self) -> Self {
        Self {
            bits: self.bits | others.bits,
        }
    }

    pub const fn with(self, feature: Feature) -> Self {
        Self {
            bits: self.bits | feature.bit(),
        }
    }

    pub const fn without(self, feature: Feature) -> Self {
        Self {
            bits: self.bits & !feature.bit(),
        }
    }

    pub const fn has(self, feature: Feature) -> bool {
        self.bits & feature.bit() != 0
    }
}

impl FromIterator<Feature> for Features {
    fn from_iter<I: IntoIterator<Item = Feature>>(features: I) -> Self {
        features.into_iter().fold(Self::NONE, Self::with)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub version: Version,
    pub extensions: BTreeSet<CString>,
    pub features: Features,
    pub has_a_main_queue: bool,
    pub adds_up_over_subgroups: bool,
}

impl Capabilities {
    pub fn is_extended_for(&self, brand: Brand) -> bool {
        brand
            .extensions()
            .iter()
            .all(|name| self.extensions.contains(*name))
    }

    pub fn takes(&self, brand: Brand) -> bool {
        let does_all = brand
            .features()
            .iter()
            .all(|feature| self.features.has(*feature));

        self.is_extended_for(brand) && does_all
    }

    pub fn brands_taken(&self) -> Brands {
        Brand::ALL
            .into_iter()
            .filter(|brand| self.takes(*brand))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Version { found: Version },
    Extension(&'static CStr),
    Feature(Feature),
    MainQueue,
    SumsOverSubgroups,
}

impl fmt::Display for Missing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version { found } => write!(formatter, "Vulkan {BASELINE} (it offers {found})"),
            Self::Extension(name) => write!(formatter, "the extension {}", name.to_string_lossy()),
            Self::Feature(feature) => write!(formatter, "the feature {feature}"),

            Self::MainQueue => {
                formatter.write_str(
                "a queue family that does graphics and compute, binds memory to what has been made, and presents to the window where one was given",
            )
            }

            Self::SumsOverSubgroups => {
                formatter.write_str("ballots and sums over the subgroups of a compute shader")
            }
        }
    }
}

pub fn missing(capabilities: &Capabilities) -> Vec<Missing> {
    let version = (capabilities.version < BASELINE).then_some(Missing::Version {
        found: capabilities.version,
    });
    let extensions = EXTENSIONS
        .into_iter()
        .filter(|name| !capabilities.extensions.contains(*name))
        .map(Missing::Extension);
    let features = Feature::REQUIRED
        .into_iter()
        .filter(|feature| !capabilities.features.has(*feature))
        .map(Missing::Feature);
    let queue = (!capabilities.has_a_main_queue).then_some(Missing::MainQueue);
    let sums = (!capabilities.adds_up_over_subgroups).then_some(Missing::SumsOverSubgroups);

    version
        .into_iter()
        .chain(extensions)
        .chain(features)
        .chain(queue)
        .chain(sums)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{BASELINE, Capabilities, EXTENSIONS, Feature, Features, Missing, missing};
    use crate::{brand::Brand, version::Version};

    fn capable() -> Capabilities {
        Capabilities {
            version: Version::new(1, 4, 363),
            extensions: EXTENSIONS.into_iter().map(Into::into).collect(),
            features: Features::required(),
            has_a_main_queue: true,
            adds_up_over_subgroups: true,
        }
    }

    #[test]
    fn a_device_with_everything_lacks_nothing() {
        assert_eq!(missing(&capable()), []);
    }

    #[test]
    fn the_baseline_itself_is_new_enough() {
        let device = Capabilities {
            version: BASELINE,
            ..capable()
        };

        assert_eq!(missing(&device), []);
    }

    #[test]
    fn a_device_on_an_older_vulkan_is_told_which_it_has() {
        let found = Version::new(1, 3, 299);
        let device = Capabilities {
            version: found,
            ..capable()
        };

        assert_eq!(missing(&device), [Missing::Version { found }]);
    }

    #[test]
    fn each_extension_left_out_is_named_alone() {
        for left_out in EXTENSIONS {
            let device = Capabilities {
                extensions: EXTENSIONS
                    .into_iter()
                    .filter(|name| *name != left_out)
                    .map(Into::into)
                    .collect(),
                ..capable()
            };

            assert_eq!(missing(&device), [Missing::Extension(left_out)]);
        }
    }

    #[test]
    fn each_feature_left_out_is_named_alone() {
        for left_out in Feature::REQUIRED {
            let device = Capabilities {
                features: Features::required().without(left_out),
                ..capable()
            };

            assert_eq!(missing(&device), [Missing::Feature(left_out)]);
        }
    }

    #[test]
    fn an_upscaler_is_taken_whole_or_not_at_all_and_nothing_is_missing_without_one() {
        for brand in Brand::ALL {
            let whole = Capabilities {
                extensions: EXTENSIONS
                    .iter()
                    .chain(brand.extensions())
                    .map(|name| (*name).into())
                    .collect(),
                features: Features::required().and(Features::of(brand)),
                ..capable()
            };

            assert!(whole.takes(brand), "{brand}");
            assert!(!capable().takes(brand), "{brand}");

            for left_out in brand.features() {
                let device = Capabilities {
                    features: whole.features.without(*left_out),
                    ..whole.clone()
                };

                assert!(!device.takes(brand), "{brand}: {left_out}");
                assert_eq!(missing(&device), []);
            }

            for left_out in brand.extensions() {
                let mut device = whole.clone();

                device.extensions.remove(*left_out);

                assert!(!device.takes(brand), "{brand}: {left_out:?}");
                assert_eq!(missing(&device), []);
            }
        }
    }

    #[test]
    fn a_device_takes_each_upscaler_it_has_all_of_and_no_other() {
        let fsr = Capabilities {
            extensions: EXTENSIONS
                .iter()
                .chain(Brand::Fsr.extensions())
                .map(|name| (*name).into())
                .collect(),
            features: Features::required().and(Features::of(Brand::Fsr)),
            ..capable()
        };

        assert_eq!(fsr.brands_taken().each().collect::<Vec<_>>(), [Brand::Fsr]);
        assert_eq!(capable().brands_taken().each().count(), 0);
    }

    #[test]
    fn a_device_with_no_main_queue_is_told_so() {
        let device = Capabilities {
            has_a_main_queue: false,
            ..capable()
        };

        assert_eq!(missing(&device), [Missing::MainQueue]);
    }

    #[test]
    fn a_device_that_does_not_add_up_over_subgroups_is_told_so() {
        let device = Capabilities {
            adds_up_over_subgroups: false,
            ..capable()
        };

        assert_eq!(missing(&device), [Missing::SumsOverSubgroups]);
    }

    #[test]
    fn a_device_with_nothing_is_told_everything_at_once() {
        let device = Capabilities {
            version: Version::new(1, 1, 0),
            extensions: BTreeSet::new(),
            features: Features::NONE,
            has_a_main_queue: false,
            adds_up_over_subgroups: false,
        };

        assert_eq!(
            missing(&device).len(),
            1 + EXTENSIONS.len() + Feature::REQUIRED.len() + 2
        );
    }

    #[test]
    fn every_feature_has_a_bit_and_a_spelling_of_its_own() {
        let spellings: BTreeSet<&str> =
            Feature::every().map(Feature::as_vulkan_spells_it).collect();
        let alone: BTreeSet<u64> = Feature::every()
            .map(|feature| Features::NONE.with(feature).bits)
            .collect();

        assert_eq!(spellings.len(), Feature::every().count());
        assert_eq!(alone.len(), Feature::every().count());
    }

    #[test]
    fn what_is_missing_reads_as_a_person_would_say_it() {
        assert_eq!(
            Missing::Version {
                found: Version::new(1, 3, 0)
            }
            .to_string(),
            "Vulkan 1.4.0 (it offers 1.3.0)"
        );
        assert_eq!(
            Missing::Extension(ash::khr::ray_query::NAME).to_string(),
            "the extension VK_KHR_ray_query"
        );
        assert_eq!(
            Missing::Feature(Feature::RayQuery).to_string(),
            "the feature rayQuery"
        );
    }
}
