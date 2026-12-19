use std::{io::Cursor, path::Path};

use rayon::prelude::*;

use crate::{
    error::{Coded, Error, Result},
    files,
    picture::sound,
};

const MOST_BYTES: u64 = 1 << 30;
const FEWEST_ACROSS: u32 = 2;
const HIGHEST: f32 = u16::MAX as f32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heights {
    wide: u32,
    deep: u32,
    steps: Vec<u16>,
}

impl Heights {
    pub fn made(wide: u32, deep: u32, height: impl Fn(u32, u32) -> f32 + Sync) -> Self {
        let wide = wide.max(FEWEST_ACROSS);
        let deep = deep.max(FEWEST_ACROSS);

        Self {
            wide,
            deep,
            steps: (0..deep)
                .into_par_iter()
                .flat_map_iter(|z| {
                    let height = &height;

                    (0..wide).map(move |x| (height(x, z).clamp(0.0, 1.0) * HIGHEST).round() as u16)
                })
                .collect(),
        }
    }

    pub fn read(path: &Path) -> Result<Self> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let bytes = files::bytes_of(path).map_err(reading)?;

        if bytes > MOST_BYTES {
            return Err(Error::TooLarge {
                path: path.to_owned(),
                bytes,
                most: MOST_BYTES,
            });
        }

        Self::decoded(&files::read(path).map_err(reading)?)
    }

    pub fn decoded(bytes: &[u8]) -> Result<Self> {
        let damaged = || Error::DamagedPicture { coded: Coded::Png };
        let mut decoder = png::Decoder::new(Cursor::new(bytes));

        decoder.set_transformations(png::Transformations::EXPAND);

        let Ok(mut reader) = decoder.read_info() else {
            return Err(damaged());
        };
        let (wide, deep) = (reader.info().width, reader.info().height);

        sound(wide, deep)?;

        if wide < FEWEST_ACROSS || deep < FEWEST_ACROSS {
            return Err(Error::PictureSize {
                width: wide,
                height: deep,
            });
        }

        let mut read = vec![0; reader.output_buffer_size().unwrap_or(0)];

        let Ok(frame) = reader.next_frame(&mut read) else {
            return Err(damaged());
        };
        let channels = frame.color_type.samples();
        let read = &read[..frame.buffer_size()];

        let steps: Vec<u16> = if frame.bit_depth == png::BitDepth::Sixteen {
            read.as_chunks::<2>()
                .0
                .iter()
                .step_by(channels)
                .map(|step| u16::from_be_bytes(*step))
                .collect()
        } else {
            read.iter()
                .step_by(channels)
                .map(|step| u16::from(*step) * 257)
                .collect()
        };

        if steps.len() == wide as usize * deep as usize {
            Ok(Self { wide, deep, steps })
        } else {
            Err(damaged())
        }
    }

    pub fn as_png(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        let mut encoder = png::Encoder::new(Cursor::new(&mut bytes), self.wide, self.deep);

        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Sixteen);

        let samples: Vec<u8> = self
            .steps
            .iter()
            .flat_map(|step| step.to_be_bytes())
            .collect();

        let written = encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&samples));

        debug_assert!(written.is_ok());

        bytes
    }

    pub const fn wide(&self) -> u32 {
        self.wide
    }

    pub const fn deep(&self) -> u32 {
        self.deep
    }

    pub fn at(&self, x: u32, z: u32) -> f32 {
        let x = x.min(self.wide - 1) as usize;
        let z = z.min(self.deep - 1) as usize;

        f32::from(self.steps[z * self.wide as usize + x]) / HIGHEST
    }

    pub fn between(&self, x: f32, z: f32) -> f32 {
        let within = |along: f32, samples: u32| {
            let along = if along.is_finite() { along } else { 0.0 };
            let along = along.clamp(0.0, (samples - 1) as f32);
            let first = (along as u32).min(samples - 2);

            (first, along - first as f32)
        };
        let (x, right) = within(x, self.wide);
        let (z, down) = within(z, self.deep);

        over_the_two_triangles(
            [
                [self.at(x, z), self.at(x + 1, z)],
                [self.at(x, z + 1), self.at(x + 1, z + 1)],
            ],
            right,
            down,
        )
    }
}

pub fn over_the_two_triangles(corners: [[f32; 2]; 2], right: f32, down: f32) -> f32 {
    let [[near, aside], [below, across]] = corners;

    if right + down <= 1.0 {
        near + (aside - near) * right + (below - near) * down
    } else {
        across + (below - across) * (1.0 - right) + (aside - across) * (1.0 - down)
    }
}

#[cfg(test)]
mod tests {
    use super::Heights;

    #[test]
    fn heights_come_back_from_a_picture_to_the_last_step() {
        let heights = Heights::made(5, 3, |x, z| (x * 7 + z) as f32 / 40.0);

        let back = Heights::decoded(&heights.as_png()).expect("a picture of heights");

        assert_eq!(back, heights);
        assert_eq!((back.wide(), back.deep()), (5, 3));
    }

    #[test]
    fn between_samples_the_ground_is_two_triangles() {
        let heights = Heights::made(2, 2, |x, z| if x + z == 2 { 1.0 } else { 0.0 });

        assert!(heights.between(0.5, 0.5).abs() < 1e-6);
        assert!(heights.between(0.25, 0.25).abs() < 1e-6);
        assert!((heights.between(0.75, 0.75) - 0.5).abs() < 1e-6);
        assert!((heights.between(9.0, 9.0) - 1.0).abs() < 1e-6);
        assert!(heights.between(f32::NAN, -4.0).abs() < 1e-6);
    }

    #[test]
    fn a_picture_that_is_none_is_refused() {
        let whole = Heights::made(9, 9, |x, _| x as f32 / 9.0).as_png();

        assert!(Heights::decoded(b"").is_err());
        assert!(Heights::decoded(&whole[..whole.len() / 2]).is_err());
    }
}
