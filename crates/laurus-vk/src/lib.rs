mod device;
mod error;
mod features;
mod instance;
mod memory;
mod pipeline;
mod require;
pub mod shader;
mod spans;
mod surface;
mod swapchain;
mod target;
mod version;

pub use crate::{
    device::{Description, Device, Kind},
    error::{Error, Memory, Op, Refusals, Refused, Result},
    instance::{Complaint, Complaints, Instance, Validation},
    memory::MemoryUse,
    pipeline::{Canvas, Pipeline},
    require::{BASELINE, Capabilities, EXTENSIONS, Feature, Features, Missing, missing},
    surface::Surface,
    swapchain::{Acquired, Frame, Presented, Swapchain},
    target::Target,
    version::Version,
};
