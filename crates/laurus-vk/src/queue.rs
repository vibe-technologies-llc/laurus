use std::sync::Arc;

use ash::vk;
use parking_lot::Mutex;

use crate::error::{Op, Result};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lane {
    #[default]
    Frames,
    Loads,
    Films,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Submission {
    pub lane: Lane,
    pub number: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reached {
    pub frames: u64,
    pub loads: u64,
    pub films: u64,
}

impl Reached {
    pub const EVERYTHING: Self = Self {
        frames: u64::MAX,
        loads: u64::MAX,
        films: u64::MAX,
    };

    pub const fn includes(self, other: Self) -> bool {
        self.frames >= other.frames && self.loads >= other.loads && self.films >= other.films
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Families {
    pub frames: u32,
    pub loads: Option<u32>,
    pub films: Option<u32>,
}

impl Families {
    pub fn beside(frames: u32, offered: &[vk::QueueFamilyProperties]) -> Self {
        let loads = (0..)
            .zip(offered)
            .find(|(index, family)| {
                *index != frames
                    && family.queue_count > 0
                    && family
                        .queue_flags
                        .contains(vk::QueueFlags::COMPUTE | vk::QueueFlags::SPARSE_BINDING)
                    && !family.queue_flags.contains(vk::QueueFlags::GRAPHICS)
            })
            .map(|(index, _)| index);

        Self {
            frames,
            loads,
            films: None,
        }
    }

    pub fn drawn_and_loaded(self) -> Vec<u32> {
        [self.frames].into_iter().chain(self.loads).collect()
    }
}

struct Submitted {
    raw: vk::Queue,
    number: u64,
    loads_waited_for: u64,
    bound_by: Option<u64>,
}

pub struct Queue {
    family: u32,
    landed: vk::Semaphore,
    submitted: Mutex<Submitted>,
}

impl Queue {
    pub fn of(device: &ash::Device, family: u32) -> Result<Arc<Self>> {
        let mut counting =
            vk::SemaphoreTypeCreateInfo::default().semaphore_type(vk::SemaphoreType::TIMELINE);

        let asked = vk::SemaphoreCreateInfo::default().push_next(&mut counting);
        let landed = unsafe { device.create_semaphore(&asked, None) }
            .map_err(Op::CreatingASemaphore.failed())?;

        Ok(Arc::new(Self {
            family,
            landed,
            submitted: Mutex::new(Submitted {
                raw: unsafe { device.get_device_queue(family, 0) },
                number: 0,
                loads_waited_for: 0,
                bound_by: None,
            }),
        }))
    }

    pub const fn family(&self) -> u32 {
        self.family
    }

    pub fn while_held<T>(&self, work: impl FnOnce(vk::Queue) -> T) -> T {
        work(self.submitted.lock().raw)
    }

    pub fn submitted(&self) -> u64 {
        self.submitted.lock().number
    }

    pub fn landed(&self, device: &ash::Device) -> u64 {
        unsafe { device.get_semaphore_counter_value(self.landed) }.unwrap_or(0)
    }

    pub fn reaching(&self, number: u64) -> vk::SemaphoreSubmitInfo<'static> {
        vk::SemaphoreSubmitInfo::default()
            .semaphore(self.landed)
            .value(number)
            .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
    }

    pub fn submit(
        &self,
        device: &ash::Device,
        commands: vk::CommandBuffer,
        waited_for: &[vk::SemaphoreSubmitInfo<'_>],
        signalled: &[vk::SemaphoreSubmitInfo<'_>],
        loads: Option<&Self>,
    ) -> Result<u64> {
        let newest_load = loads.map(|loads| (loads, loads.landed(device)));

        let mut submitted = self.submitted.lock();

        let number = submitted.number + 1;
        let unseen = newest_load.filter(|(_, landed)| *landed > submitted.loads_waited_for);
        let waited_for: Vec<_> = waited_for
            .iter()
            .copied()
            .chain(unseen.map(|(loads, landed)| loads.reaching(landed)))
            .chain(submitted.bound_by.map(|number| self.reaching(number)))
            .collect();
        let signalled: Vec<_> = signalled
            .iter()
            .copied()
            .chain([self.reaching(number)])
            .collect();
        let run = [vk::CommandBufferSubmitInfo::default().command_buffer(commands)];

        let asked = [vk::SubmitInfo2::default()
            .wait_semaphore_infos(&waited_for)
            .command_buffer_infos(&run)
            .signal_semaphore_infos(&signalled)];

        unsafe { device.queue_submit2(submitted.raw, &asked, vk::Fence::null()) }
            .map_err(Op::Submitting.failed())?;
        submitted.number = number;
        submitted.bound_by = None;

        if let Some((_, landed)) = unseen {
            submitted.loads_waited_for = landed;
        }

        Ok(number)
    }

    pub fn bind(
        &self,
        device: &ash::Device,
        buffer: vk::Buffer,
        bound: &[vk::SparseMemoryBind],
    ) -> Result<u64> {
        let mut submitted = self.submitted.lock();

        let timeline = [self.landed];
        let before = [submitted.number];
        let after = [submitted.number + 1];

        let mut counting = vk::TimelineSemaphoreSubmitInfo::default()
            .wait_semaphore_values(&before)
            .signal_semaphore_values(&after);
        let of_the_buffer = [vk::SparseBufferMemoryBindInfo::default()
            .buffer(buffer)
            .binds(bound)];

        let asked = [vk::BindSparseInfo::default()
            .push_next(&mut counting)
            .wait_semaphores(&timeline)
            .buffer_binds(&of_the_buffer)
            .signal_semaphores(&timeline)];

        unsafe { device.queue_bind_sparse(submitted.raw, &asked, vk::Fence::null()) }
            .map_err(Op::BindingMemory.failed())?;

        submitted.number = after[0];
        submitted.bound_by = Some(after[0]);

        Ok(after[0])
    }

    pub fn wait_for(&self, device: &ash::Device, number: u64) -> Result<()> {
        let semaphores = [self.landed];
        let values = [number];

        let waited_for = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);

        unsafe { device.wait_semaphores(&waited_for, u64::MAX) }
            .map_err(Op::WaitingForAFrame.failed())
    }

    pub fn destroy(&self, device: &ash::Device) {
        unsafe { device.destroy_semaphore(self.landed, None) };
    }
}

#[cfg(test)]
mod tests {
    use ash::vk::{QueueFamilyProperties, QueueFlags};

    use super::{Families, Reached};

    fn family(queue_flags: QueueFlags) -> QueueFamilyProperties {
        QueueFamilyProperties {
            queue_flags,
            queue_count: 1,
            ..QueueFamilyProperties::default()
        }
    }

    #[test]
    fn loads_go_to_a_family_that_computes_and_does_not_draw() {
        let everything = QueueFlags::GRAPHICS | QueueFlags::COMPUTE | QueueFlags::TRANSFER;
        let computes = QueueFlags::COMPUTE | QueueFlags::SPARSE_BINDING;

        let offered = [
            family(everything),
            family(QueueFlags::COMPUTE | QueueFlags::TRANSFER),
            family(computes),
        ];
        let alone = [family(everything), family(everything)];

        assert_eq!(Families::beside(0, &offered).drawn_and_loaded(), [0, 2]);
        assert_eq!(Families::beside(0, &alone).drawn_and_loaded(), [0]);
    }

    #[test]
    fn what_is_let_go_waits_for_every_lane() {
        let reached = |frames, loads, films| Reached {
            frames,
            loads,
            films,
        };

        assert!(reached(3, 2, 1).includes(reached(3, 2, 1)));
        assert!(!reached(4, 1, 1).includes(reached(3, 2, 1)));
        assert!(!reached(2, 9, 1).includes(reached(3, 2, 1)));
        assert!(!reached(4, 9, 0).includes(reached(3, 2, 1)));
        assert!(Reached::EVERYTHING.includes(reached(3, 2, 1)));
    }
}
