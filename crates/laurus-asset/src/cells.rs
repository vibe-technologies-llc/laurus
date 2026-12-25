#[cfg(test)]
mod tests;

use crate::{
    aseprite::is_aseprite,
    error::Result,
    packed::{Reader, Writer},
    picture::{LONGEST_SIDE, Picture, is_told_otherwise_than_srgb},
    texture::{Role, is_in_blocks},
};

const TEXELS_ACROSS_A_BLOCK: u32 = 4;
const TEXELS_BESIDE_A_CELL_AT_ITS_COARSEST: u32 = 2;
const LEAST_TEXELS_ACROSS_A_CELL: u32 = 8;
const ONE_FRAME: [u32; 2] = [1, 1];
const UNFOLDED_FROM_BLOCKS: u8 = 1 << 7;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cells {
    #[default]
    Whole,
    Adjoining([u32; 2]),
    Tiles([u32; 2]),
    Frames([u32; 2]),
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tags {
    PassedOver,
    #[default]
    Heeded,
    IntoTheWorkingSpace,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReadAs {
    pub role: Role,
    pub cells: Cells,
    pub tags: Tags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laid {
    pub source: [u32; 2],
    pub cell: [u32; 2],
    pub pitch: [u32; 2],
    pub offset: [u32; 2],
    pub count: [u32; 2],
}

impl From<Role> for ReadAs {
    fn from(role: Role) -> Self {
        Self {
            role,
            cells: Cells::Whole,
            tags: Tags::default(),
        }
    }
}

impl ReadAs {
    const fn is_a_colour(self) -> bool {
        matches!(self.role, Role::Colour | Role::CutColour { .. })
    }

    pub(crate) fn heeds_what_is_said(self) -> bool {
        self.is_a_colour() && self.tags != Tags::PassedOver
    }

    pub(crate) fn tag_of_its_colours(self, source: &[u8]) -> Option<&'static [u8]> {
        match self.tags {
            Tags::Heeded if self.is_a_colour() && is_told_otherwise_than_srgb(source) => {
                Some(b"as it says")
            }

            Tags::IntoTheWorkingSpace if self.is_a_colour() => Some(b"in the working space"),
            Tags::PassedOver | Tags::Heeded | Tags::IntoTheWorkingSpace => None,
        }
    }
}

impl Cells {
    pub const fn without_room(self) -> Self {
        match self {
            Self::Whole => Self::Whole,
            Self::Tiles(_) => Self::Adjoining(ONE_FRAME),
            Self::Adjoining(count) | Self::Frames(count) => Self::Adjoining(count),
        }
    }

    pub(crate) const fn frames_laid(self) -> [u32; 2] {
        match self {
            Self::Whole | Self::Tiles(_) => ONE_FRAME,
            Self::Adjoining(count) | Self::Frames(count) => count,
        }
    }

    pub(crate) fn laid_by_a_colour(self) -> [u8; 9] {
        let (kind, [across, down]) = match self {
            Self::Whole => (0, [0; 2]),
            Self::Tiles(size) => (1, size),
            Self::Frames(count) => (2, count),
            Self::Adjoining(count) => (3, count),
        };
        let mut tag = [kind; 9];

        tag[1..5].copy_from_slice(&across.to_le_bytes());
        tag[5..].copy_from_slice(&down.to_le_bytes());

        tag
    }

    pub(crate) fn tag(self, source: &[u8]) -> Option<[u8; 9]> {
        let is_in_blocks = is_in_blocks(source);
        let lays_frames = is_aseprite(source) && self.frames_laid() != ONE_FRAME;

        let (kind, [across, down]) = match self {
            Self::Whole => return None,
            Self::Adjoining(count) if lays_frames => (4, count),
            Self::Adjoining(_) if !is_in_blocks => return None,
            Self::Adjoining(_) => (3, [0; 2]),
            Self::Tiles(size) => (1, size),
            Self::Frames(count) => (2, count),
        };

        let kind = if is_in_blocks {
            kind | UNFOLDED_FROM_BLOCKS
        } else {
            kind
        };
        let mut tag = [kind; 9];

        tag[1..5].copy_from_slice(&across.to_le_bytes());
        tag[5..].copy_from_slice(&down.to_le_bytes());

        Some(tag)
    }

    fn cell_and_count(self, source: [u32; 2]) -> Option<([u32; 2], [u32; 2])> {
        let (cell, count) = match self {
            Self::Whole | Self::Adjoining(_) => return None,

            Self::Tiles(size) => (
                size,
                [
                    source[0].checked_div(size[0])?,
                    source[1].checked_div(size[1])?,
                ],
            ),

            Self::Frames(count) => (
                [
                    source[0].checked_div(count[0])?,
                    source[1].checked_div(count[1])?,
                ],
                count,
            ),
        };

        let is_cut = !cell.contains(&0) && !count.contains(&0) && count != [1, 1];

        is_cut.then_some((cell, count))
    }

    fn starts(self, axis: usize, cell: u32, [count, source]: [u32; 2]) -> u32 {
        match self {
            Self::Whole | Self::Adjoining(_) => 0,
            Self::Tiles(size) => cell * size[axis],
            Self::Frames(_) => (u64::from(cell) * u64::from(source) / u64::from(count)) as u32,
        }
    }

    fn texels_read(self, laid: &Laid, axis: usize) -> Vec<usize> {
        let Laid {
            source,
            cell,
            pitch,
            offset,
            count,
        } = laid;

        (0..pitch[axis] * count[axis])
            .map(|at| {
                let within = (at % pitch[axis])
                    .saturating_sub(offset[axis])
                    .min(cell[axis] - 1);

                (self.starts(axis, at / pitch[axis], [count[axis], source[axis]]) + within) as usize
            })
            .collect()
    }
}

fn levels_worth_keeping([across, down]: [u32; 2]) -> u32 {
    1 + (across.min(down) / LEAST_TEXELS_ACROSS_A_CELL)
        .max(1)
        .ilog2()
}

impl Laid {
    fn with(source: [u32; 2], cell: [u32; 2], count: [u32; 2], levels: u32) -> Option<Self> {
        let coarsest = 1 << (levels - 1);
        let beside = coarsest * TEXELS_BESIDE_A_CELL_AT_ITS_COARSEST;
        let block = coarsest * TEXELS_ACROSS_A_BLOCK;

        let pitch = cell.map(|side| (side + 2 * beside).next_multiple_of(block));
        let offset = [0, 1].map(|axis| (pitch[axis] - cell[axis]) / 2 / coarsest * coarsest);

        let laid = Self {
            source,
            cell,
            pitch,
            offset,
            count,
        };
        let is_too_long = laid.size()?.into_iter().any(|side| side > LONGEST_SIDE);

        (!is_too_long).then_some(laid)
    }

    fn size(&self) -> Option<[u32; 2]> {
        Some([
            self.pitch[0].checked_mul(self.count[0])?,
            self.pitch[1].checked_mul(self.count[1])?,
        ])
    }

    pub fn corners_of(&self, cell: u32) -> Option<[[f32; 2]; 2]> {
        let [columns, rows] = self.count;

        if cell >= columns.saturating_mul(rows) {
            return None;
        }

        let size = self.size()?.map(|side| side as f32);
        let at = [cell % columns, cell / columns];

        let share = |past: [u32; 2]| {
            [0, 1].map(|axis| {
                (at[axis] * self.pitch[axis] + self.offset[axis] + past[axis]) as f32 / size[axis]
            })
        };

        Some([share([0, 0]), share(self.cell)])
    }

    pub fn is_read_at_the_same_shares_as(&self, other: &Self) -> bool {
        let alike = |one: u32, of: u32, another: u32, of_another: u32| {
            u64::from(one) * u64::from(of_another) == u64::from(another) * u64::from(of)
        };

        self.count == other.count
            && (0..2).all(|axis| {
                let pitches = [self.pitch[axis], other.pitch[axis]];

                alike(self.cell[axis], pitches[0], other.cell[axis], pitches[1])
                    && alike(
                        self.offset[axis],
                        pitches[0],
                        other.offset[axis],
                        pitches[1],
                    )
            })
    }

    pub(crate) fn pack(&self, writer: &mut Writer) {
        for pair in [self.source, self.cell, self.pitch, self.offset, self.count] {
            for number in pair {
                writer.number(number);
            }
        }
    }

    pub(crate) fn unpack(reader: &mut Reader<'_>, size: [u32; 2]) -> Result<Self> {
        let mut pair = || Ok([reader.number()?, reader.number()?]);

        let laid = Self {
            source: pair()?,
            cell: pair()?,
            pitch: pair()?,
            offset: pair()?,
            count: pair()?,
        };
        let fits = laid.size() == Some(size)
            && (0..2).all(|axis| {
                laid.cell[axis] > 0
                    && laid.source[axis] > 0
                    && laid.offset[axis]
                        .checked_add(laid.cell[axis])
                        .is_some_and(|end| end <= laid.pitch[axis])
            });

        if fits {
            Ok(laid)
        } else {
            Err(reader.unreadable())
        }
    }
}

pub fn laid_out(picture: &Picture, cells: Cells) -> Option<(Picture, Laid, u32)> {
    let source = [picture.width, picture.height];
    let (cell, count) = cells.cell_and_count(source)?;

    let (laid, levels) = (1..=levels_worth_keeping(cell))
        .rev()
        .find_map(|levels| Some((Laid::with(source, cell, count, levels)?, levels)))?;
    let [width, height] = laid.size()?;

    let [columns, rows] = [0, 1].map(|axis| cells.texels_read(&laid, axis));

    let pixels = rows
        .into_iter()
        .flat_map(|row| {
            let first = row * picture.width as usize;

            columns
                .iter()
                .map(move |column| picture.pixels[first + column])
        })
        .collect();

    Some((
        Picture {
            width,
            height,
            pixels,
        },
        laid,
        levels,
    ))
}
