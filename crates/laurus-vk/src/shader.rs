use std::{borrow::Cow, ffi::CStr, sync::Arc};

use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
    Compute { group: [u32; 3] },
    Task,
    Mesh,
    RayGeneration,
    Intersection,
    AnyHit,
    ClosestHit,
    Miss,
    Callable,
}

impl Stage {
    pub(crate) const fn in_vulkan(self) -> vk::ShaderStageFlags {
        match self {
            Self::Vertex => vk::ShaderStageFlags::VERTEX,
            Self::Fragment => vk::ShaderStageFlags::FRAGMENT,
            Self::Compute { .. } => vk::ShaderStageFlags::COMPUTE,
            Self::Task => vk::ShaderStageFlags::TASK_EXT,
            Self::Mesh => vk::ShaderStageFlags::MESH_EXT,
            Self::RayGeneration => vk::ShaderStageFlags::RAYGEN_KHR,
            Self::Intersection => vk::ShaderStageFlags::INTERSECTION_KHR,
            Self::AnyHit => vk::ShaderStageFlags::ANY_HIT_KHR,
            Self::ClosestHit => vk::ShaderStageFlags::CLOSEST_HIT_KHR,
            Self::Miss => vk::ShaderStageFlags::MISS_KHR,
            Self::Callable => vk::ShaderStageFlags::CALLABLE_KHR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: &'static CStr,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    UniformBuffer,
    StorageBuffer { written: bool },
    SampledImage,
    StorageImage,
    CombinedImageSampler,
    Sampler,
    AccelerationStructure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    One,
    Many(u32),
    Unbounded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub set: u32,
    pub binding: u32,
    pub kind: Kind,
    pub count: Count,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Program {
    pub name: &'static str,
    pub spirv: &'static [u8],
    pub entries: &'static [Entry],
    pub bindings: &'static [Binding],
    pub names: &'static [&'static str],
    pub used: &'static [Binding],
    pub push_constant_bytes: u32,
}

#[derive(Clone)]
pub(crate) enum Words {
    Shipped(&'static [u8]),
    Joined(Arc<[u32]>),
}

impl Words {
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Shipped(bytes) => bytes.len() / 4,
            Self::Joined(words) => words.len(),
        }
    }

    pub(crate) fn as_words(&self) -> Cow<'_, [u32]> {
        match self {
            Self::Shipped(bytes) => Cow::Owned(
                bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|word| u32::from_le_bytes(*word))
                    .collect(),
            ),

            Self::Joined(words) => Cow::Borrowed(words),
        }
    }
}

impl Program {
    pub(crate) fn entry_of(&self, wanted: &Entry, stage: Stage) -> Option<&'static CStr> {
        self.entries
            .iter()
            .find(|entry| *entry == wanted && entry.stage == stage)
            .map(|entry| entry.name)
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, Program, Stage};

    const VERTEX: Entry = Entry {
        name: c"vertexMain",
        stage: Stage::Vertex,
    };
    const FRAGMENT: Entry = Entry {
        name: c"fragmentMain",
        stage: Stage::Fragment,
    };
    const PROGRAM: Program = Program {
        name: "drawn",
        spirv: &[],
        entries: &[VERTEX, FRAGMENT],
        bindings: &[],
        names: &[],
        used: &[],
        push_constant_bytes: 0,
    };

    #[test]
    fn an_entry_is_found_only_at_the_stage_it_was_written_for() {
        let stranger = Entry {
            name: c"elsewhere",
            stage: Stage::Vertex,
        };

        assert_eq!(
            PROGRAM.entry_of(&VERTEX, Stage::Vertex),
            Some(c"vertexMain")
        );
        assert_eq!(PROGRAM.entry_of(&FRAGMENT, Stage::Vertex), None);
        assert_eq!(PROGRAM.entry_of(&stranger, Stage::Vertex), None);
    }

    #[test]
    fn every_stage_is_a_bit_of_its_own_in_vulkan() {
        let stages = [
            Stage::Vertex,
            Stage::Fragment,
            Stage::Compute { group: [1; 3] },
            Stage::Task,
            Stage::Mesh,
            Stage::RayGeneration,
            Stage::Intersection,
            Stage::AnyHit,
            Stage::ClosestHit,
            Stage::Miss,
            Stage::Callable,
        ];
        let together = stages
            .iter()
            .fold(ash::vk::ShaderStageFlags::empty(), |all, stage| {
                all | stage.in_vulkan()
            });

        assert_eq!(together.as_raw().count_ones() as usize, stages.len());
    }
}
