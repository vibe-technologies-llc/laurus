#![cfg(target_os = "linux")]

mod error;
mod grafting;
mod reader;
mod told;

pub use crate::{
    error::{Error, Result},
    reader::Reader,
    told::{asked_by, tree_within},
};
