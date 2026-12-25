mod gate;
mod heeding;
mod lips;
mod listening;
mod made_up;
mod microphone;
mod packing;
mod speaking;
#[cfg(test)]
mod tests;

pub use self::{
    gate::Sends,
    heeding::{TalkerId, Talkers},
    listening::Live,
    made_up::MadeUpMicrophones,
    microphone::{Microphone, MicrophoneNamed, MicrophoneStands, Microphones},
    packing::{MOST_BYTES_OF_A_FRAME, is_a_frame},
    speaking::Speaking,
};

pub const FRAMES_OF_TALK_A_SECOND: usize = 50;
pub const SAMPLES_OF_A_FRAME: usize = crate::RATE as usize / FRAMES_OF_TALK_A_SECOND;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packed {
    pub number: u32,
    pub ends: bool,
    pub bytes: Vec<u8>,
}
