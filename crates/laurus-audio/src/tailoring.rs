use std::{
    io::{self, Seek, SeekFrom, Write},
    path::Path,
};

use crate::{
    decoding::{Form, sound},
    error::{Error, Result},
    flow::{Opens, opened},
};

const SECONDS_LEFT_OF_THE_QUIET: f64 = 0.005;
const SECONDS_OF_WHAT_IS_ALL_QUIET: f64 = 0.01;
const BYTES_OF_A_SAMPLE: u64 = 4;
const BYTES_OF_A_WAVE_HEADER: u64 = 44;
const MOST_BYTES_OF_A_WAVE: u64 = u32::MAX as u64;
const IN_FLOATS: u16 = 3;
const FRAMES_WRITTEN_AT_ONCE: usize = 4096;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tailoring {
    pub mono: bool,
    pub silence_under: Option<f64>,
    pub loops_over: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub rate: u32,
    pub channels: usize,
    pub frames: u64,
    pub cut_before: u64,
    pub looped_over: u64,
    pub is_all_quiet: bool,
}

#[derive(Clone, Copy)]
struct Heard {
    recorded: Form,
    frames: u64,
    loud: Option<(u64, u64)>,
}

#[derive(Clone, Copy)]
struct Kept {
    from: u64,
    until: u64,
    rises_until: u64,
    falls_from: u64,
    looped_over: u64,
}

struct Waves<'a, W> {
    into: &'a mut W,
    bytes: Vec<u8>,
}

fn loudness_of(decibels: f64) -> f32 {
    10.0_f64.powf(decibels / 20.0) as f32
}

fn frames_in(seconds: f64, rate: u32) -> u64 {
    (seconds * f64::from(rate)).round() as u64
}

fn writing(source: io::Error) -> Error {
    Error::Keeping { source }
}

impl Tailoring {
    pub const fn asks_for_nothing(&self) -> bool {
        !self.mono && self.silence_under.is_none() && self.loops_over.is_none()
    }

    const fn channels_of(&self, recorded: Form) -> usize {
        if self.mono { 1 } else { recorded.channels }
    }

    fn each_frame(
        &self,
        path: &Path,
        opens: Opens,
        mut takes: impl FnMut(u64, &[f32]) -> Result<()>,
    ) -> Result<(Form, u64)> {
        let mut decoding = opened(path, opens)?;
        let mut decoded = Vec::new();
        let mut frames = 0;

        while decoding.next(&mut decoded)?.is_some() {
            let Some(form) = decoding.form() else {
                continue;
            };

            for frame in decoded.chunks_exact_mut(form.channels) {
                for sample in &mut *frame {
                    *sample = sound(*sample);
                }

                if self.mono {
                    frame[0] = frame.iter().sum::<f32>() / form.channels as f32;
                }

                takes(frames, &frame[..self.channels_of(form)])?;
                frames += 1;
            }
        }

        let form = decoding.form().ok_or(Error::HoldsNoSound)?;

        if frames == 0 {
            return Err(Error::HoldsNoSound);
        }

        Ok((form, frames))
    }

    fn heard(&self, path: &Path, opens: Opens) -> Result<Heard> {
        let quiet = self.silence_under.map(loudness_of);
        let mut loud: Option<(u64, u64)> = None;

        let (recorded, frames) = self.each_frame(path, opens, |at, frame| {
            let is_loud = quiet.is_none_or(|quiet| frame.iter().any(|one| one.abs() > quiet));

            if is_loud {
                loud = Some((loud.map_or(at, |(first, _)| first), at));
            }

            let bytes = (at + 1) * frame.len() as u64 * BYTES_OF_A_SAMPLE;

            if bytes > MOST_BYTES_OF_A_WAVE - BYTES_OF_A_WAVE_HEADER {
                return Err(Error::TooLongToKeep);
            }

            Ok(())
        })?;

        Ok(Heard {
            recorded,
            frames,
            loud,
        })
    }

    fn kept_of(&self, heard: &Heard) -> Option<Kept> {
        let (first, last) = heard.loud?;
        let rate = heard.recorded.rate;
        let left = frames_in(SECONDS_LEFT_OF_THE_QUIET, rate);

        let from = first.saturating_sub(left);
        let until = (last + 1 + left).min(heard.frames);

        let frames = until - from;

        Some(Kept {
            from,
            until,
            rises_until: if from > 0 { first } else { from },
            falls_from: if until < heard.frames {
                last + 1
            } else {
                until
            },
            looped_over: self
                .loops_over
                .map_or(0, |seconds| frames_in(seconds, rate).min(frames / 2)),
        })
    }
}

impl Kept {
    const fn frames(&self) -> u64 {
        self.until - self.from - self.looped_over
    }

    fn gain_at(&self, at: u64) -> f32 {
        let share = |of: u64, all: u64| of as f32 / (all + 1) as f32;

        if at < self.rises_until {
            share(at - self.from + 1, self.rises_until - self.from)
        } else if at >= self.falls_from {
            share(self.until - at, self.until - self.falls_from)
        } else {
            1.0
        }
    }

    fn faded(&self, at: u64, beginning: f32, end: f32) -> f32 {
        let share = at as f32 / self.looped_over as f32;

        sound(beginning * share.sqrt() + end * (1.0 - share).sqrt())
    }
}

impl<W: Write> Waves<'_, W> {
    fn begins(&mut self, form: Form, frames: u64) -> io::Result<()> {
        let a_frame = form.channels as u64 * BYTES_OF_A_SAMPLE;
        let bytes = (frames * a_frame) as u32;

        self.into.write_all(
            &[
                b"RIFF".as_slice(),
                &(bytes + BYTES_OF_A_WAVE_HEADER as u32 - 8).to_le_bytes(),
                b"WAVEfmt ",
                &16_u32.to_le_bytes(),
                &IN_FLOATS.to_le_bytes(),
                &(form.channels as u16).to_le_bytes(),
                &form.rate.to_le_bytes(),
                &(form.rate * a_frame as u32).to_le_bytes(),
                &(a_frame as u16).to_le_bytes(),
                &(BYTES_OF_A_SAMPLE as u16 * 8).to_le_bytes(),
                b"data",
                &bytes.to_le_bytes(),
            ]
            .concat(),
        )
    }

    fn takes(&mut self, sample: f32) -> io::Result<()> {
        self.bytes.extend_from_slice(&sample.to_le_bytes());

        if self.bytes.len() >= FRAMES_WRITTEN_AT_ONCE * BYTES_OF_A_SAMPLE as usize {
            return self.lets_go();
        }

        Ok(())
    }

    fn lets_go(&mut self) -> io::Result<()> {
        self.into.write_all(&self.bytes)?;
        self.bytes.clear();

        Ok(())
    }
}

fn silence_kept<W: Write>(waves: &mut Waves<'_, W>, form: Form) -> Result<Cut> {
    let frames = frames_in(SECONDS_OF_WHAT_IS_ALL_QUIET, form.rate).max(1);

    waves.begins(form, frames).map_err(writing)?;

    for _ in 0..frames * form.channels as u64 {
        waves.takes(0.0).map_err(writing)?;
    }

    waves.lets_go().map_err(writing)?;

    Ok(Cut {
        rate: form.rate,
        channels: form.channels,
        frames,
        cut_before: 0,
        looped_over: 0,
        is_all_quiet: true,
    })
}

pub fn tailored(
    (path, opens): (&Path, Opens),
    tailoring: &Tailoring,
    into: &mut (impl Write + Seek),
) -> Result<Cut> {
    let heard = tailoring.heard(path, opens)?;
    let form = Form {
        rate: heard.recorded.rate,
        channels: tailoring.channels_of(heard.recorded),
    };

    let mut waves = Waves {
        into,
        bytes: Vec::new(),
    };
    let Some(kept) = tailoring.kept_of(&heard) else {
        return silence_kept(&mut waves, form);
    };

    let looped = kept.looped_over * form.channels as u64;
    let mut beginning: Vec<f32> = Vec::with_capacity(looped as usize);
    let mut mixed = 0;

    waves.begins(form, kept.frames()).map_err(writing)?;

    let begins_at = waves.into.stream_position().map_err(writing)?;

    waves
        .into
        .seek(SeekFrom::Start(begins_at + looped * BYTES_OF_A_SAMPLE))
        .map_err(writing)?;

    let again = tailoring.each_frame(path, opens, |at, frame| {
        if !(kept.from..kept.until).contains(&at) {
            return Ok(());
        }

        let gain = kept.gain_at(at);
        let within = at - kept.from;

        for sample in frame.iter().map(|sample| sample * gain) {
            if within < kept.looped_over {
                beginning.push(sample);
            } else if within < kept.frames() {
                waves.takes(sample).map_err(writing)?;
            } else {
                beginning[mixed] = kept.faded(within - kept.frames(), beginning[mixed], sample);
                mixed += 1;
            }
        }

        Ok(())
    })?;

    if again != (heard.recorded, heard.frames) {
        return Err(Error::ChangedMeanwhile);
    }

    waves.lets_go().map_err(writing)?;
    waves
        .into
        .seek(SeekFrom::Start(begins_at))
        .map_err(writing)?;

    for sample in beginning {
        waves.takes(sample).map_err(writing)?;
    }

    waves.lets_go().map_err(writing)?;
    waves.into.seek(SeekFrom::End(0)).map_err(writing)?;

    Ok(Cut {
        rate: form.rate,
        channels: form.channels,
        frames: kept.frames(),
        cut_before: kept.from,
        looped_over: kept.looped_over,
        is_all_quiet: false,
    })
}

#[cfg(test)]
mod tests;
