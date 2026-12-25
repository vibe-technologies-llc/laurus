use opus_rs::{Application, OpusEncoder, Signal};
use symphonia::core::{
    audio::{Channels, Position},
    codecs::audio::{
        AudioCodecParameters, AudioDecoder as _, AudioDecoderOptions, well_known::CODEC_ID_OPUS,
    },
    packet::PacketRef,
    units::{Duration as Ticks, Timestamp},
};
use symphonia_opus::OpusDecoder;

use super::SAMPLES_OF_A_FRAME;
use crate::{
    RATE,
    decoding::sound,
    error::{Error, Result},
};

pub const MOST_BYTES_OF_A_FRAME: usize = 160;

const BITS_A_SECOND: i32 = 24_000;
const WORKS_AS_HARD_AS: i32 = 5;
const IN_ONE: usize = 1;

pub struct Packer {
    encoder: OpusEncoder,
}

pub struct Unpacker {
    decoder: OpusDecoder,
}

pub fn is_a_frame(bytes: &[u8]) -> bool {
    let Some(&first) = bytes.first() else {
        return false;
    };
    let lasts_a_frame = match first >> 3 {
        spoken @ 0..12 => spoken % 4 == 1,
        both @ 12..16 => both % 2 == 1,
        other => other % 4 == 3,
    };
    let is_in_one = first & 0b100 == 0;
    let is_alone = first & 0b11 == 0;

    bytes.len() <= MOST_BYTES_OF_A_FRAME && lasts_a_frame && is_in_one && is_alone
}

impl Packer {
    pub fn new() -> Result<Self> {
        let mut encoder =
            OpusEncoder::new(RATE.cast_signed(), IN_ONE, Application::Voip).map_err(|why| {
                tracing::error!(why, "the encoder of Opus would not start");

                Error::NoPacker
            })?;

        encoder.bitrate_bps = BITS_A_SECOND;
        encoder.complexity = WORKS_AS_HARD_AS;
        encoder.set_signal(Signal::Voice);

        Ok(Self { encoder })
    }

    pub fn packs(&mut self, samples: &[f32; SAMPLES_OF_A_FRAME]) -> Result<Vec<u8>> {
        let mut bytes = vec![0; MOST_BYTES_OF_A_FRAME];

        let written = self
            .encoder
            .encode(samples, SAMPLES_OF_A_FRAME, &mut bytes)
            .map_err(|why| {
                tracing::error!(why, "a frame of a voice could not be packed");

                Error::NotPacked
            })?;

        bytes.truncate(written);

        Ok(bytes)
    }
}

impl Unpacker {
    pub fn new() -> Result<Self> {
        let mut told = AudioCodecParameters::new();

        told.for_codec(CODEC_ID_OPUS)
            .with_sample_rate(RATE)
            .with_channels(Channels::Positioned(Position::FRONT_CENTER));

        let decoder =
            OpusDecoder::try_new(&told, &AudioDecoderOptions::default()).map_err(|source| {
                Error::NoUnpacker {
                    source: Box::new(source),
                }
            })?;

        Ok(Self { decoder })
    }

    pub fn unpacks(&mut self, bytes: &[u8], into: &mut Vec<f32>) -> bool {
        let packet = PacketRef::new(
            0,
            Timestamp::new(0),
            Ticks::from(SAMPLES_OF_A_FRAME as u64),
            bytes,
        );
        let is_a_whole_one = is_a_frame(bytes)
            && self.decoder.decode_ref(&packet).is_ok_and(|heard| {
                heard.copy_to_vec_interleaved(into);

                into.len() == SAMPLES_OF_A_FRAME
            });

        if is_a_whole_one {
            into.iter_mut().for_each(|sample| *sample = sound(*sample));
        }

        is_a_whole_one
    }

    pub fn makes_up_what_is_lost(&mut self, into: &mut Vec<f32>) {
        if let Ok(made_up) = self.decoder.decode_lost_packet() {
            made_up.copy_to_vec_interleaved(into);
        } else {
            into.clear();
        }

        into.resize(SAMPLES_OF_A_FRAME, 0.0);
        into.iter_mut().for_each(|sample| *sample = sound(*sample));
    }
}
