use std::fmt;

use ash::vk;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub(crate) const fn packed(self) -> u32 {
        vk::make_api_version(0, self.major, self.minor, self.patch)
    }

    pub(crate) const fn unpacked(packed: u32) -> Self {
        Self {
            major: vk::api_version_major(packed),
            minor: vk::api_version_minor(packed),
            patch: vk::api_version_patch(packed),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::Version;

    #[test]
    fn a_version_is_ordered_by_its_parts_from_the_left() {
        assert!(Version::new(1, 4, 0) > Version::new(1, 3, 299));
        assert!(Version::new(1, 4, 1) > Version::new(1, 4, 0));
        assert!(Version::new(2, 0, 0) > Version::new(1, 9, 9));
    }

    #[test]
    fn a_version_survives_being_packed_for_vulkan() {
        let version = Version::new(1, 4, 363);

        assert_eq!(Version::unpacked(version.packed()), version);
        assert_eq!(version.to_string(), "1.4.363");
    }
}
