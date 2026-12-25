#[cfg(test)]
mod fuzzed;

mod conditions;
mod endpoint;
mod error;
mod key;
mod link;
mod lobby;
mod rendezvous;
mod road;
mod wire;

pub use crate::{
    conditions::{Conditions, Outages, Share, Unsaid},
    endpoint::{Endpoint, Event, Meeting, Path, PeerId, Why},
    error::{Error, Result},
    key::{KEY_BYTES, Key, PublicKey},
    lobby::{Asked, CODE_LETTERS, Code, Told},
    rendezvous::Rendezvous,
    road::Traffic,
    wire::{Channel, LARGEST_MESSAGE, PART_BYTES},
};

pub(crate) const PATTERN: &str = "Noise_XX_25519_ChaChaPoly_BLAKE2s";
