use std::{
    cell::Cell,
    collections::BTreeSet,
    ffi::{CStr, CString, c_void},
    sync::Arc,
};

use ash::{
    ext::{debug_utils, swapchain_colorspace},
    khr, vk,
};
use parking_lot::Mutex;

use crate::{
    error::{Error, Op, Result},
    require::BASELINE,
    version::Version,
};

const VALIDATION_LAYER: &CStr = c"VK_LAYER_KHRONOS_validation";
#[cfg(target_os = "linux")]
const WINDOW_SURFACES: &CStr = khr::wayland_surface::NAME;
#[cfg(target_os = "windows")]
const WINDOW_SURFACES: &CStr = khr::win32_surface::NAME;
const ENGINE: &CStr = c"laurus";
const BEFORE_VERSIONS_COULD_BE_ASKED: Version = Version::new(1, 0, 0);
const COMPLAINTS_KEPT: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validation {
    Off,
    WhereInstalled,
    Required,
    RequiredOfShadersToo,
}

impl Validation {
    const fn left_out(self) -> &'static [vk::ValidationFeatureDisableEXT] {
        match self {
            Self::RequiredOfShadersToo => &[],

            Self::Off | Self::WhereInstalled | Self::Required => {
                &[vk::ValidationFeatureDisableEXT::SHADERS]
            }
        }
    }

    pub const fn of_this_build() -> Self {
        if cfg!(debug_assertions) {
            Self::WhereInstalled
        } else {
            Self::Off
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Complaint {
    pub id: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Complaints {
    pub heard: u64,
    pub kept: Vec<Complaint>,
}

const FAULTS_WITHIN_THE_UPSCALER: [&str; 8] = [
    "VUID-RuntimeSpirv-OpTypeCooperativeMatrixKHR-10770",
    "VUID-VkShaderModuleCreateInfo-pCode-08737",
    "VUID-VkShaderModuleCreateInfo-pCode-08740",
    "VUID-VkShaderModuleCreateInfo-pCode-08742",
    "VUID-StandaloneSpirv-OpTypeImage-04656",
    "VUID-StandaloneSpirv-OpTypeImage-06924",
    "VUID-vkCmdDispatch-OpImageWrite-08795",
    "Undefined-Value-StorageImage-FormatMismatch-ImageView",
];

thread_local! {
    static IS_WITHIN_THE_UPSCALER: Cell<bool> = const { Cell::new(false) };
}

#[must_use]
pub struct Within {
    before: bool,
}

impl Drop for Within {
    fn drop(&mut self) {
        IS_WITHIN_THE_UPSCALER.set(self.before);
    }
}

pub fn within_the_upscaler() -> Within {
    Within {
        before: IS_WITHIN_THE_UPSCALER.replace(true),
    }
}

fn is_a_fault_of_the_upscalers_own(id: &str) -> bool {
    IS_WITHIN_THE_UPSCALER.get() && FAULTS_WITHIN_THE_UPSCALER.contains(&id)
}

#[derive(Default)]
struct Hearing {
    complaints: Mutex<Complaints>,
}

impl Hearing {
    fn keep(&self, complaint: Complaint) {
        let mut complaints = self.complaints.lock();

        complaints.heard += 1;

        if complaints.kept.len() < COMPLAINTS_KEPT {
            complaints.kept.push(complaint);
        }
    }

    fn told_to(&self) -> vk::DebugUtilsMessengerCreateInfoEXT<'_> {
        vk::DebugUtilsMessengerCreateInfoEXT::default()
            .message_severity(
                vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                    | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
            )
            .message_type(
                vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                    | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                    | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
            )
            .pfn_user_callback(Some(heard))
            .user_data(std::ptr::from_ref(self).cast_mut().cast())
    }
}

unsafe extern "system" fn heard(
    severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _: vk::DebugUtilsMessageTypeFlagsEXT,
    said: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    hearing: *mut c_void,
) -> vk::Bool32 {
    let said = unsafe { said.as_ref() };
    let hearing = unsafe { hearing.cast::<Hearing>().as_ref() };

    let (Some(said), Some(hearing)) = (said, hearing) else {
        return vk::FALSE;
    };

    let id = unsafe { said.message_id_name_as_c_str() }
        .map_or_else(String::new, |id| id.to_string_lossy().into_owned());
    let message = unsafe { said.message_as_c_str() }.map_or_else(String::new, |message| {
        message.to_string_lossy().into_owned()
    });

    if is_a_fault_of_the_upscalers_own(&id) {
        tracing::debug!(id, message, "vulkan validation, within AMD's signed code");
    } else if severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        tracing::error!(id, message, "vulkan validation");
        hearing.keep(Complaint { id, message });
    } else {
        tracing::warn!(id, message, "vulkan validation");
    }

    vk::FALSE
}

struct Listener {
    calls: debug_utils::Instance,
    messenger: vk::DebugUtilsMessengerEXT,
    hearing: Box<Hearing>,
}

pub(crate) struct Shared {
    raw: ash::Instance,
    listener: Option<Listener>,
    makes_surfaces_of_windows: bool,
    surfaces_tell_more: Option<khr::get_surface_capabilities2::Instance>,
    loader: ash::Entry,
}

impl Shared {
    pub(crate) const fn raw(&self) -> &ash::Instance {
        &self.raw
    }

    pub(crate) const fn loader(&self) -> &ash::Entry {
        &self.loader
    }

    pub(crate) const fn makes_surfaces_of_windows(&self) -> bool {
        self.makes_surfaces_of_windows
    }

    pub(crate) const fn surfaces_tell_more(
        &self,
    ) -> Option<&khr::get_surface_capabilities2::Instance> {
        self.surfaces_tell_more.as_ref()
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        if let Some(listener) = &self.listener {
            unsafe {
                listener
                    .calls
                    .destroy_debug_utils_messenger(listener.messenger, None);
            }
        }

        unsafe { self.raw.destroy_instance(None) };
    }
}

#[derive(Clone)]
pub struct Instance {
    shared: Arc<Shared>,
}

impl Instance {
    pub fn new(application: &CStr, validation: Validation) -> Result<Self> {
        let loader = unsafe { ash::Entry::load() }.map_err(|source| Error::LoaderMissing {
            source: Box::new(source),
        })?;
        let found = unsafe { loader.try_enumerate_instance_version() }
            .map_err(Op::ReadingTheLoaderVersion.failed())?
            .map_or(BEFORE_VERSIONS_COULD_BE_ASKED, Version::unpacked);

        if found < BASELINE {
            return Err(Error::LoaderTooOld {
                found,
                needed: BASELINE,
            });
        }

        let validating = match validation {
            Validation::Off => false,

            Validation::WhereInstalled => {
                validation_is_installed(&loader)? || {
                    tracing::warn!(
                        "the Vulkan validation layer is not installed, so nothing is validated"
                    );
                    false
                }
            }

            Validation::Required | Validation::RequiredOfShadersToo => {
                validation_is_installed(&loader)? || return Err(Error::ValidationMissing)
            }
        };
        let hearing = validating.then(Box::<Hearing>::default);

        let described = vk::ApplicationInfo::default()
            .application_name(application)
            .engine_name(ENGINE)
            .api_version(BASELINE.packed());
        let offered = extensions_offered(&loader)?;
        let makes_surfaces_of_windows = offered.contains(WINDOW_SURFACES);
        let names_colour_spaces = offered.contains(swapchain_colorspace::NAME);
        let surfaces_tell_more = offered.contains(khr::get_surface_capabilities2::NAME);

        if !offered.contains(khr::surface::NAME) {
            return Err(Error::InstanceExtensionMissing {
                name: khr::surface::NAME,
            });
        }

        let layers = [VALIDATION_LAYER.as_ptr()];
        let checks = [vk::ValidationFeatureEnableEXT::SYNCHRONIZATION_VALIDATION];
        let extensions: Vec<_> = [
            Some(khr::surface::NAME),
            makes_surfaces_of_windows.then_some(WINDOW_SURFACES),
            names_colour_spaces.then_some(swapchain_colorspace::NAME),
            surfaces_tell_more.then_some(khr::get_surface_capabilities2::NAME),
            validating.then_some(debug_utils::NAME),
            validating.then_some(ash::ext::validation_features::NAME),
        ]
        .into_iter()
        .flatten()
        .map(CStr::as_ptr)
        .collect();

        let mut checked = vk::ValidationFeaturesEXT::default()
            .enabled_validation_features(&checks)
            .disabled_validation_features(validation.left_out());
        let mut heard_from_the_start = hearing.as_deref().map(Hearing::told_to);
        let mut asked = vk::InstanceCreateInfo::default()
            .application_info(&described)
            .enabled_extension_names(&extensions);

        if let Some(heard_from_the_start) = &mut heard_from_the_start {
            asked = asked
                .enabled_layer_names(&layers)
                .push_next(&mut checked)
                .push_next(heard_from_the_start);
        }

        let raw = unsafe { loader.create_instance(&asked, None) }
            .map_err(Op::CreatingTheInstance.failed())?;
        let surfaces_tell_more = surfaces_tell_more
            .then(|| khr::get_surface_capabilities2::Instance::new(&loader, &raw));

        let mut shared = Shared {
            raw,
            listener: None,
            makes_surfaces_of_windows,
            surfaces_tell_more,
            loader,
        };

        if let Some(hearing) = hearing {
            let calls = debug_utils::Instance::new(&shared.loader, &shared.raw);
            let messenger = unsafe { calls.create_debug_utils_messenger(&hearing.told_to(), None) }
                .map_err(Op::ListeningForValidation.failed())?;

            shared.listener = Some(Listener {
                calls,
                messenger,
                hearing,
            });
        }

        Ok(Self {
            shared: Arc::new(shared),
        })
    }

    pub fn is_validating(&self) -> bool {
        self.shared.listener.is_some()
    }

    pub fn complaints(&self) -> Complaints {
        self.shared
            .listener
            .as_ref()
            .map_or_else(Complaints::default, |listener| {
                listener.hearing.complaints.lock().clone()
            })
    }

    pub(crate) fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }
}

fn extensions_offered(loader: &ash::Entry) -> Result<BTreeSet<CString>> {
    let extensions = unsafe { loader.enumerate_instance_extension_properties(None) }
        .map_err(Op::ListingInstanceExtensions.failed())?;

    Ok(extensions
        .iter()
        .filter_map(|extension| extension.extension_name_as_c_str().ok())
        .map(Into::into)
        .collect())
}

fn validation_is_installed(loader: &ash::Entry) -> Result<bool> {
    let layers = unsafe { loader.enumerate_instance_layer_properties() }
        .map_err(Op::ListingLayers.failed())?;

    Ok(layers
        .iter()
        .any(|layer| layer.layer_name_as_c_str() == Ok(VALIDATION_LAYER)))
}

#[cfg(test)]
mod tests {
    use ash::vk;

    use super::{
        COMPLAINTS_KEPT, Complaint, FAULTS_WITHIN_THE_UPSCALER, Instance, Validation,
        is_a_fault_of_the_upscalers_own, within_the_upscaler,
    };

    const GPU: &str = "LAURUS_GPU";
    const SKIPPED: &str = "skip";

    fn validated() -> Option<Instance> {
        (std::env::var(GPU).as_deref() != Ok(SKIPPED)).then(|| {
            Instance::new(c"laurus-vk tests", Validation::RequiredOfShadersToo)
                .expect("a validated instance")
        })
    }

    fn complain(instance: &Instance, severity: vk::DebugUtilsMessageSeverityFlagsEXT) {
        let listener = instance.shared.listener.as_ref().expect("a listener");
        let said = vk::DebugUtilsMessengerCallbackDataEXT::default()
            .message_id_name(c"laurus-said-on-purpose")
            .message(c"a complaint made by a test");

        unsafe {
            listener.calls.submit_debug_utils_message(
                severity,
                vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION,
                &said,
            );
        }
    }

    #[test]
    fn a_fresh_instance_has_heard_no_complaint() {
        let Some(instance) = validated() else {
            return;
        };

        assert!(instance.is_validating());
        assert_eq!(
            instance.complaints().heard,
            0,
            "{:?}",
            instance.complaints()
        );
    }

    #[test]
    fn an_error_from_validation_is_heard_and_kept() {
        let Some(instance) = validated() else {
            return;
        };

        complain(&instance, vk::DebugUtilsMessageSeverityFlagsEXT::ERROR);

        let complaints = instance.complaints();

        assert_eq!(complaints.heard, 1);
        assert_eq!(
            complaints.kept,
            [Complaint {
                id: "laurus-said-on-purpose".to_owned(),
                message: "a complaint made by a test".to_owned(),
            }]
        );
    }

    #[test]
    fn a_warning_is_not_counted_as_a_complaint() {
        let Some(instance) = validated() else {
            return;
        };

        complain(&instance, vk::DebugUtilsMessageSeverityFlagsEXT::WARNING);

        assert_eq!(instance.complaints().heard, 0);
    }

    #[test]
    fn only_what_is_known_of_the_upscaler_and_said_within_it_goes_unheard() {
        let Some(instance) = validated() else {
            return;
        };

        let [known, ..] = FAULTS_WITHIN_THE_UPSCALER;

        assert!(!is_a_fault_of_the_upscalers_own(known));

        let within = within_the_upscaler();

        assert!(is_a_fault_of_the_upscalers_own(known));

        complain(&instance, vk::DebugUtilsMessageSeverityFlagsEXT::ERROR);

        assert_eq!(instance.complaints().heard, 1);

        drop(within);

        assert!(!is_a_fault_of_the_upscalers_own(known));
    }

    #[test]
    fn complaints_past_what_is_kept_are_still_counted() {
        let Some(instance) = validated() else {
            return;
        };

        for _ in 0..COMPLAINTS_KEPT + 5 {
            complain(&instance, vk::DebugUtilsMessageSeverityFlagsEXT::ERROR);
        }

        let complaints = instance.complaints();

        assert_eq!(complaints.heard, COMPLAINTS_KEPT as u64 + 5);
        assert_eq!(complaints.kept.len(), COMPLAINTS_KEPT);
    }

    #[test]
    fn an_instance_without_validation_listens_to_nothing() {
        if std::env::var(GPU).as_deref() == Ok(SKIPPED) {
            return;
        }

        let instance = Instance::new(c"laurus-vk tests", Validation::Off).expect("an instance");

        assert!(!instance.is_validating());
        assert_eq!(instance.complaints().heard, 0);
    }
}
