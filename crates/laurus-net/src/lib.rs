#[cfg(test)]
mod fuzzed;

mod endpoint;
mod error;
mod key;
mod link;
mod lobby;
mod rendezvous;
mod wire;

pub use crate::{
    endpoint::{Endpoint, Event, Meeting, Path, PeerId, Why},
    error::{Error, Result},
    key::{KEY_BYTES, Key, PublicKey},
    lobby::{Asked, CODE_LETTERS, Code, Told},
    rendezvous::Rendezvous,
    wire::{Channel, LARGEST_MESSAGE, PART_BYTES},
};

pub(crate) const PATTERN: &str = "Noise_XX_25519_ChaChaPoly_BLAKE2s";
