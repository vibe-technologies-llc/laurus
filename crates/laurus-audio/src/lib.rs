mod clip;
mod decoding;
mod desk;
mod echo;
mod envelope;
mod error;
mod faces;
mod fade;
mod falls;
mod flow;
#[cfg(test)]
mod fuzzed;
mod giving_way;
mod guarded;
mod head;
mod heard;
mod kernel;
mod limiter;
mod meter;
mod mixer;
mod mouth;
#[cfg(test)]
mod ogg;
mod place;
mod reverb;
mod score;
mod section;
mod speakers;
mod stand;
mod strand;
mod tailoring;
mod talk;
mod taping;
mod treating;
#[cfg(test)]
mod wave;
mod whereabouts;

pub use symphonia::core::io::MediaSource;

pub use crate::{
    clip::Clip,
    decoding::rate_recorded_at,
    desk::{Desk, Piece, ScoreId, VoiceId, desk_and_mixer},
    envelope::Envelope,
    error::{Error, Result},
    faces::Faces,
    fade::Fade,
    falls::Falls,
    flow::{Opens, Reel},
    giving_way::{Group, MOST_GROUPS, Way, Ways},
    heard::{
        Bands, Bent, Ears, Heard, Losses, MOST_REFLECTIONS, Mirrored, Parted, Reflection,
        SOUND_GOES, SOUND_GOES_IN_WATER, Sounding,
    },
    meter::{Beat, MOST_METER_CHANGES, Meter, MeterChange, When},
    mixer::{HeardThrough, Mixer},
    mouth::{LiveMouthing, Mouth, Mouthing},
    score::{Enters, From, MOST_LAYERS, Score},
    speakers::{MOST_SPEAKERS, Seat, Speakers},
    tailoring::{Cut, Tailoring, tailored},
    talk::{
        FRAMES_OF_TALK_A_SECOND, Live, MOST_BYTES_OF_A_FRAME, MadeUpMicrophones, Microphone,
        MicrophoneNamed, MicrophoneStands, Microphones, Packed, SAMPLES_OF_A_FRAME, Sends,
        Speaking, TalkerId, Talkers, is_a_frame,
    },
    taping::Taping,
    treating::{LOUDEST_RINGING, Treated, Treatment, Treatments},
};

pub const RATE: u32 = 48_000;
pub const MOST_VOICES: usize = 64;
