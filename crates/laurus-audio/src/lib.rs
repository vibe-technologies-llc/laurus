mod clip;
mod decoding;
mod desk;
mod echo;
mod envelope;
mod error;
mod flow;
#[cfg(test)]
mod fuzzed;
mod guarded;
mod head;
mod heard;
mod kernel;
mod limiter;
mod mixer;
mod mouth;
#[cfg(test)]
mod ogg;
mod reverb;
mod section;
mod speakers;
#[cfg(test)]
mod wave;
mod whereabouts;

pub use symphonia::core::io::MediaSource;

pub use crate::{
    clip::Clip,
    desk::{Desk, Piece, VoiceId, desk_and_mixer},
    envelope::Envelope,
    error::{Error, Result},
    flow::{Opens, Reel},
    heard::{Bands, Bent, Ears, Heard, MOST_REFLECTIONS, Mirrored, Reflection, Sounding},
    mixer::{HeardThrough, Mixer},
    mouth::{Mouth, Mouthing},
    speakers::{MOST_SPEAKERS, Seat, Speakers},
};

pub const RATE: u32 = 48_000;
pub const MOST_VOICES: usize = 64;
