#![cfg(target_os = "linux")]

mod error;
mod sink;
mod speakers;
mod ways;
mod worn;

pub use crate::{
    error::{Error, Result},
    sink::Sink,
};
