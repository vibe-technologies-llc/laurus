#![cfg(target_os = "linux")]

mod activation;
mod awake;
mod clipboard;
mod colour;
mod composing;
mod described;
mod error;
mod held;
mod icon;
mod keys;
mod seen;
mod state;
mod typing;
mod window;

pub use crate::{
    error::{Error, Op, Refused, Result, Undeclarable},
    window::Window,
};
