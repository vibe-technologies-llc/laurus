use std::{cmp::Reverse, sync::Arc};

use ash::{khr, vk};
use parking_lot::Mutex;

use crate::{
    binding::Sampler,
    error::{Error, Memory, Op, Refusals, Refused, Result},
    features,
    format::Format,
    instance::{self, Instance},
    load::Commands,
    memory::{Allocator, Held, Holding, Image, MemoryUse, WHOLE_COLOUR_IMAGE},
    require::{Capabilities, EXTENSIONS, Features, missing},
    retired::{Graveyard, Retired},
    surface::{self, Surface},
    texture::Table,
    version::Version,
};

const EVERYTHING: u64 = u64::MAX;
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
    fn read(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        presenting_to: Option<&surface::Shared>,
    ) -> Result<Self> {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical) }
            .map_err(Op::ListingDeviceExtensions.failed())?;

        let version = Version::unpacked(properties.api_version);
        let mut main_family = None;

        for (index, family) in (0..).zip(&families) {
            let draws_and_computes = family
                .queue_flags
                .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE);
            let presents = match presenting_to {
                Some(surface) if draws_and_computes => {
                    surface.is_presented_to_by(physical, index)?
                }

                _ => true,
            };

            if draws_and_computes && presents {
                main_family = Some(index);
                break;
            }
        }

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
                has_a_main_queue: main_family.is_some(),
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Submission(u64);

struct MainQueue {
    raw: vk::Queue,
    submitted: u64,
}

pub(crate) struct Shared {
    raw: ash::Device,
    physical: vk::PhysicalDevice,
    description: Description,
    limits: vk::PhysicalDeviceLimits,
    scratch_alignment: u64,
    samplers: Vec<vk::Sampler>,
    textures: Mutex<Table>,
    nothing: Mutex<(vk::Image, vk::ImageView)>,
    structures: khr::acceleration_structure::Device,
    main_family: u32,
    main_queue: Mutex<MainQueue>,
    landed: vk::Semaphore,
    retired: Mutex<Graveyard>,
    memory: Mutex<Allocator>,
    instance: Arc<instance::Shared>,
}

impl Shared {
    pub(crate) const fn raw(&self) -> &ash::Device {
        &self.raw
    }

    pub(crate) const fn physical(&self) -> vk::PhysicalDevice {
        self.physical
    }

    pub(crate) const fn main_family(&self) -> u32 {
        self.main_family
    }

    pub(crate) const fn largest_picture(&self) -> u32 {
        self.limits.max_image_dimension2_d
    }

    pub(crate) const fn structures(&self) -> &khr::acceleration_structure::Device {
        &self.structures
    }

    pub(crate) const fn scratch_alignment(&self) -> u64 {
        self.scratch_alignment
    }

    pub(crate) fn with_the_textures<T>(
        &self,
        work: impl FnOnce(&mut Table, &ash::Device) -> T,
    ) -> T {
        work(&mut self.textures.lock(), &self.raw)
    }

    pub(crate) const fn limits(&self) -> &vk::PhysicalDeviceLimits {
        &self.limits
    }

    pub(crate) fn sampler(&self, wanted: Sampler) -> vk::Sampler {
        self.samplers
            .get(wanted as usize)
            .copied()
            .unwrap_or_default()
    }

    pub(crate) const fn instance(&self) -> &Arc<instance::Shared> {
        &self.instance
    }

    pub(crate) fn with_the_main_queue<T>(&self, work: impl FnOnce(vk::Queue) -> T) -> T {
        work(self.main_queue.lock().raw)
    }

    pub(crate) fn submit(
        &self,
        commands: vk::CommandBuffer,
        waited_for: &[vk::SemaphoreSubmitInfo<'_>],
        signalled: &[vk::SemaphoreSubmitInfo<'_>],
    ) -> Result<Submission> {
        let mut queue = self.main_queue.lock();

        let number = queue.submitted + 1;
        let landing = vk::SemaphoreSubmitInfo::default()
            .semaphore(self.landed)
            .value(number)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS);
        let signalled: Vec<_> = signalled.iter().copied().chain([landing]).collect();
        let run = [vk::CommandBufferSubmitInfo::default().command_buffer(commands)];

        let submitted = [vk::SubmitInfo2::default()
            .wait_semaphore_infos(waited_for)
            .command_buffer_infos(&run)
            .signal_semaphore_infos(&signalled)];

        unsafe {
            self.raw
                .queue_submit2(queue.raw, &submitted, vk::Fence::null())
        }
        .map_err(Op::Submitting.failed())?;
        queue.submitted = number;
        drop(queue);
        self.destroy_what_landed();

        Ok(Submission(number))
    }

    pub(crate) fn wait_for(&self, submission: Submission) -> Result<()> {
        let semaphores = [self.landed];
        let values = [submission.0];

        let waited_for = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);

        unsafe { self.raw.wait_semaphores(&waited_for, u64::MAX) }
            .map_err(Op::WaitingForAFrame.failed())
    }

    fn landed(&self) -> u64 {
        unsafe { self.raw.get_semaphore_counter_value(self.landed) }.unwrap_or(0)
    }

    pub(crate) fn retire(&self, retired: Retired, held: Option<Held>) {
        let until = self.main_queue.lock().submitted;

        self.retired.lock().bury(until, retired, held);
        self.destroy_what_landed();
    }

    pub(crate) fn retire_past_the_next_submission(&self, retired: Retired) {
        let until = self.main_queue.lock().submitted + 1;

        self.retired.lock().bury(until, retired, None);
    }

    fn destroy_what_landed(&self) {
        self.destroy_what_waits_until(self.landed());
    }

    fn destroy_what_waits_until(&self, landed: u64) {
        let landed = self.retired.lock().landed(landed);

        for waiting in landed {
            waiting.retired.destroy(self);

            if let Some(held) = waiting.held {
                self.memory.lock().give_back(&self.raw, held);
            }
        }
    }

    pub(crate) fn hold(
        &self,
        needed: vk::MemoryRequirements,
        wanted: Memory,
        holding: Holding,
    ) -> Result<Held> {
        self.memory.lock().hold(&self.raw, needed, wanted, holding)
    }

    pub(crate) fn wait_until_idle(&self) -> Result<()> {
        let nothing_is_submitted_meanwhile = self.main_queue.lock();

        unsafe { self.raw.device_wait_idle() }.map_err(Op::WaitingForTheDevice.failed())?;
        drop(nothing_is_submitted_meanwhile);
        self.destroy_what_waits_until(EVERYTHING);

        Ok(())
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.wait_until_idle().ok();
        self.destroy_what_waits_until(EVERYTHING);
        self.memory.get_mut().release_all(&self.raw);

        self.textures.get_mut().destroy(&self.raw);

        let (image, view) = *self.nothing.get_mut();

        unsafe {
            self.raw.destroy_image_view(view, None);
            self.raw.destroy_image(image, None);

            for sampler in self.samplers.drain(..) {
                self.raw.destroy_sampler(sampler, None);
            }

            self.raw.destroy_semaphore(self.landed, None);
            self.raw.destroy_device(None);
        }
    }
}

fn timeline_of(device: &ash::Device) -> Result<vk::Semaphore> {
    let mut counting =
        vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);

    let asked = vk::SemaphoreCreateInfo::default().push_next(&mut counting);

    unsafe { device.create_semaphore(&asked, None) }.map_err(Op::CreatingASemaphore.failed())
}

fn texture_of_nothing(device: &Arc<Shared>) -> Result<Image> {
    let image = Image::new(
        device,
        Format::FourBytes,
        vk::Extent2D {
            width: 1,
            height: 1,
        },
        vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
    )?;
    let commands = Commands::begun(device)?;
    let moved = |from, to| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .old_layout(from)
            .new_layout(to)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image.raw())
            .subresource_range(WHOLE_COLOUR_IMAGE)
    };
    let to_be_written = [moved(
        vk::ImageLayout::UNDEFINED,
        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
    )];
    let to_be_sampled = [moved(
        vk::ImageLayout::TRANSFER_DST_OPTIMAL,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
    )];
    let white = vk::ClearColorValue { float32: [1.0; 4] };

    unsafe {
        device.raw.cmd_pipeline_barrier2(
            commands.buffer,
            &vk::DependencyInfo::default().image_memory_barriers(&to_be_written),
        );
        device.raw.cmd_clear_color_image(
            commands.buffer,
            image.raw(),
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &white,
            &[WHOLE_COLOUR_IMAGE],
        );
        device.raw.cmd_pipeline_barrier2(
            commands.buffer,
            &vk::DependencyInfo::default().image_memory_barriers(&to_be_sampled),
        );
    }

    device.wait_for(commands.submitted()?)?;

    Ok(image)
}

#[derive(Clone)]
pub struct Device {
    shared: Arc<Shared>,
}

impl Device {
    pub fn open(instance: &Instance) -> Result<Self> {
        Self::opened(instance, None)
    }

    pub fn open_to_present(instance: &Instance, surface: &Surface) -> Result<Self> {
        if !Arc::ptr_eq(instance.shared(), surface.shared().instance()) {
            return Err(Error::OfAnotherInstance);
        }

        Self::opened(instance, Some(surface.shared()))
    }

    fn opened(instance: &Instance, presenting_to: Option<&surface::Shared>) -> Result<Self> {
        let raw = instance.shared().raw();
        let physicals =
            unsafe { raw.enumerate_physical_devices() }.map_err(Op::ListingDevices.failed())?;

        let candidates = physicals
            .into_iter()
            .map(|physical| Candidate::read(raw, physical, presenting_to))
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
        let main_queue = unsafe { device.get_device_queue(main_family, 0) };
        let landed =
            timeline_of(&device).inspect_err(|_| unsafe { device.destroy_device(None) })?;
        let memory_offered = unsafe { raw.get_physical_device_memory_properties(physical) };

        tracing::info!(name = description.name, vulkan = %description.vulkan, "opened a Vulkan device");

        let mut structured = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut indexed = vk::PhysicalDeviceVulkan12Properties::default();

        let mut properties = vk::PhysicalDeviceProperties2::default()
            .push_next(&mut structured)
            .push_next(&mut indexed);

        unsafe { raw.get_physical_device_properties2(physical, &mut properties) };

        let limits = properties.properties.limits;
        let textures_offered = indexed
            .max_descriptor_set_update_after_bind_sampled_images
            .min(indexed.max_per_stage_descriptor_update_after_bind_sampled_images);

        let structures = khr::acceleration_structure::Device::new(raw, &device);
        let mut shared = Shared {
            raw: device,
            physical,
            description,
            limits,
            scratch_alignment: u64::from(
                structured.min_acceleration_structure_scratch_offset_alignment,
            )
            .max(1),
            samplers: Vec::new(),
            textures: Mutex::new(Table::unmade()),
            nothing: Mutex::default(),
            structures,
            main_family,
            main_queue: Mutex::new(MainQueue {
                raw: main_queue,
                submitted: 0,
            }),
            landed,
            retired: Mutex::new(Graveyard::default()),
            memory: Mutex::new(Allocator::new(memory_offered)),
            instance: Arc::clone(instance.shared()),
        };

        for sampler in Sampler::ALL {
            let created = sampler.created(&shared.raw)?;

            shared.samplers.push(created);
        }

        let shared = Arc::new(shared);
        let (image, view) = texture_of_nothing(&shared)?.taken_apart();

        *shared.nothing.lock() = (image, view);
        shared.with_the_textures(|table, raw| table.make(raw, textures_offered, view))?;

        Ok(Self { shared })
    }

    pub fn description(&self) -> &Description {
        &self.shared.description
    }

    pub fn wait_until_idle(&self) -> Result<()> {
        self.shared.wait_until_idle()
    }

    pub fn memory(&self) -> MemoryUse {
        self.shared.memory.lock().in_use()
    }

    pub(crate) const fn shared(&self) -> &Arc<Shared> {
        &self.shared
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
                has_a_main_queue: true,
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
