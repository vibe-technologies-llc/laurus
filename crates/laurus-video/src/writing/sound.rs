use opus_rs::{Application, OpusEncoder};

use crate::error::{Error, Result};

pub const FRAMES_A_SECOND: u32 = 48_000;
pub const SPEAKERS: usize = 2;

const FRAMES_OF_A_PACKET: usize = 960;
const MILLISECONDS_OF_A_PACKET: u64 = 20;
const BITS_A_SECOND: i32 = 192_000;
const MOST_BYTES_OF_A_PACKET: usize = 4000;
const VERSION_OF_ITS_HEAD: u8 = 1;
const ONE_PAIR_IN_ORDER: u8 = 0;

pub struct Spoken {
    pub data: Vec<u8>,
    pub index: u64,
    pub frames_too_many: u32,
}

pub struct Sound {
    encoder: OpusEncoder,
    waiting: Vec<f32>,
    packets: u64,
    frames: u64,
}

impl Spoken {
    pub const fn ticks(&self) -> u64 {
        self.index * MILLISECONDS_OF_A_PACKET
    }
}

impl Sound {
    pub fn begins() -> Result<Self> {
        let mut encoder =
            OpusEncoder::new(FRAMES_A_SECOND.cast_signed(), SPEAKERS, Application::Audio).map_err(
                |why| {
                    tracing::error!(why, "the encoder of Opus would not start");

                    Error::NoEncoderOfSound
                },
            )?;

        encoder.bitrate_bps = BITS_A_SECOND;

        Ok(Self {
            encoder,
            waiting: Vec::new(),
            packets: 0,
            frames: 0,
        })
    }

    pub fn frames_before_it(&self) -> u32 {
        self.encoder.lookahead() as u32
    }

    pub fn told(&self) -> Vec<u8> {
        let mut told = Vec::from(*b"OpusHead");

        told.push(VERSION_OF_ITS_HEAD);
        told.push(SPEAKERS as u8);
        told.extend((self.frames_before_it() as u16).to_le_bytes());
        told.extend(FRAMES_A_SECOND.to_le_bytes());
        told.extend(0_i16.to_le_bytes());
        told.push(ONE_PAIR_IN_ORDER);

        told
    }

    pub const fn frames(&self) -> u64 {
        self.frames
    }

    fn packet(&mut self, frames_too_many: u32) -> Result<Spoken> {
        let mut data = vec![0; MOST_BYTES_OF_A_PACKET];

        let samples = FRAMES_OF_A_PACKET * SPEAKERS;
        let written = self
            .encoder
            .encode(&self.waiting[..samples], FRAMES_OF_A_PACKET, &mut data)
            .map_err(|why| {
                tracing::error!(why, "a packet of sound could not be encoded");

                Error::SoundRefused {
                    packet: self.packets,
                }
            })?;
        let index = self.packets;

        data.truncate(written);
        self.waiting.drain(..samples);
        self.packets += 1;

        Ok(Spoken {
            data,
            index,
            frames_too_many,
        })
    }

    pub fn hears(&mut self, samples: &[f32]) -> Result<Vec<Spoken>> {
        let mut spoken = Vec::new();

        self.frames += (samples.len() / SPEAKERS) as u64;
        self.waiting.extend(samples);

        while self.waiting.len() >= FRAMES_OF_A_PACKET * SPEAKERS {
            spoken.push(self.packet(0)?);
        }

        Ok(spoken)
    }

    pub fn ends(&mut self) -> Result<Vec<Spoken>> {
        let packet = FRAMES_OF_A_PACKET as u64;
        let until = self.frames + u64::from(self.frames_before_it());
        let mut spoken = Vec::new();

        while self.packets * packet < until {
            let after_this = (self.packets + 1) * packet;

            self.waiting.resize(FRAMES_OF_A_PACKET * SPEAKERS, 0.0);
            spoken.push(self.packet(after_this.saturating_sub(until) as u32)?);
        }

        Ok(spoken)
    }
}

#[cfg(test)]
mod tests {
    use super::{FRAMES_OF_A_PACKET, SPEAKERS, Sound};

    #[test]
    fn what_is_heard_comes_out_whole_and_the_last_packet_says_how_much_of_it_is_nothing() {
        for frames in [0, 1, 647, 648, 649, 960, 48_000, 50_001] {
            let mut sound = Sound::begins().expect("an encoder");

            let mut spoken = sound
                .hears(&vec![0.1; frames * SPEAKERS])
                .expect("packets of sound");

            spoken.extend(sound.ends().expect("the last of it"));

            let told: u64 = spoken
                .iter()
                .map(|packet| FRAMES_OF_A_PACKET as u64 - u64::from(packet.frames_too_many))
                .sum();

            assert_eq!(
                told,
                frames as u64 + u64::from(sound.frames_before_it()),
                "{frames} frames"
            );
            assert!(
                spoken
                    .iter()
                    .rev()
                    .skip(1)
                    .all(|packet| packet.frames_too_many == 0)
            );
            assert!(
                spoken
                    .iter()
                    .zip(0..)
                    .all(|(packet, index)| packet.index == index)
            );
        }
    }
}
