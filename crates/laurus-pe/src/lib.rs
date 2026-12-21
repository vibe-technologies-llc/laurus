#![cfg(all(target_os = "linux", target_arch = "x86_64"))]

mod image;
mod map;
mod module;
mod pin;
mod shim;
mod teb;
mod thunk;

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};

pub use crate::{
    image::{ImageError, Symbol},
    module::{Error, Result},
    pin::{Digest, Pin},
    shim::{GetProcAddr, VulkanError},
    teb::ThreadError,
};

pub struct Library {
    module: Arc<module::Module>,
}

impl Library {
    pub fn pinned(path: &Path, pins: &[Pin]) -> Result<Self> {
        module::load(path, &Arc::from(pins)).map(|module| Self { module })
    }

    pub fn export(&self, name: &str) -> Option<usize> {
        self.module.exports.get(name).copied()
    }

    pub fn path(&self) -> &Path {
        &self.module.path
    }
}

impl fmt::Debug for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Library")
            .field("path", &self.module.path)
            .finish_non_exhaustive()
    }
}

pub fn vouched(path: &Path, pins: &[Pin]) -> Result<PathBuf> {
    module::vouched(path, pins)
}

pub fn enter() -> std::result::Result<(), ThreadError> {
    teb::enter()
}

pub fn device_functions_through(
    resolver: GetProcAddr,
) -> std::result::Result<usize, &'static VulkanError> {
    shim::device_proc_addr(resolver)
}

#[cfg(test)]
mod fuzzed;
#[cfg(test)]
mod tests;
