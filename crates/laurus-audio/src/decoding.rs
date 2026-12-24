use std::{ops::RangeInclusive, sync::LazyLock, time::Duration};

use symphonia::{
    core::{
        audio::Channels,
        codecs::{
            audio::{AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_OPUS},
            registry::CodecRegistry,
        },
        errors::Error as Foreign,
        formats::{FormatOptions, FormatReader, SeekMode, SeekTo, Track, TrackType, probe::Hint},
        io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
        meta::MetadataOptions,
        packet::Packet,
        units::{Duration as Ticks, Time, TimeBase, Timestamp},
    },
    default::{get_probe, register_enabled_codecs},
};
use symphonia_opus::OpusDecoder;

use crate::{
    error::{Error, Result},
    guarded::Guarded,
};

pub const RATES: RangeInclusive<u32> = 4_000..=384_000;
pub const CHANNELS: RangeInclusive<usize> = 1..=2;

const SECONDS_A_DECODER_SETTLES_IN: f64 = 0.1;
const SECONDS_OPUS_SETTLES_IN: f64 = 1.0;
const MOST_PACKETS_OF_A_PAGE: i64 = 255;
const MOST_TICKS_OF_AN_OPUS_PACKET: i64 = 5_760;
const OPUS_TICKS_A_SECOND: u32 = 48_000;

static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut codecs = CodecRegistry::new();

    register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder::<OpusDecoder>();

    codecs
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    pub rate: u32,
    pub channels: usize,
}

#[derive(Clone, Copy)]
struct LeftToTrim {
    begins: Timestamp,
    is_heard_from: Timestamp,
    ends: Option<Timestamp>,
    is_decoded_from: Timestamp,
}

pub struct Decoding {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    ticks: Option<TimeBase>,
    left_to_trim: Option<LeftToTrim>,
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

impl LeftToTrim {
    fn of(track: &Track) -> Self {
        Self {
            begins: track.start_ts,
            is_heard_from: track
                .start_ts
                .saturating_add(track.delay.unwrap_or_default().into()),
            ends: track
                .duration
                .and_then(|ends| Timestamp::try_from(ends.get()).ok()),
            is_decoded_from: track.start_ts,
        }
    }

    fn lasts(self) -> Option<Ticks> {
        self.ends?.duration_from(self.is_heard_from)
    }

    fn heard_at(self, at: Timestamp) -> Timestamp {
        Timestamp::new(at.get().saturating_sub(self.is_heard_from.get()))
    }

    fn written_at(self, heard: Timestamp) -> Timestamp {
        Timestamp::new(heard.get().saturating_add(self.is_heard_from.get()))
    }

    fn is_passed_over(self, packet: &Packet, ticks: Option<TimeBase>) -> bool {
        let begins = packet.pts.saturating_add(packet.trim_start);
        let lasts = if packet.dur == Ticks::ZERO {
            most_a_packet_of_opus_lasts(ticks)
        } else {
            packet.dur
        };

        begins.saturating_add(lasts) < self.is_decoded_from
    }

    fn begun_before_the_last_page(self) -> Timestamp {
        let most_of_a_page = MOST_PACKETS_OF_A_PAGE * MOST_TICKS_OF_AN_OPUS_PACKET;

        self.ends
            .map_or(self.is_decoded_from, |ends| {
                Timestamp::new(ends.get().saturating_sub(most_of_a_page)).min(self.is_decoded_from)
            })
            .max(self.begins)
    }

    fn trims(
        self,
        samples: &mut Vec<f32>,
        channels: usize,
        (begins, padding): (Timestamp, Ticks),
        frames_a_tick: f64,
    ) -> Timestamp {
        let frames = samples.len() / channels;
        let frames_in = |ticks: Ticks| {
            let counted = (ticks.get() as f64 * frames_a_tick).round();

            if counted < frames as f64 {
                counted as usize
            } else {
                frames
            }
        };

        let until = frames - frames_in(padding);
        let early = self.is_heard_from.duration_from(begins).unwrap_or_default();

        let from = frames_in(early).min(until);

        samples.truncate(until * channels);
        samples.drain(..from * channels);

        let trimmed = (from as f64 / frames_a_tick).round() as u64;

        self.heard_at(begins.saturating_add(Ticks::from(trimmed)))
    }
}

fn most_a_packet_of_opus_lasts(ticks: Option<TimeBase>) -> Ticks {
    let ticks_a_second = ticks.map_or(f64::from(OPUS_TICKS_A_SECOND), |ticks| {
        f64::from(ticks.denom.get()) / f64::from(ticks.numer.get())
    });
    let seconds = MOST_TICKS_OF_AN_OPUS_PACKET as f64 / f64::from(OPUS_TICKS_A_SECOND);

    Ticks::from((seconds * ticks_a_second).ceil() as u64)
}

fn breaks_off(source: Foreign) -> Error {
    Error::BreaksOff {
        source: Box::new(source),
    }
}

pub fn rate_recorded_at(
    source: Box<dyn MediaSource>,
    extension: Option<&str>,
) -> Result<Option<u32>> {
    Decoding::of(source, extension).map(|decoding| decoding.recorded_at())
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

        let source = Box::new(Guarded::around(source)?);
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

        if let Some(channels) = codec.channels.as_ref().map(Channels::count)
            && !CHANNELS.contains(&channels)
        {
            return Err(Error::TooManyChannels { channels });
        }

        let left_to_trim = (codec.codec == CODEC_ID_OPUS).then(|| LeftToTrim::of(track));
        let lasts_of_the_track = track
            .time_base
            .zip(match left_to_trim {
                Some(left) => left.lasts(),
                None => track.duration,
            })
            .and_then(|(ticks, lasts)| ticks.calc_duration(lasts));
        let lasts_of_the_whole = format
            .media_info()
            .time_base
            .zip(format.media_info().duration)
            .and_then(|(ticks, lasts)| ticks.calc_duration(lasts));

        let lasts = lasts_of_the_track
            .or(lasts_of_the_whole)
            .and_then(|lasts| Duration::try_from_secs_f64(lasts.as_secs_f64()).ok());
        let decoder = CODECS
            .make_audio_decoder(codec, &AudioDecoderOptions::default())
            .map_err(no_known_form)?;

        Ok(Self {
            track: track.id,
            ticks: track.time_base,
            left_to_trim,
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

    fn recorded_at(&self) -> Option<u32> {
        self.format
            .default_track(TrackType::Audio)?
            .codec_params
            .as_ref()?
            .audio()?
            .sample_rate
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

            if self
                .left_to_trim
                .is_some_and(|left| left.is_passed_over(&packet, self.ticks))
            {
                continue;
            }

            let begins = packet.pts.saturating_add(packet.trim_start);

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

            let frames_a_tick = self.ticks.map_or(1.0, |ticks| {
                f64::from(form.rate) * f64::from(ticks.numer.get()) / f64::from(ticks.denom.get())
            });
            let begins = self.left_to_trim.map_or(begins, |left| {
                left.trims(
                    into,
                    form.channels,
                    (begins, packet.trim_end),
                    frames_a_tick,
                )
            });

            return Ok(Some(
                self.ticks
                    .and_then(|ticks| ticks.calc_time(begins))
                    .map_or(0.0, |time| time.as_secs_f64()),
            ));
        }
    }

    pub fn seek(&mut self, seconds: f64) -> Result<()> {
        let to = match self.left_to_trim.as_mut().zip(self.ticks) {
            Some((left, ticks)) => {
                left.is_decoded_from = Time::try_from_secs_f64(seconds - SECONDS_OPUS_SETTLES_IN)
                    .and_then(|time| ticks.calc_timestamp(time))
                    .map_or(left.begins, |heard| left.written_at(heard));

                SeekTo::Timestamp {
                    ts: left.begun_before_the_last_page(),
                    track_id: self.track,
                }
            }

            None => SeekTo::Time {
                time: Time::try_from_secs_f64(seconds - SECONDS_A_DECODER_SETTLES_IN)
                    .filter(|time| !time.is_negative())
                    .unwrap_or(Time::ZERO),
                track_id: Some(self.track),
            },
        };

        self.format
            .seek(SeekMode::Accurate, to)
            .map_err(breaks_off)?;
        self.decoder.reset();

        Ok(())
    }
}

#[cfg(test)]
mod tests;
