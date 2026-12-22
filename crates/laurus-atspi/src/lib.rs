#![cfg(target_os = "linux")]

mod error;
mod reader;
mod told;

pub use crate::{
    error::{Error, Result},
    reader::Reader,
};
