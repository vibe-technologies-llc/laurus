use ash::vk;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    FourFloats,
    FourHalves,
}

impl Format {
    pub(crate) const fn in_vulkan(self) -> vk::Format {
        match self {
            Self::FourFloats => vk::Format::R32G32B32A32_SFLOAT,
            Self::FourHalves => vk::Format::R16G16B16A16_SFLOAT,
        }
    }

    pub const fn bytes_a_pixel(self) -> u64 {
        match self {
            Self::FourFloats => 16,
            Self::FourHalves => 8,
        }
    }

    pub(crate) const fn aspect(self) -> vk::ImageAspectFlags {
        match self {
            Self::FourFloats | Self::FourHalves => vk::ImageAspectFlags::COLOR,
        }
    }
}
