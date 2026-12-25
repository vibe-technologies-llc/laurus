#[cfg(test)]
mod tests;

use std::mem;

use crate::{
    aseprite::{MOST_FRAMES, grid_for},
    error::{Error, Result},
    picture::{LONGEST_SIDE, Picture, decoded},
    texture::is_in_blocks,
};

const MOST_PIXELS_OF_A_SHEET: u64 = 1 << 26;
const MOST_RUNS: usize = 1 << 22;
const MOST_PARTS: usize = 1 << 14;
const MOST_TEXELS_BETWEEN_A_SPECK_AND_ITS_BODY: u32 = 4;
const TIMES_SMALLER_A_SPECK_IS: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameArea {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LooseSheet {
    pub source: [u32; 2],
    pub frames: Vec<FrameArea>,
    pub cell: [u32; 2],
    pub grid: [u32; 2],
}

#[derive(Clone, Copy)]
struct Run {
    from: u32,
    to: u32,
    label: u32,
}

#[derive(Default)]
struct Parts {
    joined_to: Vec<u32>,
    areas: Vec<FrameArea>,
}

impl FrameArea {
    pub const fn wide(self) -> u32 {
        self.right - self.left
    }

    pub const fn high(self) -> u32 {
        self.bottom - self.top
    }

    fn around(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    const fn overlaps(self, other: Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    fn texels_between(self, other: Self) -> u32 {
        let across = other
            .left
            .saturating_sub(self.right)
            .max(self.left.saturating_sub(other.right));
        let down = other
            .top
            .saturating_sub(self.bottom)
            .max(self.top.saturating_sub(other.bottom));

        across.max(down)
    }

    fn has_a_speck_beside_it(self, other: Self) -> bool {
        let [one, another] = [self, other].map(|area| area.wide().max(area.high()));

        one.min(another).saturating_mul(TIMES_SMALLER_A_SPECK_IS) <= one.max(another)
            && self.texels_between(other) <= MOST_TEXELS_BETWEEN_A_SPECK_AND_ITS_BODY
    }

    fn is_of_one_frame_with(self, other: Self) -> bool {
        self.overlaps(other) || self.has_a_speck_beside_it(other)
    }
}

impl Parts {
    fn begins(&mut self, area: FrameArea) -> Result<u32> {
        if self.areas.len() == MOST_RUNS {
            return Err(Error::LooseSheetOfTooManyParts { most: MOST_RUNS });
        }

        let label = self.areas.len() as u32;

        self.joined_to.push(label);
        self.areas.push(area);

        Ok(label)
    }

    fn whole_of(&mut self, label: u32) -> u32 {
        let mut at = label as usize;

        while self.joined_to[at] as usize != at {
            self.joined_to[at] = self.joined_to[self.joined_to[at] as usize];
            at = self.joined_to[at] as usize;
        }

        at as u32
    }

    fn join(&mut self, one: u32, other: u32) -> u32 {
        let [one, other] = [self.whole_of(one), self.whole_of(other)];

        let [kept, gone] = [one.min(other), one.max(other)];

        if kept != gone {
            self.joined_to[gone as usize] = kept;
            self.areas[kept as usize] = self.areas[kept as usize].around(self.areas[gone as usize]);
        }

        kept
    }

    fn whole(mut self) -> Result<Vec<FrameArea>> {
        let mut whole = Vec::new();

        for label in 0..self.areas.len() as u32 {
            if self.whole_of(label) == label {
                if whole.len() == MOST_PARTS {
                    return Err(Error::LooseSheetOfTooManyParts { most: MOST_PARTS });
                }

                whole.push(self.areas[label as usize]);
            }
        }

        Ok(whole)
    }
}

fn parts_of(picture: &Picture) -> Result<Vec<FrameArea>> {
    let wide = picture.width as usize;
    let mut parts = Parts::default();
    let mut above: Vec<Run> = Vec::new();
    let mut here: Vec<Run> = Vec::new();

    for (top, row) in picture.pixels.chunks_exact(wide).enumerate() {
        let top = top as u32;
        let mut from = 0;
        let mut first_above = 0;

        here.clear();

        while let Some(clear) = row[from..].iter().position(|texel| texel[3] != 0) {
            let begins = from + clear;
            let ends = row[begins..]
                .iter()
                .position(|texel| texel[3] == 0)
                .map_or(wide, |length| begins + length);

            let [left, right] = [begins as u32, ends as u32];

            let mut label = parts.begins(FrameArea {
                left,
                top,
                right,
                bottom: top + 1,
            })?;

            while above.get(first_above).is_some_and(|run| run.to < left) {
                first_above += 1;
            }

            for run in above[first_above..]
                .iter()
                .take_while(|run| run.from <= right)
            {
                label = parts.join(label, run.label);
            }

            here.push(Run {
                from: left,
                to: right,
                label,
            });
            from = ends;
        }

        mem::swap(&mut above, &mut here);
    }

    parts.whole()
}

fn joined(parts: Vec<FrameArea>) -> Vec<FrameArea> {
    let mut kept: Vec<FrameArea> = Vec::new();

    for mut part in parts {
        while let Some(at) = kept
            .iter()
            .position(|other| other.is_of_one_frame_with(part))
        {
            part = part.around(kept.swap_remove(at));
        }

        kept.push(part);
    }

    kept
}

fn as_read(mut frames: Vec<FrameArea>) -> Vec<FrameArea> {
    frames.sort_unstable_by_key(|area| (area.top, area.left));

    let mut at = 0;

    while at < frames.len() {
        let mut bottom = frames[at].bottom;
        let mut end = at + 1;

        while let Some(next) = frames.get(end).filter(|next| next.top < bottom) {
            bottom = bottom.max(next.bottom);
            end += 1;
        }

        frames[at..end].sort_unstable_by_key(|area| (area.left, area.top));
        at = end;
    }

    frames
}

impl LooseSheet {
    pub fn of_a_source(bytes: &[u8]) -> Result<Self> {
        if is_in_blocks(bytes) {
            return Err(Error::LooseSheetInBlocks);
        }

        Self::found(&decoded(bytes)?)
    }

    pub fn found(picture: &Picture) -> Result<Self> {
        let source = [picture.width, picture.height];
        let texels = u64::from(picture.width) * u64::from(picture.height);

        if texels == 0 || texels > MOST_PIXELS_OF_A_SHEET {
            return Err(Error::PictureSize {
                width: picture.width,
                height: picture.height,
            });
        }

        let mut frames = as_read(joined(parts_of(picture)?));

        if frames.is_empty() {
            frames.push(FrameArea {
                left: 0,
                top: 0,
                right: picture.width,
                bottom: picture.height,
            });
        }

        if frames.len() > MOST_FRAMES {
            return Err(Error::LooseSheetOfTooManyFrames { most: MOST_FRAMES });
        }

        let cell = frames.iter().fold([0; 2], |[wide, high], area| {
            [area.wide().max(wide), area.high().max(high)]
        });
        let too_large = || Error::LooseSheetTooLarge {
            frames: frames.len(),
            wide: cell[0],
            high: cell[1],
        };

        let grid = grid_for(frames.len(), cell).ok_or_else(too_large)?;

        let [width, height] = [0, 1].map(|axis| u64::from(cell[axis]) * u64::from(grid[axis]));
        let longest = u64::from(LONGEST_SIDE);

        if width > longest || height > longest || width * height > MOST_PIXELS_OF_A_SHEET {
            return Err(too_large());
        }

        Ok(Self {
            source,
            frames,
            cell,
            grid,
        })
    }

    pub fn count(&self) -> u32 {
        self.frames.len() as u32
    }

    pub fn laid(&self, picture: &Picture, clear: [u8; 4]) -> Result<Picture> {
        let own = [picture.width, picture.height];

        if own != self.source {
            return Err(Error::LooseSheetOfAnotherSize {
                of_the_colour: self.source,
                own,
            });
        }

        let [width, height] = [0, 1].map(|axis| self.cell[axis] * self.grid[axis]);
        let [wide, laid_wide] = [picture.width, width].map(|side| side as usize);

        let mut pixels = vec![clear; laid_wide * height as usize];

        for (number, area) in self.frames.iter().enumerate() {
            let number = number as u32;
            let [column, row] = [number % self.grid[0], number / self.grid[0]];
            let left = column * self.cell[0] + (self.cell[0] - area.wide()) / 2;
            let top = row * self.cell[1] + (self.cell[1] - area.high());

            for down in 0..area.high() {
                let from = (area.top + down) as usize * wide + area.left as usize;
                let to = (top + down) as usize * laid_wide + left as usize;
                let across = area.wide() as usize;

                pixels[to..to + across].copy_from_slice(&picture.pixels[from..from + across]);
            }
        }

        Ok(Picture {
            width,
            height,
            pixels,
        })
    }
}
