mod blend;
mod composed;
mod scanned;
mod slices;
#[cfg(test)]
pub mod tests;

pub use self::{
    scanned::{Amiss, Bound},
    slices::{Slice, SliceKey, Slices},
};
use crate::{
    error::{Error, Result, Unsupported},
    picture::{LONGEST_SIDE, Misread},
};

pub const MOST_FRAMES_A_SIDE: u32 = 32;
pub const MOST_FRAMES: usize = (MOST_FRAMES_A_SIDE * MOST_FRAMES_A_SIDE) as usize;
pub const MOST_TAGS: usize = 256;
pub const MOST_SLICES: usize = 256;
pub const MOST_SLICE_KEYS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    Forward,
    Backward,
    ToAndFro,
    FroAndTo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub from: u32,
    pub to: u32,
    pub goes: Goes,
    pub times: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Film {
    pub size: [u32; 2],
    pub grid: [u32; 2],
    pub milliseconds: Vec<u32>,
    pub tags: Vec<Tag>,
    pub slices: Slices,
}

pub fn is_aseprite(beginning: &[u8]) -> bool {
    scanned::is_one(beginning)
}

pub(crate) fn grid_for(frames: usize, [wide, high]: [u32; 2]) -> Option<[u32; 2]> {
    let frames = u32::try_from(frames).unwrap_or(u32::MAX);

    (1..=MOST_FRAMES_A_SIDE.min(frames))
        .map(|columns| [columns, frames.div_ceil(columns)])
        .filter(|[columns, rows]| {
            *rows <= MOST_FRAMES_A_SIDE
                && wide.saturating_mul(*columns) <= LONGEST_SIDE
                && high.saturating_mul(*rows) <= LONGEST_SIDE
        })
        .min_by_key(|[columns, rows]| {
            let sides = [wide * columns, high * rows];

            (sides[0].max(sides[1]), columns * rows)
        })
}

impl Film {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let file = scanned::File::read(bytes)?;

        let [wide, high] = file.size;

        let grid = grid_for(file.frames.len(), file.size).ok_or(Error::Unsupported(
            Unsupported::AsepriteFrames {
                frames: u32::try_from(file.frames.len()).unwrap_or(u32::MAX),
                wide,
                high,
            },
        ))?;

        file.can_be_shown()?;
        composed::can_be_laid(&file, grid)?;

        Ok(Self {
            size: file.size,
            grid,
            milliseconds: file.frames.iter().map(|frame| frame.milliseconds).collect(),
            tags: file.tags,
            slices: Slices {
                size: file.size,
                each: file.slices,
            },
        })
    }

    pub const fn frames(&self) -> u32 {
        self.milliseconds.len() as u32
    }
}

pub fn size_of_a_frame(bytes: &[u8]) -> Result<[u32; 2]> {
    scanned::size_in(bytes)
}

pub fn laid_in(bytes: &[u8], grid: [u32; 2]) -> Result<crate::picture::Picture> {
    let file = scanned::File::read(bytes)?;

    file.can_be_shown()?;
    composed::laid(&file, grid)
}

pub fn misread_of(bytes: &[u8]) -> Option<Misread> {
    scanned::File::read(bytes)
        .ok()?
        .has_a_profile
        .then_some(Misread::ProfileOfAseprite)
}
