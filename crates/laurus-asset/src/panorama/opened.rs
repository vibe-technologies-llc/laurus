use std::ops::Range;

use laurus_color::Primaries;
use rayon::prelude::*;

use super::{
    in_the_working_space, openexr::Blocks, radiance::Rows, way_into_the_working_space, whole_sky,
};
use crate::error::{Coded, Error, Result, Unsupported};

const TEXELS_READ_AT_ONCE: usize = 1 << 22;
const MOST_TEXELS_THAT_COME_TOGETHER: usize = 1 << 25;

pub type Texel = [f32; 3];

pub enum Held<'a> {
    InRows(Rows<'a>),
    InBlocks(Box<Blocks<'a>>),
}

pub struct Opened<'a> {
    pub width: u32,
    pub height: u32,
    pub primaries: Primaries,
    pub coded: Coded,
    held: Held<'a>,
}

impl<'a> Opened<'a> {
    pub fn sized(
        (width, height): (u32, u32),
        primaries: Primaries,
        coded: Coded,
        held: impl FnOnce() -> Result<Held<'a>>,
    ) -> Result<Self> {
        whole_sky(width, height)?;

        Ok(Self {
            width,
            height,
            primaries,
            coded,
            held: held()?,
        })
    }

    fn rows_that_come_together(&self) -> Result<usize> {
        let together = match &self.held {
            Held::InRows(_) => 1,
            Held::InBlocks(blocks) => blocks.down.clamp(1, self.height as usize),
        };

        if together > 1 && together * self.width as usize > MOST_TEXELS_THAT_COME_TOGETHER {
            Err(Error::Unsupported(Unsupported::ExrTiles))
        } else {
            Ok(together)
        }
    }

    pub fn rows(
        &self,
        wanted: Range<usize>,
        mut each: impl FnMut(usize, &mut [Texel]) -> Result<()>,
    ) -> Result<()> {
        let width = self.width as usize;
        let together = self.rows_that_come_together()?;

        let at_once = (TEXELS_READ_AT_ONCE / width)
            .max(1)
            .next_multiple_of(together);

        let end = wanted.end.min(self.height as usize);
        let mut first = wanted.start / together * together;

        while first < end {
            let last = (first + at_once).min(self.height as usize);
            let mut texels = vec![[0.0; 3]; (last - first) * width];

            match &self.held {
                Held::InRows(rows) => rows.read_onto(&mut texels, first)?,
                Held::InBlocks(blocks) => blocks.read_onto(&mut texels, first..last, width)?,
            }

            let from = wanted.start.max(first);

            each(
                from,
                &mut texels[(from - first) * width..(end.min(last) - first) * width],
            )?;
            first = last;
        }

        Ok(())
    }

    pub fn lit_rows(
        &self,
        wanted: Range<usize>,
        mut each: impl FnMut(usize, &mut [Texel]) -> Result<()>,
    ) -> Result<()> {
        let into = way_into_the_working_space(self.primaries, self.coded)?;

        self.rows(wanted, |first, rows| {
            rows.par_chunks_mut(self.width as usize).for_each(|row| {
                for texel in row {
                    *texel = in_the_working_space(into, *texel);
                }
            });

            each(first, rows)
        })
    }
}
