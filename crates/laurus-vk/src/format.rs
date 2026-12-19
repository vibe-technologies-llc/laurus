use ash::vk;
use laurus_platform::Size;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    FourFloats,
    FourHalves,
    TwoHalves,
    OneFloat,
    TwoUints,
    FourBytes,
    FourCurvedBytes,
    Depth,
}

impl Format {
    pub(crate) const fn in_vulkan(self) -> vk::Format {
        match self {
            Self::FourFloats => vk::Format::R32G32B32A32_SFLOAT,
            Self::FourHalves => vk::Format::R16G16B16A16_SFLOAT,
            Self::TwoHalves => vk::Format::R16G16_SFLOAT,
            Self::OneFloat => vk::Format::R32_SFLOAT,
            Self::TwoUints => vk::Format::R32G32_UINT,
            Self::FourBytes => vk::Format::R8G8B8A8_UNORM,
            Self::FourCurvedBytes => vk::Format::R8G8B8A8_SRGB,
            Self::Depth => vk::Format::D32_SFLOAT,
        }
    }

    const fn bytes_a_pixel(self) -> u64 {
        match self {
            Self::FourFloats => 16,
            Self::FourHalves | Self::TwoUints => 8,
            Self::TwoHalves
            | Self::OneFloat
            | Self::FourBytes
            | Self::FourCurvedBytes
            | Self::Depth => 4,
        }
    }

    pub const fn bytes_of(self, size: Size) -> u64 {
        size.width as u64 * size.height as u64 * self.bytes_a_pixel()
    }

    pub(crate) const fn aspect(self) -> vk::ImageAspectFlags {
        match self {
            Self::Depth => vk::ImageAspectFlags::DEPTH,

            Self::FourFloats
            | Self::FourHalves
            | Self::TwoHalves
            | Self::OneFloat
            | Self::TwoUints
            | Self::FourBytes
            | Self::FourCurvedBytes => vk::ImageAspectFlags::COLOR,
        }
    }
}
