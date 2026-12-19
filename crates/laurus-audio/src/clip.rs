use std::{fmt, io::Cursor, ops::RangeInclusive, time::Duration};

use symphonia::{
    core::{
        codecs::audio::AudioDecoderOptions,
        errors::Error as Foreign,
        formats::{FormatOptions, TrackType, probe::Hint},
        io::{MediaSourceStream, MediaSourceStreamOptions},
        meta::MetadataOptions,
    },
    default::{get_codecs, get_probe},
};

use crate::error::{Error, Result};

const LONGEST_IN_MINUTES: u32 = 15;
const RATES: RangeInclusive<u32> = 4_000..=384_000;

#[derive(Clone, PartialEq)]
pub struct Clip {
    rate: u32,
    channels: usize,
    samples: Box<[f32]>,
}

impl fmt::Debug for Clip {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Clip")
            .field("rate", &self.rate)
            .field("channels", &self.channels)
            .field("frames", &self.frames())
            .finish()
    }
}

fn sound(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-4.0, 4.0)
    } else {
        0.0
    }
}

impl Clip {
    pub fn of(rate: u32, channels: usize, samples: Vec<f32>) -> Result<Self> {
        if !RATES.contains(&rate) {
            return Err(Error::AtNoSuchRate { rate });
        }

        if !(1..=2).contains(&channels) {
            return Err(Error::TooManyChannels { channels });
        }

        let mut samples = samples;

        samples.truncate(samples.len() / channels * channels);

        if samples.is_empty() {
            return Err(Error::HoldsNoSound);
        }

        Ok(Self {
            rate,
            channels,
            samples: samples.into_iter().map(sound).collect(),
        })
    }

    pub fn read(bytes: Vec<u8>, extension: Option<&str>) -> Result<Self> {
        let no_known_form = |source| Error::OfNoKnownForm {
            source: Box::new(source),
        };
        let mut hint = Hint::new();

        if let Some(extension) = extension {
            hint.with_extension(extension);
        }

        let stream = MediaSourceStream::new(
            Box::new(Cursor::new(bytes)),
            MediaSourceStreamOptions::default(),
        );
        let mut format = get_probe()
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
        let id = track.id;
        let mut decoder = get_codecs()
            .make_audio_decoder(
                track
                    .codec_params
                    .as_ref()
                    .and_then(|codec| codec.audio())
                    .ok_or(Error::HoldsNoSound)?,
                &AudioDecoderOptions::default(),
            )
            .map_err(no_known_form)?;

        let mut form = None;
        let mut samples: Vec<f32> = Vec::new();
        let mut decoded: Vec<f32> = Vec::new();

        loop {
            let packet = match format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) | Err(Foreign::ResetRequired) => break,
                Err(_) if form.is_some() => break,

                Err(source) => {
                    return Err(Error::BreaksOff {
                        source: Box::new(source),
                    });
                }
            };

            if packet.track_id != id {
                continue;
            }

            let heard = match decoder.decode(&packet) {
                Ok(heard) => heard,
                Err(Foreign::DecodeError(_) | Foreign::IoError(_)) => continue,

                Err(source) => {
                    return Err(Error::BreaksOff {
                        source: Box::new(source),
                    });
                }
            };
            let of_this = (heard.spec().rate(), heard.num_planes());

            match form {
                None if !RATES.contains(&of_this.0) => {
                    return Err(Error::AtNoSuchRate { rate: of_this.0 });
                }

                None if !(1..=2).contains(&of_this.1) => {
                    return Err(Error::TooManyChannels {
                        channels: of_this.1,
                    });
                }

                None => form = Some(of_this),
                Some(form) if form != of_this => continue,
                Some(_) => {}
            }

            heard.copy_to_vec_interleaved(&mut decoded);
            samples.extend_from_slice(&decoded);

            let most = of_this.0 as usize * of_this.1 * 60 * LONGEST_IN_MINUTES as usize;

            if samples.len() > most {
                return Err(Error::TooLong {
                    minutes: LONGEST_IN_MINUTES,
                });
            }
        }

        let (rate, channels) = form.ok_or(Error::HoldsNoSound)?;

        Self::of(rate, channels, samples)
    }

    pub const fn rate(&self) -> u32 {
        self.rate
    }

    pub const fn channels(&self) -> usize {
        self.channels
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels
    }

    pub fn lasts(&self) -> Duration {
        Duration::from_secs_f64(self.frames() as f64 / f64::from(self.rate))
    }

    pub fn strength(&self) -> f32 {
        let power: f64 = self
            .samples
            .iter()
            .map(|sample| f64::from(sample * sample))
            .sum();

        (power / self.samples.len() as f64).sqrt() as f32
    }

    pub(crate) fn sample(&self, frame: usize, channel: usize) -> f32 {
        self.samples[frame * self.channels + channel]
    }
}

#[cfg(test)]
mod tests {
    use super::Clip;
    use crate::Error;

    fn wave(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let bytes = samples.len() as u32 * 2;
        let a_frame = channels * 2;

        [
            b"RIFF".as_slice(),
            &(36 + bytes).to_le_bytes(),
            b"WAVEfmt ",
            &16_u32.to_le_bytes(),
            &1_u16.to_le_bytes(),
            &channels.to_le_bytes(),
            &rate.to_le_bytes(),
            &(rate * u32::from(a_frame)).to_le_bytes(),
            &a_frame.to_le_bytes(),
            &16_u16.to_le_bytes(),
            b"data",
            &bytes.to_le_bytes(),
        ]
        .concat()
        .into_iter()
        .chain(samples.iter().flat_map(|sample| sample.to_le_bytes()))
        .collect()
    }

    #[test]
    fn a_wave_is_read_as_it_was_written() {
        let clip =
            Clip::read(wave(2, 44_100, &[0, 16_384, -16_384, 8_192]), Some("wav")).expect("a clip");

        assert_eq!(
            (clip.rate(), clip.channels(), clip.frames()),
            (44_100, 2, 2)
        );
        assert!((clip.sample(0, 1) - 0.5).abs() < 1e-3);
        assert!((clip.sample(1, 0) + 0.5).abs() < 1e-3);
    }

    #[test]
    fn what_is_no_sound_is_refused() {
        let read = |bytes: Vec<u8>| Clip::read(bytes, None).err();
        let cut_short = wave(1, 48_000, &[1; 64])[..40].to_vec();

        assert!(matches!(
            read(b"this is text".to_vec()),
            Some(Error::OfNoKnownForm { .. })
        ));
        assert!(read(cut_short).is_some());
        assert!(matches!(
            read(wave(6, 48_000, &[0; 60])),
            Some(Error::TooManyChannels { channels: 6 })
        ));
        assert!(matches!(
            read(wave(1, 100, &[0; 60])),
            Some(Error::AtNoSuchRate { rate: 100 })
        ));
        assert!(read(Vec::new()).is_some());
    }
}
