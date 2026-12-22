use std::{
    array,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};

use half::f16;
use laurus_asset::{Coloured, files, misread_of};
use laurus_color::{ColoursIn, Transfer};
use laurus_core::span;
use laurus_platform::Size;
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    roots::Roots,
};

#[derive(Clone, Copy, Debug)]
pub struct Most {
    pub bytes: u64,
    pub side: u32,
}

impl Most {
    const OF_AN_INTERFACE: Self = Self {
        bytes: 1 << 28,
        side: 8192,
    };
}

pub struct Levels<Part> {
    pub size: Size,
    pub levels: Vec<Vec<[Part; 4]>>,
}

pub enum Held {
    Bytes(Levels<u8>),
    PastBt709(Levels<f32>),
}

pub struct Come {
    pub file: String,
    pub picture: Result<Held>,
    era: u64,
}

pub struct Bringing {
    era: u64,
    coming: usize,
    send: Sender<Come>,
    come: Receiver<Come>,
}

impl Default for Bringing {
    fn default() -> Self {
        let (send, come) = channel();

        Self {
            era: 0,
            coming: 0,
            send,
            come,
        }
    }
}

pub trait Part: Copy {
    fn covered(self, alpha: Self) -> Self;
    fn averaged(parts: impl ExactSizeIterator<Item = Self>) -> Self;
}

impl Part for u8 {
    fn covered(self, alpha: Self) -> Self {
        ((u32::from(self) * u32::from(alpha) + 127) / 255) as Self
    }

    fn averaged(parts: impl ExactSizeIterator<Item = Self>) -> Self {
        let count = parts.len() as u32;

        ((parts.map(u32::from).sum::<u32>() + count / 2) / count) as Self
    }
}

impl Part for f32 {
    fn covered(self, alpha: Self) -> Self {
        self * alpha
    }

    fn averaged(parts: impl ExactSizeIterator<Item = Self>) -> Self {
        let count = parts.len() as Self;

        parts.sum::<Self>() / count
    }
}

fn covered<P: Part>([red, green, blue, alpha]: [P; 4]) -> [P; 4] {
    [
        red.covered(alpha),
        green.covered(alpha),
        blue.covered(alpha),
        alpha,
    ]
}

fn halved<P: Part>(pixels: &[[P; 4]], size: Size) -> (Vec<[P; 4]>, Size) {
    let smaller = Size {
        width: (size.width / 2).max(1),
        height: (size.height / 2).max(1),
    };

    let spans = |at: u32, of: u32, from: u32| {
        let start = at * from / of;
        let end = ((at + 1) * from).div_ceil(of).max(start + 1);

        start..end
    };

    let averaged = |x: u32, y: u32| {
        let (rows, columns) = (
            spans(y, smaller.height, size.height),
            spans(x, smaller.width, size.width),
        );
        let across = columns.len();

        let count = rows.len() * across;

        array::from_fn(|part| {
            P::averaged((0..count).map(|nth| {
                let row = rows.start as usize + nth / across;
                let column = columns.start as usize + nth % across;

                pixels[row * size.width as usize + column][part]
            }))
        })
    };

    let held = (0..smaller.height)
        .flat_map(|y| (0..smaller.width).map(move |x| (x, y)))
        .map(|(x, y)| averaged(x, y))
        .collect();

    (held, smaller)
}

fn beyond_bt709(colours: ColoursIn, pixels: &[[u8; 4]]) -> Vec<[f32; 4]> {
    let lit: [f64; 256] = array::from_fn(|step| Transfer::Srgb.decoded(step as f64 / 255.0));
    let into_bt709 = colours.into_bt709();

    pixels
        .par_iter()
        .map(|[red, green, blue, alpha]| {
            let light = [red, green, blue].map(|part| lit[usize::from(*part)]);
            let [red, green, blue] =
                (into_bt709 * light).map(|part| Transfer::Srgb.encoded(part) as f32);

            [red, green, blue, f32::from(*alpha) / 255.0]
        })
        .collect()
}

impl Levels<f32> {
    pub fn as_halves(&self) -> Vec<Vec<u8>> {
        self.levels
            .iter()
            .map(|level| {
                level
                    .as_flattened()
                    .iter()
                    .flat_map(|part| f16::from_f32(*part).to_ne_bytes())
                    .collect()
            })
            .collect()
    }
}

impl Held {
    pub const fn size(&self) -> Size {
        match self {
            Self::Bytes(levels) => levels.size,
            Self::PastBt709(levels) => levels.size,
        }
    }

    pub fn read(path: PathBuf) -> Result<Self> {
        let (size, Coloured { picture, colours }) = seen(path, Most::OF_AN_INTERFACE)?;

        Ok(match colours {
            ColoursIn::Bt709 => Self::Bytes(Levels::of(size, &picture.pixels)),

            ColoursIn::DisplayP3 | ColoursIn::Working => {
                Self::PastBt709(Levels::of(size, &beyond_bt709(colours, &picture.pixels)))
            }
        })
    }
}

pub fn seen(path: PathBuf, most: Most) -> Result<(Size, Coloured)> {
    let bytes = files::bytes_of(&path)
        .and_then(|bytes| {
            if bytes > most.bytes {
                Ok(None)
            } else {
                files::read(&path).map(Some)
            }
        })
        .map_err(|source| Error::ReadingAPicture {
            path: path.clone(),
            source,
        })?
        .ok_or_else(|| Error::PictureTooLarge { path: path.clone() })?;

    if let Some(why) = misread_of(&bytes) {
        tracing::warn!(
            why = &why as &dyn std::error::Error,
            picture = %path.display(),
            "what a picture says of its colours is not understood, and it is read as sRGB"
        );
    }

    let coloured = Coloured::seen_in(&bytes).map_err(|source| Error::NotAPicture {
        path: path.clone(),
        source: Box::new(source),
    })?;
    let size = Size {
        width: coloured.picture.width,
        height: coloured.picture.height,
    };

    if size.width.max(size.height) > most.side {
        return Err(Error::PictureTooLarge { path });
    }

    Ok((size, coloured))
}

impl<P: Part> Levels<P> {
    pub fn of(size: Size, pixels: &[[P; 4]]) -> Self {
        let mut levels = vec![pixels.iter().copied().map(covered).collect::<Vec<_>>()];
        let mut left = size;

        while (left.width > 1 || left.height > 1)
            && let Some(last) = levels.last()
        {
            let (smaller, its_size) = halved(last, left);

            levels.push(smaller);
            left = its_size;
        }

        Self { size, levels }
    }
}

impl Bringing {
    pub const fn starts_over(&mut self) {
        self.era += 1;
        self.coming = 0;
    }

    pub fn brings(&mut self, roots: &Arc<Roots>, file: String, kept_at: Option<PathBuf>) {
        let send = self.send.clone();
        let roots = Arc::clone(roots);
        let era = self.era;

        self.coming += 1;

        rayon::spawn(move || {
            let _reads = span("read a picture");
            let picture = kept_at
                .map_or_else(|| roots.found(&file), Ok)
                .and_then(Held::read);

            drop(send.send(Come { file, picture, era }));
        });
    }

    pub fn have_come(&mut self) -> Vec<Come> {
        let era = self.era;
        let come: Vec<Come> = self
            .come
            .try_iter()
            .filter(|come| come.era == era)
            .collect();

        self.coming -= come.len();

        come
    }

    pub fn waits_for_one(&mut self) -> Option<Come> {
        while self.coming > 0 {
            let come = self.come.recv().ok()?;

            if come.era == self.era {
                self.coming -= 1;

                return Some(come);
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::Levels;

    #[test]
    fn a_picture_is_halved_to_a_single_pixel_and_what_is_clear_lends_no_colour() {
        let size = Size {
            width: 4,
            height: 3,
        };
        let mut pixels = vec![[255, 0, 0, 255]; 12];

        for row in pixels.as_chunks_mut::<4>().0 {
            row[2] = [0, 255, 0, 0];
            row[3] = [0, 255, 0, 0];
        }

        let held = Levels::of(size, &pixels);
        let lengths: Vec<usize> = held.levels.iter().map(Vec::len).collect();

        assert_eq!(lengths, [12, 2, 1]);
        assert_eq!(held.levels[1], [[255, 0, 0, 255], [0; 4]]);
        assert_eq!(held.levels[2], [[128, 0, 0, 128]]);
    }
}
