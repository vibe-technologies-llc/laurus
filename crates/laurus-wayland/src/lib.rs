#![cfg(target_os = "linux")]

mod colour;
mod described;
mod error;
mod keys;
mod state;
mod window;

pub use crate::{
    error::{Error, Op, Refused, Result, Undeclarable},
    window::Window,
};
