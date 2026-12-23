#![cfg_attr(
    not(all(target_os = "linux", target_arch = "x86_64")),
    allow(dead_code)
)]

#[cfg(test)]
extern crate self as laurus_vk;

mod binding;
mod brand;
mod calls;
pub mod code;
mod compiled;
mod compiling;
mod device;
mod emptying;
mod error;
mod features;
mod films;
mod format;
#[cfg(test)]
mod fuzzed;
mod graph;
mod heap;
mod instance;
mod latency;
mod launch;
mod ledger;
mod load;
mod memory;
mod pace;
mod pipeline;
mod queue;
mod reading_back;
mod require;
mod retired;
mod runs;
pub mod shader;
mod spans;
mod structure;
mod surface;
mod swapchain;
mod texture;
mod timepiece;
mod upscaled;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod upscaler;
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[path = "upscaler/absent.rs"]
mod upscaler;
mod version;

pub use crate::{
    binding::Sampler,
    brand::{Brand, Vendor},
    compiling::Behind,
    device::{Description, Device, Kind},
    error::{
        Call, Crash, Error, Memory, Misdescribed, Op, Refusals, Refused, Result, Undecoded, Unfit,
    },
    films::{FilmDecoder, FilmPicture},
    format::Format,
    graph::{
        Account, BYTES_OF_A_COUNT, BYTES_OF_A_WRITTEN_DRAW, Barrier, Bend, Clip, Counted, Draw,
        Dropped, Fate, Filling, Flat, Generable, Graph, IndicesIn, Kept, LaidOut, Landed, Life,
        Lying, Measured, Misdeclared, Named, Origin, Over, Pass, Picture, Point, Ran, Reading,
        Recorder, Records, Rendered, Shared, Spot, Structure, Then, Thing, Timed, Told, Touched,
        Weight, What,
    },
    heap::{Heap, Placed},
    instance::{Complaint, Complaints, Instance, Validation},
    launch::{Answer, Launch},
    ledger::Ledger,
    load::{Load, Painting, Pixels, Seen},
    memory::{HeldFor, MemoryUse, Room},
    pace::{BuiltSoFar, Pace},
    pipeline::{Canvas, Compute, Pipeline, Raster, Switches},
    require::{BASELINE, Capabilities, EXTENSIONS, Feature, Features, Missing, missing},
    runs::{Mode, Model, Preset, Runs},
    structure::{Bending, Bottom, Bottoms, Instance as Traced, Triangles},
    surface::Surface,
    swapchain::{Acquired, Carries, Frame, Presented, Presents, Swapchain},
    texture::Texture,
    upscaled::{Generated, Upscaled},
    upscaler::{
        Generation, Generator, Upscaler, Upscaling, name_of_the_upscalers_part, parts_of,
        parts_that_generate_frames,
    },
    version::Version,
};
