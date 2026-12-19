use std::{
    collections::BTreeSet,
    ffi::{CStr, CString},
    fmt,
};

use ash::{ext, khr};

use crate::version::Version;

pub const BASELINE: Version = Version::new(1, 4, 0);
pub const EXTENSIONS: [&CStr; 5] = [
    khr::swapchain::NAME,
    khr::acceleration_structure::NAME,
    khr::ray_tracing_pipeline::NAME,
    khr::ray_query::NAME,
    khr::deferred_host_operations::NAME,
];
pub const TELLS_THE_ROOM_LEFT: &CStr = ext::memory_budget::NAME;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feature {
    MultiDrawIndirect,
    DrawIndirectFirstInstance,
    SparseBinding,
    SparseResidencyBuffer,
    TextureCompressionBc,
    SamplerAnisotropy,
    GeometryShader,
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
}

impl Feature {
    pub const ALL: [Self; 25] = [
        Self::MultiDrawIndirect,
        Self::DrawIndirectFirstInstance,
        Self::SparseBinding,
        Self::SparseResidencyBuffer,
        Self::TextureCompressionBc,
        Self::SamplerAnisotropy,
        Self::GeometryShader,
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

    pub const fn as_vulkan_spells_it(self) -> &'static str {
        match self {
            Self::ShaderStorageImageReadWithoutFormat => "shaderStorageImageReadWithoutFormat",
            Self::ShaderStorageImageWriteWithoutFormat => "shaderStorageImageWriteWithoutFormat",
            Self::MultiDrawIndirect => "multiDrawIndirect",
            Self::DrawIndirectFirstInstance => "drawIndirectFirstInstance",
            Self::SparseBinding => "sparseBinding",
            Self::SparseResidencyBuffer => "sparseResidencyBuffer",
            Self::TextureCompressionBc => "textureCompressionBC",
            Self::SamplerAnisotropy => "samplerAnisotropy",
            Self::GeometryShader => "geometryShader",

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
        }
    }

    const fn bit(self) -> u32 {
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
    bits: u32,
}

impl Features {
    pub const NONE: Self = Self { bits: 0 };

    pub fn all() -> Self {
        Feature::ALL.into_iter().collect()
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Version { found: Version },
    Extension(&'static CStr),
    Feature(Feature),
    MainQueue,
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
    let features = Feature::ALL
        .into_iter()
        .filter(|feature| !capabilities.features.has(*feature))
        .map(Missing::Feature);
    let queue = (!capabilities.has_a_main_queue).then_some(Missing::MainQueue);

    version
        .into_iter()
        .chain(extensions)
        .chain(features)
        .chain(queue)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{BASELINE, Capabilities, EXTENSIONS, Feature, Features, Missing, missing};
    use crate::version::Version;

    fn capable() -> Capabilities {
        Capabilities {
            version: Version::new(1, 4, 363),
            extensions: EXTENSIONS.into_iter().map(Into::into).collect(),
            features: Features::all(),
            has_a_main_queue: true,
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
        for left_out in Feature::ALL {
            let device = Capabilities {
                features: Features::all().without(left_out),
                ..capable()
            };

            assert_eq!(missing(&device), [Missing::Feature(left_out)]);
        }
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
    fn a_device_with_nothing_is_told_everything_at_once() {
        let device = Capabilities {
            version: Version::new(1, 1, 0),
            extensions: BTreeSet::new(),
            features: Features::NONE,
            has_a_main_queue: false,
        };

        assert_eq!(
            missing(&device).len(),
            1 + EXTENSIONS.len() + Feature::ALL.len() + 1
        );
    }

    #[test]
    fn every_feature_has_a_bit_and_a_spelling_of_its_own() {
        let spellings: BTreeSet<&str> = Feature::ALL
            .into_iter()
            .map(Feature::as_vulkan_spells_it)
            .collect();
        let alone: BTreeSet<u32> = Feature::ALL
            .into_iter()
            .map(|feature| Features::NONE.with(feature).bits)
            .collect();

        assert_eq!(spellings.len(), Feature::ALL.len());
        assert_eq!(alone.len(), Feature::ALL.len());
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
