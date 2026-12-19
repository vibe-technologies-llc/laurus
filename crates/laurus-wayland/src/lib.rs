#![cfg(target_os = "linux")]

mod error;
mod keys;
mod state;
mod window;

pub use crate::{
    error::{Error, Op, Result},
    window::Window,
};
