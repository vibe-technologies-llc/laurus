#![cfg(target_os = "linux")]

mod activation;
mod awake;
mod clipboard;
mod colour;
mod composing;
mod described;
mod dragging;
mod error;
mod frame;
#[cfg(test)]
mod fuzzed;
mod held;
mod icon;
mod keys;
mod memory;
mod pens;
mod pipes;
mod pointers;
mod screens;
mod seats;
mod seen;
mod state;
mod typing;
mod uris;
mod window;

pub use crate::{
    error::{Error, Op, Refused, Result, Undeclarable},
    window::Window,
};
