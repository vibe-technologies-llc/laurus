use std::{
    collections::BTreeSet,
    ffi::{CStr, CString},
    time::{Duration, Instant},
};

use ash::{ext, khr, vk};

use crate::{instance, require::EXTENSIONS_THAT_TELL_THE_TIME};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticked {
    pub ticks: u64,
    pub at: Instant,
}

impl Ticked {
    pub fn when(self, ticks: u64, nanos_a_tick: f64) -> Option<Instant> {
        let since = self.ticks.checked_sub(ticks)?;

        self.at
            .checked_sub(Duration::from_nanos((since as f64 * nanos_a_tick) as u64))
    }
}

pub enum Timepiece {
    Khronos(khr::calibrated_timestamps::Device),
    Shared(ext::calibrated_timestamps::Device),
}

pub fn extension_that_tells_the_time(offered: &BTreeSet<CString>) -> Option<&'static CStr> {
    EXTENSIONS_THAT_TELL_THE_TIME
        .into_iter()
        .find(|extension| offered.contains(*extension))
}

fn domains_told(
    instance: &instance::Shared,
    physical: vk::PhysicalDevice,
    through: &CStr,
) -> Vec<vk::TimeDomainKHR> {
    let (loader, raw) = (instance.loader(), instance.raw());

    let told = unsafe {
        if through == khr::calibrated_timestamps::NAME {
            khr::calibrated_timestamps::Instance::new(loader, raw)
                .get_physical_device_calibrateable_time_domains(physical)
        } else {
            ext::calibrated_timestamps::Instance::new(loader, raw)
                .get_physical_device_calibrateable_time_domains(physical)
        }
    };

    told.unwrap_or_default()
}

impl Timepiece {
    pub fn of(
        instance: &instance::Shared,
        physical: vk::PhysicalDevice,
        device: &ash::Device,
        through: &CStr,
    ) -> Option<Self> {
        domains_told(instance, physical, through)
            .contains(&vk::TimeDomainKHR::DEVICE)
            .then(|| {
                if through == khr::calibrated_timestamps::NAME {
                    Self::Khronos(khr::calibrated_timestamps::Device::new(
                        instance.raw(),
                        device,
                    ))
                } else {
                    Self::Shared(ext::calibrated_timestamps::Device::new(
                        instance.raw(),
                        device,
                    ))
                }
            })
    }

    pub fn ticks(&self) -> Option<Ticked> {
        let asked =
            [vk::CalibratedTimestampInfoKHR::default().time_domain(vk::TimeDomainKHR::DEVICE)];

        let before = Instant::now();
        let told = unsafe {
            match self {
                Self::Khronos(calls) => calls.get_calibrated_timestamps(&asked),
                Self::Shared(calls) => calls.get_calibrated_timestamps(&asked),
            }
        };
        let around = before.elapsed();

        let (ticks, _) = told.ok()?;

        Some(Ticked {
            ticks: *ticks.first()?,
            at: before + around / 2,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Ticked, extension_that_tells_the_time};
    use crate::require::EXTENSIONS_THAT_TELL_THE_TIME;

    #[test]
    fn what_the_device_marked_is_as_long_ago_as_its_ticks_say() {
        let at = Instant::now();
        let now = Ticked { ticks: 5_000, at };

        assert_eq!(now.when(4_000, 10.0), Some(at - Duration::from_micros(10)));
        assert_eq!(now.when(5_000, 10.0), Some(at));
        assert_eq!(now.when(5_001, 10.0), None);
    }

    #[test]
    fn the_time_is_asked_through_whichever_extension_is_offered_and_through_none_otherwise() {
        let [khronos, shared] = EXTENSIONS_THAT_TELL_THE_TIME;
        let offered = |names: &[&std::ffi::CStr]| names.iter().map(|name| (*name).into()).collect();

        assert_eq!(
            extension_that_tells_the_time(&offered(&[khronos, shared])),
            Some(khronos)
        );
        assert_eq!(
            extension_that_tells_the_time(&offered(&[shared])),
            Some(shared)
        );
        assert_eq!(extension_that_tells_the_time(&offered(&[])), None);
    }
}
