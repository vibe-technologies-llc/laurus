#[cfg(target_os = "linux")]
mod backend;
#[cfg(target_os = "linux")]
mod error;
#[cfg(target_os = "linux")]
mod session;

pub use laurus_platform::{Extent, Request};
pub use laurus_render::{Complaints, Validation};

#[cfg(target_os = "linux")]
pub use crate::{
    backend::Window,
    error::{Error, Result},
    session::{Session, Step},
};
