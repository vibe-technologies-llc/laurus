use std::{ops::RangeInclusive, time::Duration};

use symphonia::{
    core::{
        codecs::audio::{AudioDecoder, AudioDecoderOptions},
        errors::Error as Foreign,
        formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType, probe::Hint},
        io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
        meta::MetadataOptions,
        units::{Time, TimeBase},
    },
    default::{get_codecs, get_probe},
};

use crate::error::{Error, Result};

pub const RATES: RangeInclusive<u32> = 4_000..=384_000;
pub const CHANNELS: RangeInclusive<usize> = 1..=2;

const SECONDS_A_DECODER_SETTLES_IN: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    pub rate: u32,
    pub channels: usize,
}

pub struct Decoding {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    ticks: Option<TimeBase>,
    form: Option<Form>,
    lasts: Option<Duration>,
}

pub fn sound(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-4.0, 4.0)
    } else {
        0.0
    }
}

impl Form {
    pub fn checked(self) -> Result<Self> {
        if !RATES.contains(&self.rate) {
            return Err(Error::AtNoSuchRate { rate: self.rate });
        }

        if !CHANNELS.contains(&self.channels) {
            return Err(Error::TooManyChannels {
                channels: self.channels,
            });
        }

        Ok(self)
    }
}

fn breaks_off(source: Foreign) -> Error {
    Error::BreaksOff {
        source: Box::new(source),
    }
}

impl Decoding {
    pub fn of(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Self> {
        let no_known_form = |source| Error::OfNoKnownForm {
            source: Box::new(source),
        };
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
            .map_err(no_known_form)?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or(Error::HoldsNoSound)?;
        let codec = track
            .codec_params
            .as_ref()
            .and_then(|codec| codec.audio())
            .ok_or(Error::HoldsNoSound)?;
        let lasts = track
            .time_base
            .zip(track.duration)
            .and_then(|(ticks, lasts)| ticks.calc_duration(lasts))
            .and_then(|lasts| Duration::try_from_secs_f64(lasts.as_secs_f64()).ok());
        let decoder = get_codecs()
            .make_audio_decoder(codec, &AudioDecoderOptions::default())
            .map_err(no_known_form)?;

        Ok(Self {
            track: track.id,
            ticks: track.time_base,
            form: None,
            lasts,
            decoder,
            format,
        })
    }

    pub const fn form(&self) -> Option<Form> {
        self.form
    }

    pub const fn lasts(&self) -> Option<Duration> {
        self.lasts
    }

    pub fn next(&mut self, into: &mut Vec<f32>) -> Result<Option<f64>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) | Err(Foreign::ResetRequired) => return Ok(None),
                Err(_) if self.form.is_some() => return Ok(None),
                Err(source) => return Err(breaks_off(source)),
            };

            if packet.track_id != self.track {
                continue;
            }

            let begins = self
                .ticks
                .and_then(|ticks| ticks.calc_time(packet.pts.saturating_add(packet.trim_start)))
                .map_or(0.0, |time| time.as_secs_f64());
            let heard = match self.decoder.decode(&packet) {
                Ok(heard) => heard,
                Err(Foreign::DecodeError(_) | Foreign::IoError(_)) => continue,
                Err(source) => return Err(breaks_off(source)),
            };
            let form = Form {
                rate: heard.spec().rate(),
                channels: heard.num_planes(),
            };

            match self.form {
                None => self.form = Some(form.checked()?),
                Some(had) if had != form => continue,
                Some(_) => {}
            }

            heard.copy_to_vec_interleaved(into);

            return Ok(Some(begins));
        }
    }

    pub fn seek(&mut self, seconds: f64) -> Result<()> {
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::try_from_secs_f64(seconds - SECONDS_A_DECODER_SETTLES_IN)
                        .filter(|time| !time.is_negative())
                        .unwrap_or(Time::ZERO),
                    track_id: Some(self.track),
                },
            )
            .map_err(breaks_off)?;
        self.decoder.reset();

        Ok(())
    }
}
