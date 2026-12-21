mod clip;
mod decoding;
mod desk;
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
    error::{Error, Result},
    flow::{Opens, Reel},
    heard::{
        Bands, Bent, Ears, Echoes, Heard, MOST_REFLECTIONS, Reflection, Sounding, Space, Wall,
    },
    mixer::{HeardThrough, Mixer},
    speakers::{MOST_SPEAKERS, Seat, Speakers},
};

pub const RATE: u32 = 48_000;
pub const MOST_VOICES: usize = 64;
