mod display;
mod encoding;
mod error;
mod renderer;

pub mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders/shaders.rs"));
}

pub use laurus_vk::{Complaint, Complaints, Validation};

pub use crate::{
    display::display_for,
    error::{Error, Result},
    renderer::{Drawn, Renderer, pattern_into, shown_into},
};
