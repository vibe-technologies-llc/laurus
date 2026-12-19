use std::{cmp::Reverse, sync::Arc};

use ash::vk;

use crate::{
    error::{Error, Op, Refusals, Refused, Result},
    features,
    instance::{self, Instance},
    require::{Capabilities, EXTENSIONS, Features, missing},
    version::Version,
};

const HIGHEST_PRIORITY: [f32; 1] = [1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Discrete,
    Integrated,
    Virtual,
    Software,
    Other,
}

impl Kind {
    const fn of(kind: vk::PhysicalDeviceType) -> Self {
        match kind {
            vk::PhysicalDeviceType::DISCRETE_GPU => Self::Discrete,
            vk::PhysicalDeviceType::INTEGRATED_GPU => Self::Integrated,
            vk::PhysicalDeviceType::VIRTUAL_GPU => Self::Virtual,
            vk::PhysicalDeviceType::CPU => Self::Software,
            _ => Self::Other,
        }
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Discrete => 4,
            Self::Integrated => 3,
            Self::Virtual => 2,
            Self::Other => 1,
            Self::Software => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Description {
    pub name: String,
    pub kind: Kind,
    pub vulkan: Version,
}

struct Candidate {
    physical: vk::PhysicalDevice,
    description: Description,
    capabilities: Capabilities,
    main_family: Option<u32>,
}

impl Candidate {
    fn read(instance: &ash::Instance, physical: vk::PhysicalDevice) -> Result<Self> {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) }
            .map_err(Op::ListingDeviceExtensions.failed())?;

        let version = Version::unpacked(properties.api_version);
        let main_family = families
            .iter()
            .position(|family| {
                family
                    .queue_flags
                    .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
            })
            .and_then(|index| u32::try_from(index).ok());

        Ok(Self {
            physical,
            description: Description {
                name: properties.device_name_as_c_str().map_or_else(
                    |_| String::new(),
                    |name| name.to_string_lossy().into_owned(),
                ),
                kind: Kind::of(properties.device_type),
                vulkan: version,
            },
            capabilities: Capabilities {
                version,
                extensions: extensions
                    .iter()
                    .filter_map(|extension| extension.extension_name_as_c_str().ok())
                    .map(Into::into)
                    .collect(),
                features: features::offered_by(instance, physical),
                has_a_queue_for_graphics_and_compute: main_family.is_some(),
            },
            main_family,
        })
    }
}

struct Chosen {
    physical: vk::PhysicalDevice,
    description: Description,
    main_family: u32,
}

fn chosen(candidates: Vec<Candidate>) -> Result<Chosen> {
    let mut adequate = Vec::new();
    let mut refused = Vec::new();

    for candidate in candidates {
        let lacking = missing(&candidate.capabilities);

        match candidate.main_family {
            Some(main_family) if lacking.is_empty() => adequate.push(Chosen {
                physical: candidate.physical,
                description: candidate.description,
                main_family,
            }),
            _ => refused.push(Refused {
                name: candidate.description.name,
                missing: lacking,
            }),
        }
    }

    adequate
        .into_iter()
        .min_by_key(|chosen| Reverse(chosen.description.kind.rank()))
        .ok_or(Error::NoAdequateDevice {
            refused: Refusals(refused),
        })
}

pub(crate) struct Shared {
    raw: ash::Device,
    description: Description,
    _instance: Arc<instance::Shared>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        unsafe {
            self.raw.device_wait_idle().ok();
            self.raw.destroy_device(None);
        }
    }
}

#[derive(Clone)]
pub struct Device {
    shared: Arc<Shared>,
}

impl Device {
    pub fn open(instance: &Instance) -> Result<Self> {
        let raw = instance.shared().raw();
        let physicals =
            unsafe { raw.enumerate_physical_devices() }.map_err(Op::ListingDevices.failed())?;

        let candidates = physicals
            .into_iter()
            .map(|physical| Candidate::read(raw, physical))
            .collect::<Result<Vec<_>>>()?;

        let Chosen {
            physical,
            description,
            main_family,
        } = chosen(candidates)?;

        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(main_family)
            .queue_priorities(&HIGHEST_PRIORITY)];
        let extensions = EXTENSIONS.map(|name| name.as_ptr());

        let device = features::while_asking_for(Features::all(), |features| {
            let asked = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&extensions)
                .push_next(features);

            unsafe { raw.create_device(physical, &asked, None) }
        })
        .map_err(Op::CreatingTheDevice.failed())?;

        tracing::info!(name = description.name, vulkan = %description.vulkan, "opened a Vulkan device");

        Ok(Self {
            shared: Arc::new(Shared {
                raw: device,
                description,
                _instance: Arc::clone(instance.shared()),
            }),
        })
    }

    pub fn description(&self) -> &Description {
        &self.shared.description
    }

    pub fn wait_until_idle(&self) -> Result<()> {
        unsafe { self.shared.raw.device_wait_idle() }.map_err(Op::WaitingForTheDevice.failed())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ash::vk;

    use super::{Candidate, Description, Kind, chosen};
    use crate::{
        error::{Error, Refused},
        require::{Capabilities, EXTENSIONS, Feature, Features, Missing},
        version::Version,
    };

    fn candidate(name: &str, kind: Kind, features: Features) -> Candidate {
        Candidate {
            physical: vk::PhysicalDevice::null(),
            description: Description {
                name: name.to_owned(),
                kind,
                vulkan: Version::new(1, 4, 0),
            },
            capabilities: Capabilities {
                version: Version::new(1, 4, 0),
                extensions: EXTENSIONS.into_iter().map(Into::into).collect(),
                features,
                has_a_queue_for_graphics_and_compute: true,
            },
            main_family: Some(0),
        }
    }

    #[test]
    fn a_discrete_card_is_chosen_over_every_other_kind() {
        let kinds = [
            Kind::Software,
            Kind::Integrated,
            Kind::Discrete,
            Kind::Virtual,
            Kind::Other,
        ];
        let candidates = kinds
            .into_iter()
            .map(|kind| candidate("a device", kind, Features::all()))
            .collect();

        assert_eq!(
            chosen(candidates).expect("a device").description.kind,
            Kind::Discrete
        );
    }

    #[test]
    fn a_software_device_is_chosen_only_when_nothing_else_will_do() {
        let both = vec![
            candidate("software", Kind::Software, Features::all()),
            candidate("integrated", Kind::Integrated, Features::all()),
        ];
        let alone = vec![candidate("software", Kind::Software, Features::all())];

        assert_eq!(
            chosen(both).expect("a device").description.name,
            "integrated"
        );
        assert_eq!(
            chosen(alone).expect("a device").description.name,
            "software"
        );
    }

    #[test]
    fn of_two_of_a_kind_the_first_listed_is_chosen() {
        let candidates = vec![
            candidate("first", Kind::Discrete, Features::all()),
            candidate("second", Kind::Discrete, Features::all()),
        ];

        assert_eq!(
            chosen(candidates).expect("a device").description.name,
            "first"
        );
    }

    #[test]
    fn an_adequate_card_is_chosen_past_a_better_kind_that_cannot_trace() {
        let candidates = vec![
            candidate(
                "discrete",
                Kind::Discrete,
                Features::all().without(Feature::RayTracingPipeline),
            ),
            candidate("integrated", Kind::Integrated, Features::all()),
        ];

        assert_eq!(
            chosen(candidates).expect("a device").description.name,
            "integrated"
        );
    }

    #[test]
    fn with_no_adequate_device_each_is_refused_for_what_it_lacks() {
        let candidates = vec![
            candidate(
                "no tracing",
                Kind::Discrete,
                Features::all().without(Feature::AccelerationStructure),
            ),
            Candidate {
                capabilities: Capabilities {
                    extensions: BTreeSet::new(),
                    ..candidate("no extensions", Kind::Integrated, Features::all()).capabilities
                },
                ..candidate("no extensions", Kind::Integrated, Features::all())
            },
        ];

        let Err(Error::NoAdequateDevice { refused }) =
            chosen(candidates).map(|chosen| chosen.description)
        else {
            panic!("a device was chosen");
        };

        assert_eq!(
            refused.0,
            [
                Refused {
                    name: "no tracing".to_owned(),
                    missing: vec![Missing::Feature(Feature::AccelerationStructure)],
                },
                Refused {
                    name: "no extensions".to_owned(),
                    missing: EXTENSIONS.into_iter().map(Missing::Extension).collect(),
                },
            ]
        );
    }

    #[test]
    fn a_machine_with_no_device_is_refused_with_an_empty_list() {
        let refused = chosen(Vec::new()).map(|chosen| chosen.description);

        assert!(
            matches!(&refused, Err(Error::NoAdequateDevice { refused }) if refused.0.is_empty()),
            "{refused:?}"
        );
    }
}
