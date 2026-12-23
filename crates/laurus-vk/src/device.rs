use std::{
    cmp::Reverse,
    collections::BTreeSet,
    ffi::{CStr, CString},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

use ash::{khr, vk};
use parking_lot::Mutex;

use crate::{
    binding::Sampler,
    brand::{Brand, Brands, Vendor},
    calls::Calls,
    compiled::Compiled,
    compiling::Compiling,
    emptying::Resident,
    error::{Error, Memory, Op, Refusals, Refused, Result},
    features,
    films::{Films, decodes_films},
    format::Format,
    heap::BYTES_OF_A_CHUNK,
    instance::{self, Instance},
    latency::{LatencyCalls, Lowering},
    launch::Launches,
    load::Commands,
    memory::{
        Allocator, Held, HeldFor, Holding, Image, MemoryUse, Needed, Room, WHOLE_COLOUR_IMAGE,
    },
    queue::{Families, Lane, Queue, Reached, Submission},
    require::{Capabilities, EXTENSIONS, Features, TELLS_THE_ROOM_LEFT, missing},
    retired::{Graveyard, Retired, Waiting},
    surface::{self, Surface},
    texture::Table,
    timepiece::{Ticked, Timepiece, extension_that_tells_the_time},
    version::Version,
};

const FIRST_IN_LINE: [f32; 1] = [1.0];
const TELLS_ITS_DRIVER: Version = Version::new(1, 2, 0);
const LAST_IN_LINE: [f32; 1] = [0.0];
const IN_THE_MIDDLE_OF_THE_LINE: [f32; 1] = [0.5];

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
    pub vendor: Vendor,
    pub vulkan: Version,
    pub driver: String,
}

const WHAT_A_SHADER_ADDS_UP_WITH: vk::SubgroupFeatureFlags = vk::SubgroupFeatureFlags::from_raw(
    vk::SubgroupFeatureFlags::BASIC.as_raw()
        | vk::SubgroupFeatureFlags::BALLOT.as_raw()
        | vk::SubgroupFeatureFlags::ARITHMETIC.as_raw(),
);

fn driver_named(
    instance: &ash::Instance,
    physical: vk::PhysicalDevice,
    version: Version,
) -> String {
    if version < TELLS_ITS_DRIVER {
        return String::new();
    }

    let mut told = vk::PhysicalDeviceDriverProperties::default();

    let mut asked = vk::PhysicalDeviceProperties2::default().push_next(&mut told);

    unsafe { instance.get_physical_device_properties2(physical, &mut asked) };

    [told.driver_name_as_c_str(), told.driver_info_as_c_str()]
        .into_iter()
        .filter_map(|said| said.ok())
        .map(|said| said.to_string_lossy().into_owned())
        .filter(|said| !said.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn adds_up_over_subgroups(instance: &ash::Instance, physical: vk::PhysicalDevice) -> bool {
    let mut told = vk::PhysicalDeviceSubgroupProperties::default();

    let mut asked = vk::PhysicalDeviceProperties2::default().push_next(&mut told);

    unsafe { instance.get_physical_device_properties2(physical, &mut asked) };

    told.supported_stages
        .contains(vk::ShaderStageFlags::COMPUTE)
        && told
            .supported_operations
            .contains(WHAT_A_SHADER_ADDS_UP_WITH)
}

struct Candidate {
    physical: vk::PhysicalDevice,
    description: Description,
    capabilities: Capabilities,
    lowering: Lowering,
    families: Option<Families>,
}

impl Candidate {
    fn read(
        instance: &ash::Instance,
        physical: vk::PhysicalDevice,
        presenting_to: Option<&surface::Shared>,
        surfaces_tell_more: bool,
    ) -> Result<Self> {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let families = unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let listed = unsafe { instance.enumerate_device_extension_properties(physical) }
            .map_err(Op::ListingDeviceExtensions.failed())?;

        let version = Version::unpacked(properties.api_version);
        let mut main_family = None;

        for (index, family) in (0..).zip(&families) {
            let does_everything = family.queue_flags.contains(
                vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE | vk::QueueFlags::SPARSE_BINDING,
            );
            let presents = match presenting_to {
                Some(surface) if does_everything => surface.is_presented_to_by(physical, index)?,

                _ => true,
            };

            if does_everything && presents {
                main_family = Some(index);
                break;
            }
        }

        let extensions: BTreeSet<CString> = listed
            .iter()
            .filter_map(|extension| extension.extension_name_as_c_str().ok())
            .map(Into::into)
            .collect();
        let features = features::offered_by(instance, physical, &extensions);

        let lowering = Lowering::offered(&extensions, features, surfaces_tell_more);
        let films = decodes_films(instance, physical, &extensions);

        Ok(Self {
            physical,
            description: Description {
                name: properties.device_name_as_c_str().map_or_else(
                    |_| String::new(),
                    |name| name.to_string_lossy().into_owned(),
                ),
                kind: Kind::of(properties.device_type),
                vendor: Vendor::of(&properties),
                vulkan: version,
                driver: driver_named(instance, physical, version),
            },
            capabilities: Capabilities {
                version,
                features,
                extensions,
                has_a_main_queue: main_family.is_some(),
                adds_up_over_subgroups: adds_up_over_subgroups(instance, physical),
            },
            lowering,
            families: main_family.map(|frames| Families {
                films,
                ..Families::beside(frames, &families)
            }),
        })
    }
}

struct Chosen {
    physical: vk::PhysicalDevice,
    description: Description,
    families: Families,
    tells_the_room_left: bool,
    tells_the_time: Option<&'static CStr>,
    brands_taken: Brands,
    lowering: Lowering,
}

fn chosen(candidates: Vec<Candidate>) -> Result<Chosen> {
    let mut adequate = Vec::new();
    let mut refused = Vec::new();

    for candidate in candidates {
        let lacking = missing(&candidate.capabilities);

        match candidate.families {
            Some(families) if lacking.is_empty() => adequate.push(Chosen {
                physical: candidate.physical,
                description: candidate.description,
                families,
                tells_the_room_left: candidate
                    .capabilities
                    .extensions
                    .contains(TELLS_THE_ROOM_LEFT),
                tells_the_time: extension_that_tells_the_time(&candidate.capabilities.extensions),
                brands_taken: candidate.capabilities.brands_taken(),
                lowering: candidate.lowering,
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
    physical: vk::PhysicalDevice,
    description: Description,
    limits: vk::PhysicalDeviceLimits,
    largest_buffer: u64,
    largest_allocation: u64,
    scratch_alignment: u64,
    samplers: Vec<vk::Sampler>,
    textures: Mutex<Table>,
    nothing: Mutex<(vk::Image, vk::ImageView)>,
    structures: khr::acceleration_structure::Device,
    launches: Launches,
    calls: Calls,
    frames: Arc<Queue>,
    loads: Option<Arc<Queue>>,
    films: Option<Films>,
    families: Vec<u32>,
    retired: Mutex<Graveyard>,
    memory: Mutex<Allocator>,
    tells_the_room_left: bool,
    timepiece: Option<Timepiece>,
    brands_taken: Brands,
    lowering: Lowering,
    latency: LatencyCalls,
    held_to: AtomicU64,
    compiled: OnceLock<Compiled>,
    instance: Arc<instance::Shared>,
}

impl Shared {
    pub(crate) const fn raw(&self) -> &ash::Device {
        &self.raw
    }

    pub(crate) const fn physical(&self) -> vk::PhysicalDevice {
        self.physical
    }

    pub(crate) const fn takes(&self, brand: Brand) -> bool {
        self.brands_taken.has(brand)
    }

    pub(crate) const fn lowering(&self) -> Lowering {
        self.lowering
    }

    pub(crate) const fn latency(&self) -> &LatencyCalls {
        &self.latency
    }

    pub(crate) fn family_of(&self, lane: Lane) -> u32 {
        self.queue(lane).family()
    }

    pub(crate) fn families(&self) -> &[u32] {
        &self.families
    }

    fn queue(&self, lane: Lane) -> &Queue {
        match lane {
            Lane::Frames => &self.frames,
            Lane::Loads => self.loads.as_ref().unwrap_or(&self.frames),
            Lane::Films => self.films.as_ref().map_or(&self.frames, Films::queue),
        }
    }

    pub(crate) const fn films(&self) -> Option<&Films> {
        self.films.as_ref()
    }

    pub(crate) const fn largest_picture(&self) -> u32 {
        self.limits.max_image_dimension2_d
    }

    pub(crate) const fn structures(&self) -> &khr::acceleration_structure::Device {
        &self.structures
    }

    pub(crate) const fn launches(&self) -> &Launches {
        &self.launches
    }

    pub(crate) const fn calls(&self) -> &Calls {
        &self.calls
    }

    pub(crate) fn properties(&self) -> vk::PhysicalDeviceProperties {
        unsafe {
            self.instance
                .raw()
                .get_physical_device_properties(self.physical)
        }
    }

    pub(crate) fn compiled(&self) -> Option<&Compiled> {
        self.compiled.get()
    }

    pub(crate) fn compiles_into(&self, compiled: Compiled) {
        if let Err(unused) = self.compiled.set(compiled) {
            unused.destroyed(&self.raw);
        }
    }

    pub(crate) fn pipeline_cache(&self) -> vk::PipelineCache {
        self.compiled().map(Compiled::raw).unwrap_or_default()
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

    pub(crate) fn largest_heap(&self) -> u64 {
        let most = u64::from(self.limits.max_storage_buffer_range).min(self.largest_buffer);

        most / BYTES_OF_A_CHUNK * BYTES_OF_A_CHUNK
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
        self.frames.while_held(work)
    }

    pub(crate) fn submit(
        &self,
        lane: Lane,
        commands: vk::CommandBuffer,
        waited_for: &[vk::SemaphoreSubmitInfo<'_>],
        signalled: &[vk::SemaphoreSubmitInfo<'_>],
    ) -> Result<Submission> {
        let loads = self.loads.as_deref().filter(|_| lane == Lane::Frames);
        let number = self
            .queue(lane)
            .submit(&self.raw, commands, waited_for, signalled, loads)?;

        self.destroy_what_landed();

        Ok(Submission { lane, number })
    }

    pub(crate) fn reaching(&self, submission: Submission) -> vk::SemaphoreSubmitInfo<'static> {
        self.queue(submission.lane).reaching(submission.number)
    }

    pub(crate) fn bind(
        &self,
        lane: Lane,
        buffer: vk::Buffer,
        bound: &[vk::SparseMemoryBind],
    ) -> Result<()> {
        self.queue(lane).bind(&self.raw, buffer, bound)?;

        Ok(())
    }

    pub(crate) fn let_go(&self, held: impl IntoIterator<Item = Held>) {
        let until = self.submitted();
        let mut retired = self.retired.lock();

        for held in held {
            retired.bury(until, Retired::Memory, Some(held));
        }
    }

    pub(crate) fn wait_for(&self, submission: Submission) -> Result<()> {
        self.queue(submission.lane)
            .wait_for(&self.raw, submission.number)
    }

    fn landed(&self) -> Reached {
        Reached {
            frames: self.frames.landed(&self.raw),
            loads: self
                .loads
                .as_ref()
                .map_or(0, |loads| loads.landed(&self.raw)),
            films: self
                .films
                .as_ref()
                .map_or(0, |films| films.queue().landed(&self.raw)),
        }
    }

    fn submitted(&self) -> Reached {
        Reached {
            frames: self.frames.submitted(),
            loads: self.loads.as_ref().map_or(0, |loads| loads.submitted()),
            films: self
                .films
                .as_ref()
                .map_or(0, |films| films.queue().submitted()),
        }
    }

    pub(crate) fn retire(&self, retired: Retired, held: Option<Held>) {
        self.retired.lock().bury(self.submitted(), retired, held);
        self.destroy_what_landed();
    }

    pub(crate) fn retire_past_the_next_submission(&self, retired: Retired) {
        let submitted = self.submitted();
        let until = Reached {
            frames: submitted.frames + 1,
            ..submitted
        };

        self.retired.lock().bury(until, retired, None);
    }

    fn destroy_what_landed(&self) {
        self.destroy_what_waits_until(self.landed());
    }

    fn destroy_what_waits_until(&self, landed: Reached) {
        let landed = self.retired.lock().landed(landed);

        self.destroy(landed);
    }

    fn destroy(&self, unused: Vec<Waiting>) {
        for waiting in unused {
            waiting.retired.destroy(self);

            if let Some(held) = waiting.held {
                self.memory.lock().give_back(&self.raw, held);
            }
        }

        self.memory.lock().give_up_what_stayed_empty(&self.raw);
    }

    pub(crate) fn hold(
        &self,
        needed: Needed,
        wanted: Memory,
        what: (Holding, HeldFor),
    ) -> Result<Held> {
        self.memory.lock().hold(&self.raw, needed, wanted, what)
    }

    pub(crate) fn emptying(&self, movable: &[Resident]) -> BTreeSet<usize> {
        self.memory.lock().emptying(movable)
    }

    pub(crate) fn stops_emptying(&self, blocks: &BTreeSet<usize>) {
        self.memory.lock().stops_emptying(blocks);
    }

    pub(crate) fn kind_on_the_device(&self, fitting: u32) -> Option<u32> {
        self.memory.lock().kind_on_the_device(fitting)
    }

    pub(crate) const fn largest_allocation(&self) -> u64 {
        self.largest_allocation
    }

    pub(crate) const fn tells_the_time(&self) -> bool {
        self.timepiece.is_some()
    }

    pub(crate) fn ticks(&self) -> Option<Ticked> {
        self.timepiece.as_ref()?.ticks()
    }

    fn room(&self) -> Room {
        let mut told = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();

        if self.tells_the_room_left {
            let mut asked = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut told);

            unsafe {
                self.instance
                    .raw()
                    .get_physical_device_memory_properties2(self.physical, &mut asked);
            }
        }

        let room = self
            .memory
            .lock()
            .room(self.tells_the_room_left.then_some(&told));

        Room {
            most: room.most.min(self.held_to.load(Ordering::Relaxed)),
            ..room
        }
    }

    pub(crate) fn wait_until_idle(&self) -> Result<()> {
        let idle = || match &self.films {
            Some(films) => films
                .queue()
                .while_held(|_| unsafe { self.raw.device_wait_idle() }),
            None => unsafe { self.raw.device_wait_idle() },
        };

        let retired_before_the_wait = self.retired.lock().landed(Reached::EVERYTHING);

        let waited = self.frames.while_held(|_| match &self.loads {
            Some(loads) => loads.while_held(|_| idle()),
            None => idle(),
        });

        if let Err(refused) = waited {
            self.retired.lock().rebury(retired_before_the_wait);

            return Err(Op::WaitingForTheDevice.failed()(refused));
        }

        self.destroy(retired_before_the_wait);

        Ok(())
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.wait_until_idle().ok();
        self.destroy_what_waits_until(Reached::EVERYTHING);
        self.memory.get_mut().release_all(&self.raw);

        self.textures.get_mut().destroy(&self.raw);

        if let Some(compiled) = self.compiled.take() {
            compiled.keep(&self.raw);
            compiled.destroyed(&self.raw);
        }

        let (image, view) = *self.nothing.get_mut();

        unsafe {
            self.raw.destroy_image_view(view, None);
            self.raw.destroy_image(image, None);

            for sampler in self.samplers.drain(..) {
                self.raw.destroy_sampler(sampler, None);
            }
        }

        for queue in [Some(&*self.frames), self.loads.as_deref()]
            .into_iter()
            .flatten()
            .chain(self.films.as_ref().map(Films::queue))
        {
            queue.destroy(&self.raw);
        }

        unsafe { self.raw.destroy_device(None) };
    }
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
        HeldFor::Textures,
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

#[derive(Clone, Copy)]
enum Queues {
    AllThereAre,
    OneForAll,
}

#[derive(Clone)]
pub struct Device {
    shared: Arc<Shared>,
    compiles: Compiling,
}

impl Device {
    pub fn open(instance: &Instance) -> Result<Self> {
        Self::opened(instance, None, Queues::AllThereAre)
    }

    pub fn open_with_one_queue(instance: &Instance) -> Result<Self> {
        Self::opened(instance, None, Queues::OneForAll)
    }

    pub fn has_a_queue_for_loads(&self) -> bool {
        self.shared.loads.is_some()
    }

    pub fn open_to_present(instance: &Instance, surface: &Surface) -> Result<Self> {
        if !Arc::ptr_eq(instance.shared(), surface.shared().instance()) {
            return Err(Error::OfAnotherInstance);
        }

        Self::opened(instance, Some(surface.shared()), Queues::AllThereAre)
    }

    fn opened(
        instance: &Instance,
        presenting_to: Option<&surface::Shared>,
        queues: Queues,
    ) -> Result<Self> {
        let raw = instance.shared().raw();
        let physicals =
            unsafe { raw.enumerate_physical_devices() }.map_err(Op::ListingDevices.failed())?;

        let candidates = physicals
            .into_iter()
            .map(|physical| {
                Candidate::read(
                    raw,
                    physical,
                    presenting_to,
                    instance.shared().surfaces_tell_more().is_some(),
                )
            })
            .collect::<Result<Vec<_>>>()?;

        let Chosen {
            physical,
            description,
            families,
            tells_the_room_left,
            tells_the_time,
            brands_taken,
            lowering,
        } = chosen(candidates)?;
        let families = match queues {
            Queues::AllThereAre => families,
            Queues::OneForAll => Families {
                frames: families.frames,
                loads: None,
                films: None,
            },
        };
        let lowering = if presenting_to.is_some() {
            lowering
        } else {
            Lowering::NOTHING
        };

        let queue = |family, priority| {
            vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(priority)
        };
        let queues: Vec<_> = [queue(families.frames, &FIRST_IN_LINE)]
            .into_iter()
            .chain(families.loads.map(|family| queue(family, &LAST_IN_LINE)))
            .chain(
                families
                    .films
                    .map(|family| queue(family, &IN_THE_MIDDLE_OF_THE_LINE)),
            )
            .collect();
        let extensions: Vec<_> = EXTENSIONS
            .into_iter()
            .chain(tells_the_room_left.then_some(TELLS_THE_ROOM_LEFT))
            .chain(tells_the_time)
            .chain(
                brands_taken
                    .each()
                    .flat_map(|brand| brand.extensions().iter().copied()),
            )
            .chain(lowering.extensions())
            .chain(families.films.into_iter().flat_map(|_| Films::EXTENSIONS))
            .map(CStr::as_ptr)
            .collect();
        let asked_for = Features::required()
            .and(Features::of_each(brands_taken))
            .and(lowering.features());

        let device = features::while_asking_for(asked_for, |features| {
            let asked = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .enabled_extension_names(&extensions)
                .push_next(features);

            unsafe { raw.create_device(physical, &asked, None) }
        })
        .map_err(Op::CreatingTheDevice.failed())?;
        let made = Queue::of(&device, families.frames).and_then(|frames| {
            let loads = families
                .loads
                .map(|family| Queue::of(&device, family))
                .transpose()
                .inspect_err(|_| frames.destroy(&device))?;
            let films = families
                .films
                .map(|family| Films::of(instance.shared(), &device, family))
                .transpose()
                .inspect_err(|_| {
                    frames.destroy(&device);

                    if let Some(loads) = &loads {
                        loads.destroy(&device);
                    }
                })?;

            Ok((frames, loads, films))
        });

        let (frames, loads, films) =
            made.inspect_err(|_| unsafe { device.destroy_device(None) })?;
        let memory_offered = unsafe { raw.get_physical_device_memory_properties(physical) };

        tracing::info!(name = description.name, vulkan = %description.vulkan, "opened a Vulkan device");

        let mut structured = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut launched = vk::PhysicalDeviceRayTracingPipelinePropertiesKHR::default();
        let mut indexed = vk::PhysicalDeviceVulkan12Properties::default();
        let mut maintained = vk::PhysicalDeviceVulkan13Properties::default();
        let mut allocated = vk::PhysicalDeviceVulkan11Properties::default();

        let mut properties = vk::PhysicalDeviceProperties2::default()
            .push_next(&mut structured)
            .push_next(&mut launched)
            .push_next(&mut indexed)
            .push_next(&mut maintained)
            .push_next(&mut allocated);

        unsafe { raw.get_physical_device_properties2(physical, &mut properties) };

        let limits = properties.properties.limits;
        let textures_offered = indexed
            .max_descriptor_set_update_after_bind_sampled_images
            .min(indexed.max_per_stage_descriptor_update_after_bind_sampled_images);

        let structures = khr::acceleration_structure::Device::new(raw, &device);
        let launches = Launches::of(raw, &device, &launched);
        let calls = Calls::of(raw, &device);
        let latency = LatencyCalls::of(raw, &device, lowering);
        let timepiece = tells_the_time
            .and_then(|through| Timepiece::of(instance.shared(), physical, &device, through));

        if !lowering.is_nothing() {
            tracing::info!(?lowering, "latency can be kept low");
        }

        let mut shared = Shared {
            raw: device,
            physical,
            description,
            limits,
            largest_buffer: maintained.max_buffer_size,
            largest_allocation: allocated.max_memory_allocation_size,
            scratch_alignment: u64::from(
                structured.min_acceleration_structure_scratch_offset_alignment,
            )
            .max(1),
            samplers: Vec::new(),
            textures: Mutex::new(Table::unmade()),
            nothing: Mutex::default(),
            structures,
            launches,
            calls,
            frames,
            loads,
            films,
            families: families.drawn_and_loaded(),
            retired: Mutex::new(Graveyard::default()),
            memory: Mutex::new(Allocator::new(memory_offered)),
            tells_the_room_left,
            timepiece,
            brands_taken,
            lowering,
            latency,
            held_to: AtomicU64::new(u64::MAX),
            compiled: OnceLock::new(),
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

        Ok(Self {
            shared,
            compiles: Compiling::AtOnce,
        })
    }

    pub fn description(&self) -> &Description {
        &self.shared.description
    }

    pub fn takes(&self, brand: Brand) -> bool {
        self.shared.takes(brand)
    }

    pub fn wait_until_idle(&self) -> Result<()> {
        self.shared.wait_until_idle()
    }

    pub fn memory(&self) -> MemoryUse {
        self.shared.memory.lock().in_use()
    }

    pub fn tells_the_time(&self) -> bool {
        self.shared.tells_the_time()
    }

    pub fn memory_held(&self) -> [(HeldFor, u64); HeldFor::ALL.len()] {
        self.shared.memory.lock().held()
    }

    pub fn memory_kept_empty(&self) -> u64 {
        self.shared.memory.lock().kept_empty()
    }

    pub fn room(&self) -> Room {
        self.shared.room()
    }

    pub fn hold_to(&self, bytes: u64) {
        self.shared.held_to.store(bytes, Ordering::Relaxed);
    }

    pub(crate) const fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    pub(crate) const fn compiles(&self) -> &Compiling {
        &self.compiles
    }

    pub(crate) fn compiling(&self, compiles: Compiling) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            compiles,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ash::vk;

    use super::{Candidate, Description, Kind, chosen};
    use crate::{
        brand::Vendor,
        error::{Error, Refused},
        latency::Lowering,
        queue::Families,
        require::{Capabilities, EXTENSIONS, Feature, Features, Missing},
        version::Version,
    };

    fn candidate(name: &str, kind: Kind, features: Features) -> Candidate {
        Candidate {
            physical: vk::PhysicalDevice::null(),
            description: Description {
                name: name.to_owned(),
                kind,
                vendor: Vendor::Amd,
                vulkan: Version::new(1, 4, 0),
                driver: String::new(),
            },
            capabilities: Capabilities {
                version: Version::new(1, 4, 0),
                extensions: EXTENSIONS.into_iter().map(Into::into).collect(),
                features,
                has_a_main_queue: true,
                adds_up_over_subgroups: true,
            },
            lowering: Lowering::NOTHING,
            families: Some(Families {
                frames: 0,
                loads: None,
                films: None,
            }),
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
            .map(|kind| candidate("a device", kind, Features::required()))
            .collect();

        assert_eq!(
            chosen(candidates).expect("a device").description.kind,
            Kind::Discrete
        );
    }

    #[test]
    fn a_software_device_is_chosen_only_when_nothing_else_will_do() {
        let both = vec![
            candidate("software", Kind::Software, Features::required()),
            candidate("integrated", Kind::Integrated, Features::required()),
        ];
        let alone = vec![candidate("software", Kind::Software, Features::required())];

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
            candidate("first", Kind::Discrete, Features::required()),
            candidate("second", Kind::Discrete, Features::required()),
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
                Features::required().without(Feature::RayTracingPipeline),
            ),
            candidate("integrated", Kind::Integrated, Features::required()),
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
                Features::required().without(Feature::AccelerationStructure),
            ),
            Candidate {
                capabilities: Capabilities {
                    extensions: BTreeSet::new(),
                    ..candidate("no extensions", Kind::Integrated, Features::required())
                        .capabilities
                },
                ..candidate("no extensions", Kind::Integrated, Features::required())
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
