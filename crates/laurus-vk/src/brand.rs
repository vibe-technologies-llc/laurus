use std::{ffi::CStr, fmt};

use ash::{ext, khr, nvx, vk};

use crate::require::Feature;

const SMALL_FLOATS: &CStr = c"VK_EXT_shader_float8";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Brand {
    Fsr,
    Xess,
    Dlss,
}

impl Brand {
    pub const ALL: [Self; 3] = [Self::Fsr, Self::Xess, Self::Dlss];

    pub const fn extensions(self) -> &'static [&'static CStr] {
        match self {
            Self::Fsr => &[khr::cooperative_matrix::NAME, SMALL_FLOATS],
            Self::Xess => &[ext::mutable_descriptor_type::NAME],

            Self::Dlss => &[
                nvx::binary_import::NAME,
                nvx::image_view_handle::NAME,
                khr::push_descriptor::NAME,
                khr::buffer_device_address::NAME,
            ],
        }
    }

    pub const fn features(self) -> &'static [Feature] {
        match self {
            Self::Fsr => &Feature::OF_FSR,
            Self::Xess => &Feature::OF_XESS,
            Self::Dlss => &Feature::OF_DLSS,
        }
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

impl fmt::Display for Brand {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Fsr => "AMD's FSR",
            Self::Xess => "Intel's XeSS",
            Self::Dlss => "NVIDIA's DLSS",
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Brands {
    bits: u8,
}

impl Brands {
    pub const NONE: Self = Self { bits: 0 };

    pub const fn with(self, brand: Brand) -> Self {
        Self {
            bits: self.bits | brand.bit(),
        }
    }

    pub const fn has(self, brand: Brand) -> bool {
        self.bits & brand.bit() != 0
    }

    pub fn each(self) -> impl Iterator<Item = Brand> {
        Brand::ALL.into_iter().filter(move |brand| self.has(*brand))
    }
}

impl FromIterator<Brand> for Brands {
    fn from_iter<I: IntoIterator<Item = Brand>>(brands: I) -> Self {
        brands.into_iter().fold(Self::NONE, Self::with)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Amd,
    Intel,
    Nvidia,
    Another(u32),
}

impl Vendor {
    const AMD: u32 = 0x1002;
    const INTEL: u32 = 0x8086;
    const NVIDIA: u32 = 0x10de;

    pub const fn of(properties: &vk::PhysicalDeviceProperties) -> Self {
        Self::numbered(properties.vendor_id)
    }

    pub const fn numbered(id: u32) -> Self {
        match id {
            Self::AMD => Self::Amd,
            Self::INTEL => Self::Intel,
            Self::NVIDIA => Self::Nvidia,
            another => Self::Another(another),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Brand, Brands, Vendor};

    #[test]
    fn each_vendor_is_known_by_its_pci_number() {
        assert_eq!(Vendor::numbered(0x1002), Vendor::Amd);
        assert_eq!(Vendor::numbered(0x8086), Vendor::Intel);
        assert_eq!(Vendor::numbered(0x10de), Vendor::Nvidia);
        assert_eq!(Vendor::numbered(0x13b5), Vendor::Another(0x13b5));
    }

    #[test]
    fn a_set_of_brands_holds_what_it_was_given_and_nothing_else() {
        let fsr: Brands = [Brand::Fsr].into_iter().collect();
        let every: Brands = Brand::ALL.into_iter().collect();

        assert!(fsr.has(Brand::Fsr));
        assert!(!fsr.has(Brand::Xess));
        assert!(!Brands::NONE.has(Brand::Fsr));
        assert_eq!(every.each().collect::<Vec<_>>(), Brand::ALL);
    }

    #[test]
    fn no_two_brands_ask_for_the_same_extension() {
        let mut every: Vec<_> = Brand::ALL
            .into_iter()
            .flat_map(|brand| brand.extensions().iter().copied())
            .collect();

        let count = every.len();

        every.sort();
        every.dedup();

        assert_eq!(every.len(), count);
    }
}
