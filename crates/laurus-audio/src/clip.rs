use std::{fmt, io::Cursor, time::Duration};

use crate::{
    decoding::{Decoding, Form, sound},
    error::{Error, Result},
};

const LONGEST_IN_MINUTES: u32 = 15;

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

impl Clip {
    pub fn of(rate: u32, channels: usize, samples: Vec<f32>) -> Result<Self> {
        Form { rate, channels }.checked()?;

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
        let mut decoding = Decoding::of(Box::new(Cursor::new(bytes)), extension)?;
        let mut samples: Vec<f32> = Vec::new();
        let mut decoded: Vec<f32> = Vec::new();

        while decoding.next(&mut decoded)?.is_some() {
            samples.extend_from_slice(&decoded);

            let a_minute = decoding
                .form()
                .map_or(0, |form| form.rate as usize * form.channels * 60);

            if samples.len() > a_minute * LONGEST_IN_MINUTES as usize {
                return Err(Error::TooLong {
                    minutes: LONGEST_IN_MINUTES,
                });
            }
        }

        let Form { rate, channels } = decoding.form().ok_or(Error::HoldsNoSound)?;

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

    pub fn bytes(&self) -> usize {
        size_of_val(&self.samples[..])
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

    pub(crate) const fn form(&self) -> Form {
        Form {
            rate: self.rate,
            channels: self.channels,
        }
    }

    pub(crate) fn samples(&self) -> &[f32] {
        &self.samples
    }

    pub(crate) fn sample(&self, frame: usize, channel: usize) -> f32 {
        self.samples[frame * self.channels + channel]
    }
}

#[cfg(test)]
mod tests {
    use super::Clip;
    use crate::{Error, wave::wave};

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
