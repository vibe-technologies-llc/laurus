use std::{ffi::CStr, path::Path};

use laurus_platform::Window;
use laurus_vk::{
    Behind, Brand, Complaints, Description, Device, HeldFor, Instance, MemoryUse, Room, Surface,
    Validation, Vendor,
};

use crate::{error::Result, shaders};

#[derive(Clone)]
pub struct Gpu {
    device: Device,
    instance: Instance,
}

impl Gpu {
    pub fn without_a_window(application: &CStr, validation: Validation) -> Result<Self> {
        let instance = Instance::new(application, validation)?;

        Ok(Self {
            device: Device::open(&instance)?,
            instance,
        })
    }

    pub fn with_one_queue(application: &CStr, validation: Validation) -> Result<Self> {
        let instance = Instance::new(application, validation)?;

        Ok(Self {
            device: Device::open_with_one_queue(&instance)?,
            instance,
        })
    }

    pub(crate) fn for_a_window<W: Window + ?Sized>(
        window: &W,
        application: &CStr,
        validation: Validation,
    ) -> Result<(Self, Surface)> {
        let instance = Instance::new(application, validation)?;
        let surface = Surface::of(window.presented_through(), &instance)?;

        let device = Device::open_to_present(&instance, &surface)?;

        Ok((Self { device, instance }, surface))
    }

    pub fn vendor(&self) -> Vendor {
        self.device.description().vendor
    }

    pub fn takes(&self, brand: Brand) -> bool {
        self.device.takes(brand)
    }

    pub fn description(&self) -> &Description {
        self.device.description()
    }

    pub fn compiling_beside(self, folder: &Path) -> Result<Self> {
        self.device.compile_beside(folder, &shaders::DIGEST)?;

        Ok(self)
    }

    #[must_use]
    pub fn compiling_once_used(&self) -> Self {
        self.on(&self.device.compiling_once_used())
    }

    pub(crate) fn compiling_together<T>(
        &self,
        makes: impl FnOnce(&Self) -> Result<T>,
    ) -> Result<T> {
        self.device
            .compiling_together(|device| makes(&self.on(device)))
    }

    pub(crate) fn compiling_behind<T>(
        &self,
        makes: impl FnOnce(&Self) -> Result<T>,
    ) -> Result<(T, Behind)> {
        self.device
            .compiling_behind(|device| makes(&self.on(device)))
    }

    fn on(&self, device: &Device) -> Self {
        Self {
            device: device.clone(),
            instance: self.instance.clone(),
        }
    }

    pub(crate) const fn device(&self) -> &Device {
        &self.device
    }

    pub fn memory(&self) -> MemoryUse {
        self.device.memory()
    }

    pub fn memory_held(&self) -> [(HeldFor, u64); HeldFor::ALL.len()] {
        self.device.memory_held()
    }

    pub fn memory_kept_empty(&self) -> u64 {
        self.device.memory_kept_empty()
    }

    pub fn room(&self) -> Room {
        self.device.room()
    }

    pub fn hold_to(&self, bytes: u64) {
        self.device.hold_to(bytes);
    }

    pub fn complaints(&self) -> Complaints {
        self.instance.complaints()
    }
}
