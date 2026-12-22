use std::mem;

use laurus_core::av1::Sequence;
use symphonia::{
    core::{
        codecs::{
            CodecParameters,
            video::well_known::{CODEC_ID_AV1, extra_data::VIDEO_EXTRA_DATA_ID_AV1_DECODER_CONFIG},
        },
        errors::Error as Foreign,
        formats::{FormatOptions, FormatReader, SeekMode, SeekTo, probe::Hint},
        io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
        meta::MetadataOptions,
        units::{Time, TimeBase, Timestamp},
    },
    default::get_probe,
};

use crate::{
    error::{Error, Result},
    sequence::{in_a_configuration, in_obus},
};

const MOST_PACKETS_LOOKED_THROUGH_FOR_A_SEQUENCE: usize = 64;

#[derive(Debug)]
pub struct Packet {
    pub data: Box<[u8]>,
    pub seconds: f64,
    pub lasts: f64,
}

pub struct Reading {
    format: Box<dyn FormatReader>,
    track: u32,
    ticks: TimeBase,
    sequence: Sequence,
    lasts: Option<f64>,
    waiting: Vec<Packet>,
}

fn breaks_off(source: Foreign) -> Error {
    Error::BreaksOff {
        source: Box::new(source),
    }
}

fn seconds_of(ticks: TimeBase, at: Timestamp) -> f64 {
    ticks.calc_time(at).map_or(0.0, |time| time.as_secs_f64())
}

impl Reading {
    pub fn of(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Self> {
        let mut hint = Hint::new();

        if let Some(extension) = extension {
            hint.with_extension(extension);
        }

        let stream = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
        let format = get_probe()
            .probe(
                &hint,
                stream,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|source| Error::OfNoKnownForm {
                source: Box::new(source),
            })?;

        let track = format
            .tracks()
            .iter()
            .find(|track| {
                matches!(
                    &track.codec_params,
                    Some(CodecParameters::Video(video)) if video.codec == CODEC_ID_AV1
                )
            })
            .ok_or(Error::HoldsNoPicture)?;
        let configured = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::video)
            .and_then(|video| {
                video
                    .extra_data
                    .iter()
                    .find(|extra| extra.id == VIDEO_EXTRA_DATA_ID_AV1_DECODER_CONFIG)
            })
            .and_then(|extra| in_a_configuration(&extra.data).ok());
        let ticks = track.time_base.ok_or(Error::HoldsNoPicture)?;
        let lasts = format
            .media_info()
            .time_base
            .zip(format.media_info().duration)
            .and_then(|(ticks, lasts)| ticks.calc_duration(lasts))
            .map(|lasts| lasts.as_secs_f64());

        let mut reading = Self {
            track: track.id,
            ticks,
            sequence: Sequence::default(),
            lasts,
            waiting: Vec::new(),
            format,
        };

        reading.sequence = match configured {
            Some(sequence) => sequence,
            None => reading.sequence_in_the_first_packets()?,
        };

        Ok(reading)
    }

    fn sequence_in_the_first_packets(&mut self) -> Result<Sequence> {
        for _ in 0..MOST_PACKETS_LOOKED_THROUGH_FOR_A_SEQUENCE {
            let Some(packet) = self.read()? else {
                break;
            };
            let found = in_obus(&packet.data);

            self.waiting.push(packet);

            if let Ok(sequence) = found {
                return Ok(sequence);
            }
        }

        Err(Error::NoSequence)
    }

    pub const fn sequence(&self) -> Sequence {
        self.sequence
    }

    pub const fn lasts(&self) -> Option<f64> {
        self.lasts
    }

    fn read(&mut self) -> Result<Option<Packet>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) | Err(Foreign::ResetRequired) => return Ok(None),
                Err(source) => return Err(breaks_off(source)),
            };

            if packet.track_id != self.track {
                continue;
            }

            return Ok(Some(Packet {
                seconds: seconds_of(self.ticks, packet.pts),
                lasts: self
                    .ticks
                    .calc_duration(packet.dur)
                    .map_or(0.0, |lasts| lasts.as_secs_f64()),
                data: packet.data,
            }));
        }
    }

    pub fn next(&mut self) -> Result<Option<Packet>> {
        if !self.waiting.is_empty() {
            return Ok(Some(self.waiting.remove(0)));
        }

        self.read()
    }

    pub fn seek(&mut self, seconds: f64) -> Result<()> {
        let time = Time::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Time::ZERO);

        mem::take(&mut self.waiting);

        self.format
            .seek(
                SeekMode::Coarse,
                SeekTo::Time {
                    time,
                    track_id: Some(self.track),
                },
            )
            .map_err(|source| Error::NotFound {
                source: Box::new(source),
            })?;

        Ok(())
    }
}
