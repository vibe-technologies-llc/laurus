use std::{
    fmt, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{Builder, sleep},
    time::Duration,
};

use rtrb::{Consumer, Producer, RingBuffer};
use symphonia::core::io::MediaSource;

use crate::{
    RATE,
    decoding::{Decoding, Form, sound},
    error::{Error, Result},
    kernel::{BEFORE, TAPS},
    place::FlowingPiece,
    strand::Poured,
};

const LONG_ENOUGH_TO_FLOW: Duration = Duration::from_secs(30);
const SECONDS_AHEAD: f32 = 2.0;
const SECONDS_BEFORE_IT_BEGINS: f32 = 0.1;
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(50);
const READER: &str = "laurus-music";
const FRAMES_OF_SILENCE_AT_ONCE: u64 = 1024;
const SHARE_EASED_A_FRAME: f32 = 1.0 / 240.0;

pub type Opens = fn(&Path) -> io::Result<Box<dyn MediaSource>>;

#[derive(Clone)]
pub struct Reel {
    path: PathBuf,
    opens: Opens,
    form: Form,
    lasts: Duration,
}

pub struct Flow {
    samples: Consumer<f32>,
    has_ended: Arc<AtomicBool>,
    form: Form,
    within: [[f32; 2]; TAPS],
    share: f64,
    from: f64,
    passed: u64,
    wraps_at: Option<f64>,
    wraps_from: Option<f64>,
    has_begun: bool,
    past_the_end: usize,
    live: Option<Eased>,
}

struct Eased {
    last: f32,
    share: f32,
}

struct Flowing {
    decoding: Decoding,
    form: Form,
    loops: bool,
    turns_at: Option<u64>,
    loop_from: Option<f64>,
    loop_to: Option<f64>,
    into: Producer<f32>,
}

impl fmt::Debug for Reel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Reel")
            .field("rate", &self.form.rate)
            .field("channels", &self.form.channels)
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

pub(crate) fn opened(path: &Path, opens: Opens) -> Result<Decoding> {
    let file = opens(path).map_err(|source| Error::Opening { source })?;

    Decoding::of(
        file,
        path.extension().and_then(|extension| extension.to_str()),
    )
}

impl Reel {
    pub fn of(path: &Path, opens: Opens) -> Result<Option<Self>> {
        let mut decoding = opened(path, opens)?;

        decoding.next(&mut Vec::new())?;

        let is_long = |lasts: &Duration| *lasts >= LONG_ENOUGH_TO_FLOW;

        Ok(decoding
            .lasts()
            .filter(is_long)
            .zip(decoding.form())
            .map(|(lasts, form)| Self {
                path: path.to_owned(),
                opens,
                form,
                lasts,
            }))
    }

    pub const fn lasts(&self) -> Duration {
        self.lasts
    }

    pub(crate) const fn form(&self) -> Form {
        self.form
    }

    pub(crate) fn decoded(&self) -> Result<Decoding> {
        opened(&self.path, self.opens)
    }

    pub(crate) fn frames(&self) -> u64 {
        (self.lasts.as_secs_f64() * f64::from(self.form.rate)).round() as u64
    }

    pub(crate) fn pours(&self, from: u64, flowing: FlowingPiece) -> Option<Poured> {
        let seconds = from as f64 / f64::from(self.form.rate);
        let (samples, has_ended) = self.read_ahead(
            seconds,
            flowing.loops,
            Some(flowing.turns_at),
            (flowing.loop_from < flowing.loop_to).then_some((
                flowing.loop_from as f64 / f64::from(self.form.rate),
                flowing.loop_to as f64 / f64::from(self.form.rate),
            )),
        )?;

        Some(Poured::from_frame(
            from,
            self.form.channels,
            samples,
            has_ended,
        ))
    }

    fn read_ahead(
        &self,
        from: f64,
        loops: bool,
        turns_at: Option<u64>,
        loop_bounds: Option<(f64, f64)>,
    ) -> Option<(Consumer<f32>, Arc<AtomicBool>)> {
        let Form { rate, channels } = self.form;

        let ahead = (rate as f32 * SECONDS_AHEAD) as usize * channels;

        let (into, samples) = RingBuffer::new(ahead);
        let has_ended = Arc::new(AtomicBool::new(false));
        let ended = has_ended.clone();
        let (path, opens, form) = (self.path.clone(), self.opens, self.form);

        let reads = move || {
            let read = opened(&path, opens).and_then(|decoding| {
                Flowing {
                    decoding,
                    form,
                    loops,
                    turns_at,
                    loop_from: loop_bounds.map(|(from, _)| from),
                    loop_to: loop_bounds.map(|(_, to)| to),
                    into,
                }
                .from(from)
            });

            if let Err(error) = read {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    path = %path.display(),
                    "music breaks off"
                );
            }

            ended.store(true, Ordering::Release);
        };

        Builder::new().name(READER.to_owned()).spawn(reads).ok()?;

        Some((samples, has_ended))
    }

    pub(crate) fn flows(&self, from: f64, loops: bool) -> Option<Flow> {
        let (samples, has_ended) = self.read_ahead(from, loops, None, None)?;

        Some(Flow {
            samples,
            has_ended,
            form: self.form,
            within: [[0.0; 2]; TAPS],
            share: 0.0,
            from: from.max(0.0),
            passed: 0,
            wraps_at: loops.then_some(self.lasts.as_secs_f64()),
            wraps_from: loops.then_some(0.0),
            has_begun: false,
            past_the_end: 0,
            live: None,
        })
    }
}

impl Eased {
    fn pulled(&mut self, from: &mut Consumer<f32>) -> f32 {
        let step = match from.pop() {
            Ok(sample) => {
                self.last = sample;

                SHARE_EASED_A_FRAME
            }

            Err(_) => -SHARE_EASED_A_FRAME,
        };

        self.share = (self.share + step).clamp(0.0, 1.0);

        self.last * self.share
    }
}

impl Flowing {
    fn gives(&mut self, samples: &[f32]) -> bool {
        for frame in samples.chunks_exact(self.form.channels) {
            while self.into.slots() < frame.len() {
                if self.into.is_abandoned() {
                    return false;
                }

                sleep(LOOKS_AGAIN_AFTER);
            }

            for sample in frame {
                self.into.push(sound(*sample)).ok();
            }
        }

        !self.into.is_abandoned()
    }

    fn left_of(&self, seconds: f64) -> u64 {
        self.loop_to.map_or_else(
            || {
                self.turns_at.map_or(u64::MAX, |turns_at| {
                    turns_at.saturating_sub((seconds * f64::from(self.form.rate)).round() as u64)
                })
            },
            |loop_to| {
                ((loop_to * f64::from(self.form.rate)).round() as u64)
                    .saturating_sub((seconds * f64::from(self.form.rate)).round() as u64)
            },
        )
    }

    fn gives_silence(&mut self, frames: u64) -> bool {
        let silence = [0.0; 2 * FRAMES_OF_SILENCE_AT_ONCE as usize];
        let mut left = frames;

        while left > 0 {
            let now = left.min(FRAMES_OF_SILENCE_AT_ONCE);

            if !self.gives(&silence[..now as usize * self.form.channels]) {
                return false;
            }

            left -= now;
        }

        true
    }

    fn from(mut self, from: f64) -> Result<()> {
        let mut from = from;
        let mut samples = Vec::new();

        if from > 0.0 {
            self.decoding.seek(from)?;
        }

        loop {
            let mut has_given = false;
            let mut left = self.left_of(from);

            while left > 0
                && let Some(begins) = self.decoding.next(&mut samples)?
            {
                let too_early = ((from - begins) * f64::from(self.form.rate))
                    .round()
                    .max(0.0);
                let skipped = (too_early as usize)
                    .saturating_mul(self.form.channels)
                    .min(samples.len());

                let heard = &samples[skipped..];
                let frames = left.min((heard.len() / self.form.channels) as u64);

                if self.decoding.form() != Some(self.form)
                    || !self.gives(&heard[..frames as usize * self.form.channels])
                {
                    return Ok(());
                }

                left -= frames;
                has_given |= frames > 0;
            }

            if self.turns_at.is_some() && self.loop_to.is_none() && !self.gives_silence(left) {
                return Ok(());
            }

            if !self.loops || !has_given && from <= 0.0 {
                return Ok(());
            }

            from = self.loop_from.unwrap_or(0.0);
            self.decoding.seek(from)?;
        }
    }
}

impl Flow {
    pub fn live(samples: Consumer<f32>, has_ended: Arc<AtomicBool>) -> Self {
        Self {
            samples,
            has_ended,
            form: Form {
                rate: RATE,
                channels: 1,
            },
            within: [[0.0; 2]; TAPS],
            share: 0.0,
            from: 0.0,
            passed: 0,
            wraps_at: None,
            wraps_from: None,
            has_begun: false,
            past_the_end: 0,
            live: Some(Eased {
                last: 0.0,
                share: 0.0,
            }),
        }
    }

    pub const fn rate(&self) -> u32 {
        self.form.rate
    }

    pub const fn channels(&self) -> usize {
        self.form.channels
    }

    pub const fn share(&self) -> f32 {
        self.share as f32
    }

    pub const fn frame(&self, tap: usize) -> [f32; 2] {
        self.within[tap]
    }

    pub fn seconds(&self) -> Option<f64> {
        let seconds = self.from + (self.passed as f64 + self.share) / f64::from(self.form.rate);

        self.has_begun.then(|| {
            self.wraps_at.map_or(seconds, |lasts| {
                self.wraps_from.unwrap_or(0.0)
                    + (seconds - self.wraps_from.unwrap_or(0.0)).rem_euclid(lasts)
            })
        })
    }

    pub fn has_read_enough(&self) -> bool {
        if self.live.is_some() {
            return true;
        }

        let enough = (self.form.rate as f32 * SECONDS_BEFORE_IT_BEGINS) as usize;

        self.has_ended.load(Ordering::Acquire)
            || self.samples.slots() >= enough * self.form.channels
    }

    pub fn begins(&mut self) -> bool {
        if self.has_begun {
            return true;
        }

        if !self.has_read_enough() {
            return false;
        }

        self.has_begun = true;

        for tap in BEFORE..TAPS {
            self.within[tap] = self.pulled();
        }

        true
    }

    fn pulled(&mut self) -> [f32; 2] {
        let has_ended = self.has_ended.load(Ordering::Acquire);
        let mut frame = [0.0; 2];

        if let Some(eased) = &mut self.live {
            frame[0] = eased.pulled(&mut self.samples);
            self.past_the_end += usize::from(has_ended && eased.share <= 0.0);

            return frame;
        }

        if self.samples.slots() < self.form.channels {
            self.past_the_end += usize::from(has_ended);

            return frame;
        }

        for sample in frame.iter_mut().take(self.form.channels) {
            *sample = self.samples.pop().unwrap_or_default();
        }

        frame
    }

    pub fn goes_on(&mut self, step: f64) -> bool {
        self.share += step;

        while self.share >= 1.0 && self.past_the_end < TAPS {
            self.share -= 1.0;
            self.passed += 1;
            self.within.copy_within(1.., 0);
            self.within[TAPS - 1] = self.pulled();
        }

        self.past_the_end < TAPS
    }
}
