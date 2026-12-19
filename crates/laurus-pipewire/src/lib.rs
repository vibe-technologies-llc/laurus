#![cfg(target_os = "linux")]

mod error;
mod sink;
mod speakers;

pub use crate::{
    error::{Error, Result},
    sink::Sink,
};
