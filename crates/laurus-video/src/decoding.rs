use std::thread;

use laurus_core::av1::{Sequence, Subsampled};
use rav1d::{Decoder, Picture, PixelLayout, PlanarImageComponent, Rav1dError, Settings};

use crate::{
    converting::Planes,
    error::{Error, Result},
    reading::Packet,
};

pub const MOST_A_SIDE: u32 = 4096;
pub const MOST_PIXELS: u32 = MOST_A_SIDE * MOST_A_SIDE;

const MOST_THREADS: usize = 4;
const MOST_TRIES_TO_HAND_OVER_A_PACKET: u32 = 10_000;
const NANOSECONDS: f64 = 1e9;

pub struct Decoding {
    decoder: Decoder,
    sequence: Sequence,
}

#[derive(Debug)]
pub struct Decoded {
    pub planes: Planes,
    pub seconds: f64,
    pub lasts: f64,
}

fn damaged(source: Rav1dError) -> Error {
    Error::Damaged { source }
}

fn as_nanoseconds(seconds: f64) -> i64 {
    (seconds * NANOSECONDS) as i64
}

fn of_nanoseconds(nanoseconds: i64) -> f64 {
    nanoseconds as f64 / NANOSECONDS
}

pub fn checked(sequence: Sequence) -> Result<Sequence> {
    let [width, height] = sequence.most;

    if width > MOST_A_SIDE || height > MOST_A_SIDE {
        return Err(Error::TooLarge {
            width,
            height,
            most: MOST_A_SIDE,
        });
    }

    if !matches!(sequence.bits, 8 | 10 | 12) {
        return Err(Error::OfNoKnownDepth {
            bits: sequence.bits,
        });
    }

    Ok(sequence)
}

fn samples_of(
    picture: &Picture,
    component: PlanarImageComponent,
    [width, height]: [usize; 2],
    bytes_a_sample: usize,
) -> Option<Vec<u16>> {
    let plane = picture.plane(component);
    let stride = picture.stride(component) as usize;
    let mut samples = Vec::with_capacity(width * height);

    for row in 0..height {
        let from = row.checked_mul(stride)?;
        let bytes = plane.get(from..from.checked_add(width * bytes_a_sample)?)?;

        if bytes_a_sample == 1 {
            samples.extend(bytes.iter().map(|byte| u16::from(*byte)));
        } else {
            samples.extend(
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| u16::from_ne_bytes(*pair)),
            );
        }
    }

    Some(samples)
}

impl Decoding {
    pub fn new(sequence: Sequence, most_pixels: u32) -> Result<Self> {
        let sequence = checked(sequence)?;
        let threads = thread::available_parallelism()
            .map_or(1, usize::from)
            .min(MOST_THREADS);
        let mut settings = Settings::new();

        settings.set_n_threads(threads as u32);
        settings.set_max_frame_delay(1);
        settings.set_frame_size_limit(most_pixels);
        settings.set_apply_grain(true);

        let decoder =
            Decoder::with_settings(&settings).map_err(|source| Error::DecoderRefused { source })?;

        Ok(Self { decoder, sequence })
    }

    fn planes_of(&self, picture: &Picture) -> Result<Planes> {
        let subsampled = match picture.pixel_layout() {
            PixelLayout::I400 => Subsampled::Monochrome,
            PixelLayout::I420 => Subsampled::Both,
            PixelLayout::I422 => Subsampled::Across,
            PixelLayout::I444 => Subsampled::Neither,
        };
        let bits = picture
            .bits_per_component()
            .map_or(0, |bits| u32::from(bits.0));
        let size = [picture.width(), picture.height()];

        if bits != self.sequence.bits
            || size[0] > self.sequence.most[0]
            || size[1] > self.sequence.most[1]
        {
            return Err(Error::OtherwiseThanSaid);
        }

        let mut planes = Planes {
            size,
            bits,
            subsampled,
            samples: [Vec::new(), Vec::new(), Vec::new()],
        };
        let bytes_a_sample = if bits > 8 { 2 } else { 1 };
        let luma = size.map(|side| side as usize);
        let chroma = planes.chroma_size().map(|side| side as usize);
        let components = [
            PlanarImageComponent::Y,
            PlanarImageComponent::U,
            PlanarImageComponent::V,
        ];

        for (index, component) in components.into_iter().enumerate() {
            let within = if index == 0 { luma } else { chroma };

            if within.contains(&0) {
                continue;
            }

            planes.samples[index] = samples_of(picture, component, within, bytes_a_sample)
                .ok_or(Error::OtherwiseThanSaid)?;
        }

        Ok(planes)
    }

    fn take_what_is_ready(&mut self, into: &mut Vec<Decoded>) -> Result<()> {
        loop {
            match self.decoder.get_picture() {
                Ok(picture) => into.push(Decoded {
                    planes: self.planes_of(&picture)?,
                    seconds: picture.timestamp().map_or(0.0, of_nanoseconds),
                    lasts: of_nanoseconds(picture.duration()),
                }),
                Err(Rav1dError::TryAgain) => return Ok(()),
                Err(source) => return Err(damaged(source)),
            }
        }
    }

    pub fn give(&mut self, packet: Packet, into: &mut Vec<Decoded>) -> Result<()> {
        let mut sent = self.decoder.send_data(
            packet.data,
            None,
            Some(as_nanoseconds(packet.seconds)),
            Some(as_nanoseconds(packet.lasts)),
        );

        for _ in 0..MOST_TRIES_TO_HAND_OVER_A_PACKET {
            let is_left = match sent {
                Ok(()) => false,
                Err(Rav1dError::TryAgain) => true,
                Err(source) => return Err(damaged(source)),
            };

            self.take_what_is_ready(into)?;

            if !is_left {
                return Ok(());
            }

            sent = self.decoder.send_pending_data();
        }

        Err(damaged(Rav1dError::TryAgain))
    }

    pub fn drain(&mut self, into: &mut Vec<Decoded>) -> Result<()> {
        self.take_what_is_ready(into)
    }
}
