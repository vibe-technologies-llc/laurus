use std::fmt;

use ash::vk;

use crate::{require::Missing, version::Version};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the Vulkan loader could not be loaded")]
    LoaderMissing {
        #[source]
        source: Box<ash::LoadingError>,
    },
    #[error("the Vulkan loader offers {found}, and laurus needs {needed}")]
    LoaderTooOld { found: Version, needed: Version },
    #[error("the Vulkan validation layer is not installed")]
    ValidationMissing,
    #[error("Vulkan failed while {op}")]
    Vulkan {
        op: Op,
        #[source]
        source: vk::Result,
    },
    #[error("no Vulkan device here can run laurus{refused}")]
    NoAdequateDevice { refused: Refusals },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    ReadingTheLoaderVersion,
    ListingLayers,
    ListingInstanceExtensions,
    CreatingTheInstance,
    ListeningForValidation,
    ListingDevices,
    ListingDeviceExtensions,
    CreatingTheDevice,
    WaitingForTheDevice,
}

impl fmt::Display for Op {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ReadingTheLoaderVersion => "reading the loader's version",
            Self::ListingLayers => "listing the layers",
            Self::ListingInstanceExtensions => "listing the instance's extensions",
            Self::CreatingTheInstance => "creating the instance",
            Self::ListeningForValidation => "listening for validation messages",
            Self::ListingDevices => "listing the devices",
            Self::ListingDeviceExtensions => "listing a device's extensions",
            Self::CreatingTheDevice => "creating the device",
            Self::WaitingForTheDevice => "waiting for the device to finish",
        })
    }
}

impl Op {
    pub(crate) fn failed(self) -> impl FnOnce(vk::Result) -> Error {
        move |source| Error::Vulkan { op: self, source }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub name: String,
    pub missing: Vec<Missing>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refusals(pub Vec<Refused>);

impl fmt::Display for Refusals {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return formatter.write_str(": none was found");
        }

        for refused in &self.0 {
            write!(formatter, "\n  {} lacks ", refused.name)?;

            for (index, missing) in refused.missing.iter().enumerate() {
                let separator = if index == 0 { "" } else { ", " };

                write!(formatter, "{separator}{missing}")?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, Refusals, Refused};
    use crate::{
        require::{Feature, Missing},
        version::Version,
    };

    #[test]
    fn error_stays_small_enough_for_result_large_err() {
        assert!(size_of::<Error>() <= 128, "{}", size_of::<Error>());
    }

    #[test]
    fn a_machine_with_no_device_is_told_none_was_found() {
        let error = Error::NoAdequateDevice {
            refused: Refusals::default(),
        };

        assert_eq!(
            error.to_string(),
            "no Vulkan device here can run laurus: none was found"
        );
    }

    #[test]
    fn every_refused_device_is_listed_with_all_it_lacks() {
        let error = Error::NoAdequateDevice {
            refused: Refusals(vec![
                Refused {
                    name: "An older card".to_owned(),
                    missing: vec![
                        Missing::Version {
                            found: Version::new(1, 3, 0),
                        },
                        Missing::Feature(Feature::RayQuery),
                    ],
                },
                Refused {
                    name: "A software rasterizer".to_owned(),
                    missing: vec![Missing::Feature(Feature::AccelerationStructure)],
                },
            ]),
        };

        assert_eq!(
            error.to_string(),
            "no Vulkan device here can run laurus\n  An older card lacks Vulkan 1.4.0 (it offers 1.3.0), the feature \
             rayQuery\n  A software rasterizer lacks the feature accelerationStructure"
        );
    }
}
