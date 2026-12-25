#![cfg(target_os = "linux")]

mod error;
mod microphone;
mod sink;
mod speakers;
mod ways;
mod worn;

pub use crate::{
    error::{Error, Result},
    microphone::Microphones,
    sink::Sink,
};
