use std::{
    collections::BTreeSet,
    ffi::{CStr, CString, c_void},
    mem, ptr,
    time::Duration,
};

use ash::{khr, nv, vk};

use crate::{
    error::{Op, Result},
    require::{
        ANTI_LAG, EXTENSIONS_TO_WAIT_FOR_PRESENTS, EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND, Feature,
        Features, REFLEX,
    },
    swapchain::Presents,
};

const MADE_WITH_IDS_SECOND: u32 = 0x40;
const MADE_TO_BE_WAITED_FOR_BY_THE_SECOND: u32 = 0x80;
pub(crate) const MADE_TO_BE_WAITED_FOR_SECOND: vk::SwapchainCreateFlagsKHR =
    vk::SwapchainCreateFlagsKHR::from_raw(
        MADE_WITH_IDS_SECOND | MADE_TO_BE_WAITED_FOR_BY_THE_SECOND,
    );

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentWait {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marks {
    AntiLag,
    Reflex,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lowering {
    pub waits: Option<PresentWait>,
    pub marks: Option<Marks>,
}

impl Lowering {
    pub const NOTHING: Self = Self {
        waits: None,
        marks: None,
    };

    pub fn offered(
        extensions: &BTreeSet<CString>,
        features: Features,
        surfaces_tell_more: bool,
    ) -> Self {
        let has = |names: &[&CStr], wanted: &[Feature]| {
            names.iter().all(|name| extensions.contains(*name))
                && wanted.iter().all(|feature| features.has(*feature))
        };

        let second = surfaces_tell_more
            && has(
                &EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND,
                &Feature::TO_WAIT_FOR_PRESENTS_SECOND,
            );
        let first = has(
            &EXTENSIONS_TO_WAIT_FOR_PRESENTS,
            &Feature::TO_WAIT_FOR_PRESENTS,
        );

        let waits = if second {
            Some(PresentWait::Second)
        } else {
            first.then_some(PresentWait::First)
        };

        let marks = if waits.is_some() && has(&[REFLEX], &[]) {
            Some(Marks::Reflex)
        } else {
            has(&[ANTI_LAG], &[Feature::AntiLag]).then_some(Marks::AntiLag)
        };

        Self { waits, marks }
    }

    pub fn extensions(self) -> impl Iterator<Item = &'static CStr> {
        let waits = match self.waits {
            Some(PresentWait::First) => &EXTENSIONS_TO_WAIT_FOR_PRESENTS[..],
            Some(PresentWait::Second) => &EXTENSIONS_TO_WAIT_FOR_PRESENTS_SECOND[..],
            None => &[],
        };
        let marks = match self.marks {
            Some(Marks::AntiLag) => Some(ANTI_LAG),
            Some(Marks::Reflex) => Some(REFLEX),
            None => None,
        };

        waits.iter().copied().chain(marks)
    }

    pub fn features(self) -> Features {
        let waits = match self.waits {
            Some(PresentWait::First) => &Feature::TO_WAIT_FOR_PRESENTS[..],
            Some(PresentWait::Second) => &Feature::TO_WAIT_FOR_PRESENTS_SECOND[..],
            None => &[],
        };
        let marks = (self.marks == Some(Marks::AntiLag)).then_some(Feature::AntiLag);

        waits.iter().copied().chain(marks).collect()
    }

    pub const fn is_nothing(self) -> bool {
        self.waits.is_none() && self.marks.is_none()
    }

    pub(crate) const fn without_waits(self) -> Self {
        Self {
            waits: None,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AntiLagStage {
    Input,
    Present,
}

impl AntiLagStage {
    const fn raw(self) -> i32 {
        match self {
            Self::Input => 0,
            Self::Present => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    WaitFor {
        present: u64,
    },
    AntiLag {
        stage: AntiLagStage,
        frame: u64,
    },
    AntiLagOff,
    Sleep,
    SleepMode {
        is_low: bool,
    },
    Mark {
        marker: vk::LatencyMarkerNV,
        present: u64,
    },
}

#[derive(Debug)]
pub(crate) struct Latency {
    lowering: Lowering,
    presents: Presents,
    is_lowered: bool,
    presented: u64,
    first: u64,
    readied: Option<u64>,
}

impl Latency {
    pub(crate) const fn new() -> Self {
        Self {
            lowering: Lowering::NOTHING,
            presents: Presents::InTurn,
            is_lowered: false,
            presented: 0,
            first: 1,
            readied: None,
        }
    }

    pub(crate) const fn lowering(&self) -> Lowering {
        self.lowering
    }

    pub(crate) const fn next(&self) -> u64 {
        self.presented + 1
    }

    fn marks(&self) -> Option<Marks> {
        self.lowering.marks.filter(|_| self.is_lowered)
    }

    pub(crate) fn made_anew(&mut self, lowering: Lowering, presents: Presents) -> Vec<Step> {
        self.lowering = lowering;
        self.presents = presents;
        self.first = self.next();

        match lowering.marks {
            Some(Marks::Reflex) => vec![Step::SleepMode {
                is_low: self.is_lowered,
            }],
            Some(Marks::AntiLag) | None => Vec::new(),
        }
    }

    pub(crate) fn turned(&mut self, is_lowered: bool) -> Vec<Step> {
        if is_lowered == self.is_lowered {
            return Vec::new();
        }

        self.is_lowered = is_lowered;

        match self.lowering.marks {
            Some(Marks::Reflex) => vec![Step::SleepMode { is_low: is_lowered }],
            Some(Marks::AntiLag) if !is_lowered => vec![Step::AntiLagOff],
            Some(Marks::AntiLag) | None => Vec::new(),
        }
    }

    pub(crate) fn before_input(&mut self, on_their_way: u32) -> Vec<Step> {
        let next = self.next();

        if !self.is_lowered || self.readied == Some(next) {
            return Vec::new();
        }

        self.readied = Some(next);

        let must_be_seen = next
            .checked_sub(u64::from(on_their_way))
            .filter(|present| {
                *present >= self.first
                    && self.lowering.waits.is_some()
                    && self.presents == Presents::InTurn
            })
            .map(|present| Step::WaitFor { present });
        let marks = match self.lowering.marks {
            Some(Marks::AntiLag) => vec![Step::AntiLag {
                stage: AntiLagStage::Input,
                frame: next,
            }],

            Some(Marks::Reflex) => vec![
                Step::Sleep,
                Step::Mark {
                    marker: vk::LatencyMarkerNV::SIMULATION_START,
                    present: next,
                },
                Step::Mark {
                    marker: vk::LatencyMarkerNV::INPUT_SAMPLE,
                    present: next,
                },
            ],

            None => Vec::new(),
        };

        must_be_seen.into_iter().chain(marks).collect()
    }

    pub(crate) fn before_submitting(&self) -> Vec<Step> {
        let present = self.next();

        match self.marks() {
            Some(Marks::Reflex) => vec![
                Step::Mark {
                    marker: vk::LatencyMarkerNV::SIMULATION_END,
                    present,
                },
                Step::Mark {
                    marker: vk::LatencyMarkerNV::RENDERSUBMIT_START,
                    present,
                },
            ],
            Some(Marks::AntiLag) | None => Vec::new(),
        }
    }

    pub(crate) fn before_presenting(&self) -> Vec<Step> {
        let present = self.next();

        match self.marks() {
            Some(Marks::Reflex) => vec![
                Step::Mark {
                    marker: vk::LatencyMarkerNV::RENDERSUBMIT_END,
                    present,
                },
                Step::Mark {
                    marker: vk::LatencyMarkerNV::PRESENT_START,
                    present,
                },
            ],
            Some(Marks::AntiLag) => vec![Step::AntiLag {
                stage: AntiLagStage::Present,
                frame: present,
            }],
            None => Vec::new(),
        }
    }

    pub(crate) fn presented(&mut self) -> Vec<Step> {
        let present = self.next();
        let marks = match self.marks() {
            Some(Marks::Reflex) => vec![Step::Mark {
                marker: vk::LatencyMarkerNV::PRESENT_END,
                present,
            }],
            Some(Marks::AntiLag) | None => Vec::new(),
        };

        self.presented = present;
        self.readied = None;

        marks
    }
}

#[repr(C)]
pub(crate) struct PresentIdsSecond {
    s_type: vk::StructureType,
    p_next: *const c_void,
    swapchain_count: u32,
    present_ids: *const u64,
}

impl PresentIdsSecond {
    const TAG: vk::StructureType = vk::StructureType::from_raw(1_000_479_001);

    pub(crate) const fn of(present: &u64) -> Self {
        Self {
            s_type: Self::TAG,
            p_next: ptr::null(),
            swapchain_count: 1,
            present_ids: present,
        }
    }
}

unsafe impl vk::ExtendsPresentInfoKHR for PresentIdsSecond {}

#[repr(C)]
struct PresentWaitSecondInfo {
    s_type: vk::StructureType,
    p_next: *const c_void,
    present_id: u64,
    timeout: u64,
}

impl PresentWaitSecondInfo {
    const TAG: vk::StructureType = vk::StructureType::from_raw(1_000_480_002);
}

#[repr(C)]
pub(crate) struct SurfaceTells<const TAG: i32> {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    supported: vk::Bool32,
}

impl<const TAG: i32> Default for SurfaceTells<TAG> {
    fn default() -> Self {
        Self {
            s_type: vk::StructureType::from_raw(TAG),
            p_next: ptr::null_mut(),
            supported: vk::FALSE,
        }
    }
}

impl<const TAG: i32> SurfaceTells<TAG> {
    pub(crate) fn is_supported(&self) -> bool {
        self.supported == vk::TRUE
    }
}

unsafe impl<const TAG: i32> vk::ExtendsSurfaceCapabilities2KHR for SurfaceTells<TAG> {}

pub(crate) type SurfaceTellsOfIdsSecond = SurfaceTells<1_000_479_000>;
pub(crate) type SurfaceTellsOfWaitsSecond = SurfaceTells<1_000_480_000>;

#[repr(C)]
struct AntiLagPresentation {
    s_type: vk::StructureType,
    p_next: *mut c_void,
    stage: i32,
    frame_index: u64,
}

impl AntiLagPresentation {
    const TAG: vk::StructureType = vk::StructureType::from_raw(1_000_476_002);
}

#[repr(C)]
struct AntiLagData {
    s_type: vk::StructureType,
    p_next: *const c_void,
    mode: i32,
    max_fps: u32,
    presentation: *const AntiLagPresentation,
}

impl AntiLagData {
    const TAG: vk::StructureType = vk::StructureType::from_raw(1_000_476_001);
}

const ANTI_LAG_ON: i32 = 1;
const ANTI_LAG_OFF: i32 = 2;
const NO_LIMIT_OF_FRAMES: u32 = 0;

type WaitForPresentSecond = unsafe extern "system" fn(
    vk::Device,
    vk::SwapchainKHR,
    *const PresentWaitSecondInfo,
) -> vk::Result;
type AntiLagUpdate = unsafe extern "system" fn(vk::Device, *const AntiLagData);

enum Waiter {
    First(khr::present_wait::Device),
    Second(vk::Device, WaitForPresentSecond),
}

pub(crate) struct LatencyCalls {
    waits: Option<Waiter>,
    anti_lag: Option<(vk::Device, AntiLagUpdate)>,
    reflex: Option<nv::low_latency2::Device>,
}

impl LatencyCalls {
    pub(crate) fn of(instance: &ash::Instance, device: &ash::Device, lowering: Lowering) -> Self {
        let call =
            |name: &CStr| unsafe { instance.get_device_proc_addr(device.handle(), name.as_ptr()) };

        let waits = match lowering.waits {
            Some(PresentWait::First) => Some(Waiter::First(khr::present_wait::Device::new(
                instance, device,
            ))),

            Some(PresentWait::Second) => call(c"vkWaitForPresent2KHR").map(|found| {
                Waiter::Second(device.handle(), unsafe {
                    mem::transmute::<unsafe extern "system" fn(), WaitForPresentSecond>(found)
                })
            }),

            None => None,
        };
        let anti_lag = (lowering.marks == Some(Marks::AntiLag))
            .then(|| call(c"vkAntiLagUpdateAMD"))
            .flatten()
            .map(|found| {
                (device.handle(), unsafe {
                    mem::transmute::<unsafe extern "system" fn(), AntiLagUpdate>(found)
                })
            });
        let reflex = (lowering.marks == Some(Marks::Reflex))
            .then(|| nv::low_latency2::Device::new(instance, device));

        Self {
            waits,
            anti_lag,
            reflex,
        }
    }

    pub(crate) fn wait_for(
        &self,
        swapchain: vk::SwapchainKHR,
        present: u64,
        longest: Duration,
    ) -> Result<()> {
        let timeout = u64::try_from(longest.as_nanos()).unwrap_or(u64::MAX);

        let waited = match &self.waits {
            Some(Waiter::First(calls)) => unsafe {
                calls.wait_for_present(swapchain, present, timeout)
            },

            Some(Waiter::Second(device, wait)) => {
                let info = PresentWaitSecondInfo {
                    s_type: PresentWaitSecondInfo::TAG,
                    p_next: ptr::null(),
                    present_id: present,
                    timeout,
                };

                unsafe { wait(*device, swapchain, &info) }.result()
            }

            None => return Ok(()),
        };

        match waited {
            Ok(())
            | Err(
                vk::Result::SUBOPTIMAL_KHR
                | vk::Result::TIMEOUT
                | vk::Result::ERROR_OUT_OF_DATE_KHR,
            ) => Ok(()),
            Err(source) => Err(Op::WaitingForAPresent.failed()(source)),
        }
    }

    pub(crate) fn anti_lag(&self, stage: Option<(AntiLagStage, u64)>) {
        let Some((device, update)) = self.anti_lag else {
            return;
        };

        let presentation = stage.map(|(stage, frame)| AntiLagPresentation {
            s_type: AntiLagPresentation::TAG,
            p_next: ptr::null_mut(),
            stage: stage.raw(),
            frame_index: frame,
        });
        let data = AntiLagData {
            s_type: AntiLagData::TAG,
            p_next: ptr::null(),
            mode: if stage.is_some() {
                ANTI_LAG_ON
            } else {
                ANTI_LAG_OFF
            },
            max_fps: NO_LIMIT_OF_FRAMES,
            presentation: presentation.as_ref().map_or(ptr::null(), ptr::from_ref),
        };

        unsafe { update(device, &data) };
    }

    pub(crate) fn sleep_mode(&self, swapchain: vk::SwapchainKHR, is_low: bool) -> Result<()> {
        let Some(reflex) = &self.reflex else {
            return Ok(());
        };

        let mode = vk::LatencySleepModeInfoNV::default()
            .low_latency_mode(is_low)
            .low_latency_boost(false)
            .minimum_interval_us(0);

        unsafe { reflex.set_latency_sleep_mode(swapchain, Some(&mode)) }
            .map_err(Op::SettingTheLatencyMode.failed())
    }

    pub(crate) fn sleep(
        &self,
        swapchain: vk::SwapchainKHR,
        semaphore: vk::Semaphore,
        value: u64,
    ) -> Result<bool> {
        let Some(reflex) = &self.reflex else {
            return Ok(false);
        };

        let asked = vk::LatencySleepInfoNV::default()
            .signal_semaphore(semaphore)
            .value(value);

        unsafe { reflex.latency_sleep(swapchain, &asked) }
            .map_err(Op::SleepingBeforeInput.failed())?;

        Ok(true)
    }

    pub(crate) fn mark(
        &self,
        swapchain: vk::SwapchainKHR,
        marker: vk::LatencyMarkerNV,
        present: u64,
    ) {
        let Some(reflex) = &self.reflex else {
            return;
        };

        let marked = vk::SetLatencyMarkerInfoNV::default()
            .present_id(present)
            .marker(marker);

        unsafe { reflex.set_latency_marker(swapchain, &marked) };
    }
}

#[cfg(test)]
mod tests;
