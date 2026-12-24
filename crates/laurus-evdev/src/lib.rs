#![cfg(target_os = "linux")]

mod feeler;
#[cfg(test)]
mod fuzzed;
mod kin;
mod lamp;
mod layout;
mod numbers;
mod pads;
mod patient;
mod shaker;
mod wires;

pub use crate::pads::Pads;
