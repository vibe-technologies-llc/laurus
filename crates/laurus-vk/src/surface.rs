use std::{any::Any, sync::Arc};

use ash::{khr, vk};

use crate::{
    error::{Op, Result},
    instance::{self, Instance},
    latency::{SurfaceTellsOfIdsSecond, SurfaceTellsOfWaitsSecond},
};

#[cfg(target_os = "linux")]
mod wayland {
    use std::any::Any;

    use ash::{khr, vk};
    use wayland_client::{Proxy, backend::Backend, protocol::wl_surface::WlSurface};

    use crate::{
        error::{Error, Op, Result},
        instance,
    };

    pub struct Held {
        _surface: WlSurface,
        _connection: Backend,
    }

    pub fn made_of(
        window: &dyn Any,
        instance: &instance::Shared,
    ) -> Result<(vk::SurfaceKHR, Held)> {
        let surface = window
            .downcast_ref::<WlSurface>()
            .ok_or(Error::WindowNotKnown)?;
        let connection = surface.backend().upgrade().ok_or(Error::WindowGone)?;

        let display = connection.display_ptr();
        let proxy = surface.id().as_ptr();

        if display.is_null() || proxy.is_null() {
            return Err(Error::WindowGone);
        }

        if !instance.makes_surfaces_of_windows() {
            return Err(Error::InstanceExtensionMissing {
                name: khr::wayland_surface::NAME,
            });
        }

        let asked = vk::WaylandSurfaceCreateInfoKHR::default()
            .display(display.cast())
            .surface(proxy.cast());
        let calls = khr::wayland_surface::Instance::new(instance.loader(), instance.raw());

        let raw = unsafe { calls.create_wayland_surface(&asked, None) }
            .map_err(Op::CreatingTheSurface.failed())?;

        Ok((
            raw,
            Held {
                _surface: surface.clone(),
                _connection: connection,
            },
        ))
    }
}

#[cfg(not(target_os = "linux"))]
mod unbuilt {
    use std::any::Any;

    use ash::vk;

    use crate::{
        error::{Error, Result},
        instance,
    };

    pub struct Held;

    pub fn made_of(_: &dyn Any, _: &instance::Shared) -> Result<(vk::SurfaceKHR, Held)> {
        Err(Error::WindowNotKnown)
    }
}

#[cfg(not(target_os = "linux"))]
use unbuilt::{Held, made_of};
#[cfg(target_os = "linux")]
use wayland::{Held, made_of};

pub(crate) struct Shared {
    raw: vk::SurfaceKHR,
    calls: khr::surface::Instance,
    _window: Held,
    instance: Arc<instance::Shared>,
}

impl Shared {
    pub(crate) const fn raw(&self) -> vk::SurfaceKHR {
        self.raw
    }

    pub(crate) const fn instance(&self) -> &Arc<instance::Shared> {
        &self.instance
    }

    pub(crate) fn is_presented_to_by(
        &self,
        physical: vk::PhysicalDevice,
        family: u32,
    ) -> Result<bool> {
        unsafe {
            self.calls
                .get_physical_device_surface_support(physical, family, self.raw)
        }
        .map_err(Op::AskingWhetherTheDevicePresents.failed())
    }

    pub(crate) fn limits(
        &self,
        physical: vk::PhysicalDevice,
    ) -> Result<vk::SurfaceCapabilitiesKHR> {
        unsafe {
            self.calls
                .get_physical_device_surface_capabilities(physical, self.raw)
        }
        .map_err(Op::ReadingWhatTheSurfaceOffers.failed())
    }

    pub(crate) fn formats(
        &self,
        physical: vk::PhysicalDevice,
    ) -> Result<Vec<vk::SurfaceFormatKHR>> {
        unsafe {
            self.calls
                .get_physical_device_surface_formats(physical, self.raw)
        }
        .map_err(Op::ReadingWhatTheSurfaceOffers.failed())
    }

    pub(crate) fn waits_for_presents_second(&self, physical: vk::PhysicalDevice) -> Result<bool> {
        let Some(calls) = self.instance.surfaces_tell_more() else {
            return Ok(false);
        };

        let mut ids = SurfaceTellsOfIdsSecond::default();
        let mut waits = SurfaceTellsOfWaitsSecond::default();

        let asked = vk::PhysicalDeviceSurfaceInfo2KHR::default().surface(self.raw);
        let mut told = vk::SurfaceCapabilities2KHR::default()
            .push_next(&mut ids)
            .push_next(&mut waits);

        unsafe { calls.get_physical_device_surface_capabilities2(physical, &asked, &mut told) }
            .map_err(Op::ReadingWhatTheSurfaceOffers.failed())?;

        Ok(ids.is_supported() && waits.is_supported())
    }

    pub(crate) fn modes(&self, physical: vk::PhysicalDevice) -> Result<Vec<vk::PresentModeKHR>> {
        unsafe {
            self.calls
                .get_physical_device_surface_present_modes(physical, self.raw)
        }
        .map_err(Op::ReadingWhatTheSurfaceOffers.failed())
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        unsafe { self.calls.destroy_surface(self.raw, None) };
    }
}

#[derive(Clone)]
pub struct Surface {
    shared: Arc<Shared>,
}

impl Surface {
    pub fn of(window: &dyn Any, instance: &Instance) -> Result<Self> {
        let instance = instance.shared();
        let (raw, held) = made_of(window, instance)?;

        Ok(Self {
            shared: Arc::new(Shared {
                raw,
                calls: khr::surface::Instance::new(instance.loader(), instance.raw()),
                _window: held,
                instance: Arc::clone(instance),
            }),
        })
    }

    pub(crate) const fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }
}

#[cfg(test)]
mod tests {
    use super::Surface;
    use crate::{
        error::Error,
        instance::{Instance, Validation},
    };

    #[test]
    fn a_window_of_no_known_kind_is_refused() {
        if std::env::var("LAURUS_GPU").as_deref() == Ok("skip") {
            return;
        }

        let instance = Instance::new(c"laurus-vk tests", Validation::Off).expect("an instance");
        let refused = Surface::of(&"not a window", &instance).err();

        assert!(
            matches!(refused, Some(Error::WindowNotKnown)),
            "{refused:?}"
        );
    }
}
