use ash::vk;
use laurus_core::Coding;
use laurus_platform::Size;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Format {
    FourFloats,
    FourHalves,
    TwoHalves,
    OneFloat,
    OneShort,
    OneUint,
    TwoUints,
    FourBytes,
    FourCurvedBytes,
    TwoChannelBlocks,
    FourChannelBlocks,
    FourCurvedChannelBlocks,
    SharedExponent,
    LightBlocks,
    Depth,
}

impl From<Coding> for Format {
    fn from(coding: Coding) -> Self {
        match coding {
            Coding::FourBytes => Self::FourBytes,
            Coding::FourCurvedBytes => Self::FourCurvedBytes,
            Coding::TwoChannelBlocks => Self::TwoChannelBlocks,
            Coding::FourChannelBlocks => Self::FourChannelBlocks,
            Coding::FourCurvedChannelBlocks => Self::FourCurvedChannelBlocks,
            Coding::SharedExponent => Self::SharedExponent,
            Coding::LightBlocks => Self::LightBlocks,
        }
    }
}

impl Format {
    pub(crate) const fn in_vulkan(self) -> vk::Format {
        match self {
            Self::FourFloats => vk::Format::R32G32B32A32_SFLOAT,
            Self::FourHalves => vk::Format::R16G16B16A16_SFLOAT,
            Self::TwoHalves => vk::Format::R16G16_SFLOAT,
            Self::OneFloat => vk::Format::R32_SFLOAT,
            Self::OneShort => vk::Format::R16_UNORM,
            Self::OneUint => vk::Format::R32_UINT,
            Self::TwoUints => vk::Format::R32G32_UINT,
            Self::FourBytes => vk::Format::R8G8B8A8_UNORM,
            Self::FourCurvedBytes => vk::Format::R8G8B8A8_SRGB,
            Self::TwoChannelBlocks => vk::Format::BC5_UNORM_BLOCK,
            Self::FourChannelBlocks => vk::Format::BC7_UNORM_BLOCK,
            Self::FourCurvedChannelBlocks => vk::Format::BC7_SRGB_BLOCK,
            Self::SharedExponent => vk::Format::E5B9G9R9_UFLOAT_PACK32,
            Self::LightBlocks => vk::Format::BC6H_UFLOAT_BLOCK,
            Self::Depth => vk::Format::D32_SFLOAT,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::FourFloats => "four floats",
            Self::FourHalves => "four halves",
            Self::TwoHalves => "two halves",
            Self::OneFloat => "one float",
            Self::OneShort => "one short",
            Self::OneUint => "one uint",
            Self::TwoUints => "two uints",
            Self::FourBytes => "four bytes",
            Self::FourCurvedBytes => "four curved bytes",
            Self::TwoChannelBlocks => "two-channel blocks",
            Self::FourChannelBlocks => "four-channel blocks",
            Self::FourCurvedChannelBlocks => "four-channel curved blocks",
            Self::SharedExponent => "three channels of one exponent",
            Self::LightBlocks => "blocks of light",
            Self::Depth => "depth",
        }
    }

    pub const fn bytes_of(self, size: Size) -> u64 {
        let bytes_a_pixel = match self {
            Self::FourFloats => 16,
            Self::FourHalves | Self::TwoUints => 8,
            Self::TwoHalves
            | Self::OneFloat
            | Self::OneUint
            | Self::SharedExponent
            | Self::Depth => 4,
            Self::OneShort => 2,
            Self::FourBytes => return Coding::FourBytes.bytes_of(size.width, size.height),

            Self::FourCurvedBytes => {
                return Coding::FourCurvedBytes.bytes_of(size.width, size.height);
            }

            Self::TwoChannelBlocks => {
                return Coding::TwoChannelBlocks.bytes_of(size.width, size.height);
            }

            Self::FourChannelBlocks => {
                return Coding::FourChannelBlocks.bytes_of(size.width, size.height);
            }

            Self::FourCurvedChannelBlocks => {
                return Coding::FourCurvedChannelBlocks.bytes_of(size.width, size.height);
            }

            Self::LightBlocks => return Coding::LightBlocks.bytes_of(size.width, size.height),
        };

        size.width as u64 * size.height as u64 * bytes_a_pixel
    }

    pub(crate) const fn aspect(self) -> vk::ImageAspectFlags {
        match self {
            Self::Depth => vk::ImageAspectFlags::DEPTH,

            Self::FourFloats
            | Self::FourHalves
            | Self::TwoHalves
            | Self::OneFloat
            | Self::OneShort
            | Self::OneUint
            | Self::TwoUints
            | Self::FourBytes
            | Self::FourCurvedBytes
            | Self::TwoChannelBlocks
            | Self::FourChannelBlocks
            | Self::FourCurvedChannelBlocks
            | Self::SharedExponent
            | Self::LightBlocks => vk::ImageAspectFlags::COLOR,
        }
    }
}
