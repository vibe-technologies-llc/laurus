#![cfg(target_os = "linux")]

mod clipboard;
mod colour;
mod composing;
mod described;
mod error;
mod held;
mod keys;
mod seen;
mod state;
mod typing;
mod window;

pub use crate::{
    error::{Error, Op, Refused, Result, Undeclarable},
    window::Window,
};
