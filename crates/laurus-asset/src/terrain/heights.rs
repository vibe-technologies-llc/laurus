use std::{io::Cursor, path::Path};

use rayon::prelude::*;

use crate::{
    error::{Coded, Error, Result},
    files,
    picture::{decoded, is_a_png, png_in, size_of_a_picture},
    terrain::paged::{Area, Paged},
};

const MOST_BYTES: u64 = 1 << 30;
const MOST_BYTES_OF_A_STAMP: u64 = 1 << 26;
const MOST_ACROSS_A_STAMP: u32 = 4096;
const FEWEST_ACROSS: u32 = 2;
pub const HIGHEST: f32 = u16::MAX as f32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heights(Paged<u16>);

pub fn step_of(steps: f32) -> u16 {
    steps.clamp(0.0, HIGHEST).round() as u16
}

impl Heights {
    pub fn made(wide: u32, deep: u32, height: impl Fn(u32, u32) -> f32 + Sync) -> Self {
        let wide = wide.max(FEWEST_ACROSS);
        let deep = deep.max(FEWEST_ACROSS);

        Self(Paged::made(wide, deep, |x, z| {
            step_of(height(x, z) * HIGHEST)
        }))
    }

    pub fn filled_like(&self, height: f32) -> Self {
        Self(Paged::filled(
            self.wide(),
            self.deep(),
            step_of(height * HIGHEST),
        ))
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

    pub fn stamp(path: &Path) -> Result<Self> {
        let reading = |source| Error::Reading {
            path: path.to_owned(),
            source,
        };
        let bytes = files::bytes_of(path).map_err(reading)?;

        if bytes > MOST_BYTES_OF_A_STAMP {
            return Err(Error::TooLarge {
                path: path.to_owned(),
                bytes,
                most: MOST_BYTES_OF_A_STAMP,
            });
        }

        let bytes = files::read(path).map_err(reading)?;
        let [width, height] = size_of_a_picture(&bytes)?;

        if width.max(height) > MOST_ACROSS_A_STAMP || width.min(height) < FEWEST_ACROSS {
            return Err(Error::PictureSize { width, height });
        }

        if is_a_png(&bytes) {
            return Self::decoded(&bytes);
        }

        let picture = decoded(&bytes)?;

        Ok(Self(Paged::made(picture.width, picture.height, |x, z| {
            u16::from(picture.pixels[z as usize * picture.width as usize + x as usize][0]) * 257
        })))
    }

    pub fn decoded(bytes: &[u8]) -> Result<Self> {
        let damaged = || Error::DamagedPicture { coded: Coded::Png };
        let mut reader = png_in(bytes, png::Transformations::EXPAND)?;

        let (wide, deep) = (reader.info().width, reader.info().height);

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
            Ok(Self(Paged::made(wide, deep, |x, z| {
                steps[z as usize * wide as usize + x as usize]
            })))
        } else {
            Err(damaged())
        }
    }

    pub fn as_png(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        let mut encoder = png::Encoder::new(Cursor::new(&mut bytes), self.wide(), self.deep());

        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Sixteen);
        encoder.set_compression(png::Compression::Fast);

        let samples: Vec<u8> = (0..self.deep())
            .into_par_iter()
            .flat_map_iter(|z| (0..self.wide()).flat_map(move |x| self.0.at(x, z).to_be_bytes()))
            .collect();

        let written = encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&samples));

        debug_assert!(written.is_ok());

        bytes
    }

    pub fn fits_as_holes_in(&self, heights: &Self) -> Result<()> {
        if self.is_as_large_as(heights) {
            return Ok(());
        }

        Err(Error::HolesOfAnotherSize {
            holes: [self.wide(), self.deep()],
            heights: [heights.wide(), heights.deep()],
        })
    }

    pub const fn wide(&self) -> u32 {
        self.0.wide()
    }

    pub const fn deep(&self) -> u32 {
        self.0.deep()
    }

    pub fn is_as_large_as(&self, other: &Self) -> bool {
        (self.wide(), self.deep()) == (other.wide(), other.deep())
    }

    pub fn steps_at(&self, x: u32, z: u32) -> f32 {
        f32::from(self.0.at(x.min(self.wide() - 1), z.min(self.deep() - 1)))
    }

    pub fn at(&self, x: u32, z: u32) -> f32 {
        self.steps_at(x, z) / HIGHEST
    }

    #[must_use]
    pub fn with(&self, area: Area, step: impl Fn(u32, u32) -> u16 + Sync) -> Self {
        Self(self.0.with(area, step))
    }

    #[must_use]
    pub fn only_at_the_edge(&self, toward: [i32; 2]) -> Self {
        Self(self.0.only_at_the_edge(toward))
    }

    pub fn differs_in(&self, other: &Self) -> Option<Area> {
        self.0.differs_in(&other.0)
    }

    pub fn is_not_whole_in(&self) -> Option<Area> {
        self.0.differs_from(u16::MAX)
    }

    pub fn is_not_black_in(&self) -> Option<Area> {
        self.0.differs_from(0)
    }

    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }

    pub fn bytes_apart(&self, other: &Self) -> usize {
        self.0.bytes_apart(&other.0)
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, after: &Self) -> Self {
        let are_alike = self.is_as_large_as(before) && self.is_as_large_as(after);

        match after.differs_in(before) {
            Some(_) if !are_alike => after.clone(),
            None => self.clone(),

            Some(area) => self.with(area, |x, z| {
                let [mine, before, after] = [self, before, after].map(|one| one.0.at(x, z));

                if before == after { mine } else { after }
            }),
        }
    }

    pub fn between(&self, x: f32, z: f32) -> f32 {
        self.over_a_cell(x, z, |x, z| self.at(x, z))
    }

    pub(super) fn steps_between(&self, x: f32, z: f32) -> f32 {
        self.over_a_cell(x, z, |x, z| self.steps_at(x, z))
    }

    fn over_a_cell(&self, x: f32, z: f32, at: impl Fn(u32, u32) -> f32) -> f32 {
        let within = |along: f32, samples: u32| {
            let along = if along.is_finite() { along } else { 0.0 };
            let along = along.clamp(0.0, (samples - 1) as f32);
            let first = (along as u32).min(samples - 2);

            (first, along - first as f32)
        };
        let (x, right) = within(x, self.wide());
        let (z, down) = within(z, self.deep());

        over_the_two_triangles(
            [[at(x, z), at(x + 1, z)], [at(x, z + 1), at(x + 1, z + 1)]],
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
    use std::{env, fs, process};

    use super::Heights;
    use crate::error::Error;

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
    fn what_two_changed_apart_is_put_together_and_the_later_wins_where_both_did() {
        let before = Heights::made(100, 100, |_, _| 0.5);
        let drawn = |rows: std::ops::Range<u32>, height: f32| {
            Heights::made(
                100,
                100,
                |_, z| if rows.contains(&z) { height } else { 0.5 },
            )
        };

        let mine = drawn(0..20, 0.25);
        let theirs = drawn(10..30, 1.0);

        let both = mine.taking_what_changed(&before, &theirs);

        assert_eq!(
            [5, 15, 25, 35].map(|z| both.at(50, z)),
            [
                mine.at(50, 5),
                theirs.at(50, 15),
                theirs.at(50, 25),
                before.at(50, 35)
            ]
        );
        assert_eq!(mine.taking_what_changed(&before, &before), mine);

        let larger = Heights::made(101, 100, |_, _| 0.1);

        assert_eq!(mine.taking_what_changed(&before, &larger), larger);
    }

    #[test]
    fn a_stamp_is_refused_when_it_is_broken_or_too_large() {
        let folder = env::temp_dir().join(format!("laurus-stamps-{}", process::id()));
        let written = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);

            fs::write(&path, bytes).expect("a file");

            Heights::stamp(&path)
        };
        let small = Heights::made(9, 9, |x, _| x as f32 / 9.0);

        fs::create_dir_all(&folder).expect("a folder");

        assert_eq!(
            written("small.png", &small.as_png()).expect("a stamp"),
            small
        );
        assert!(matches!(
            written("wide.png", &Heights::made(4097, 2, |_, _| 0.0).as_png()),
            Err(Error::PictureSize { width: 4097, .. })
        ));
        assert!(written("torn.png", &small.as_png()[..20]).is_err());
        assert!(written("words.png", b"not a picture").is_err());

        fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_picture_that_is_none_is_refused() {
        let whole = Heights::made(9, 9, |x, _| x as f32 / 9.0).as_png();

        assert!(Heights::decoded(b"").is_err());
        assert!(Heights::decoded(&whole[..whole.len() / 2]).is_err());
    }
}
