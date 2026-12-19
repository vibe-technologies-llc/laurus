mod clip;
mod desk;
mod error;
mod heard;
mod kernel;
mod limiter;
mod mixer;
mod speakers;

pub use crate::{
    clip::Clip,
    desk::{Desk, VoiceId, desk_and_mixer},
    error::{Error, Result},
    heard::{Ears, Heard, Sounding},
    mixer::Mixer,
    speakers::{MOST_SPEAKERS, Seat, Speakers},
};

pub const RATE: u32 = 48_000;
pub const MOST_VOICES: usize = 64;
