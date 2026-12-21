use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};

use laurus_asset::{decoded, files};
use laurus_core::span;
use laurus_platform::Size;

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

pub struct Levels {
    pub size: Size,
    pub levels: Vec<Vec<[u8; 4]>>,
}

pub struct Come {
    pub file: String,
    pub picture: Result<Levels>,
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

fn covered(pixel: [u8; 4]) -> [u8; 4] {
    let [red, green, blue, alpha] = pixel;
    let times = |part: u8| ((part as u32 * alpha as u32 + 127) / 255) as u8;

    [times(red), times(green), times(blue), alpha]
}

fn halved(pixels: &[[u8; 4]], size: Size) -> (Vec<[u8; 4]>, Size) {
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
        let mut sum = [0_u32; 4];
        let mut count = 0;

        for row in spans(y, smaller.height, size.height) {
            for column in spans(x, smaller.width, size.width) {
                let pixel = pixels[row as usize * size.width as usize + column as usize];

                for (sum, part) in sum.iter_mut().zip(pixel) {
                    *sum += u32::from(part);
                }

                count += 1;
            }
        }

        sum.map(|sum| ((sum + count / 2) / count) as u8)
    };

    let held = (0..smaller.height)
        .flat_map(|y| (0..smaller.width).map(move |x| (x, y)))
        .map(|(x, y)| averaged(x, y))
        .collect();

    (held, smaller)
}

impl Levels {
    pub fn of(size: Size, pixels: &[[u8; 4]]) -> Self {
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

    pub fn read(path: PathBuf, most: Most) -> Result<Self> {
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
        let picture = decoded(&bytes).map_err(|source| Error::NotAPicture {
            path: path.clone(),
            source: Box::new(source),
        })?;

        if picture.width.max(picture.height) > most.side {
            return Err(Error::PictureTooLarge { path });
        }

        let size = Size {
            width: picture.width,
            height: picture.height,
        };

        Ok(Self::of(size, &picture.pixels))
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
                .and_then(|path| Levels::read(path, Most::OF_AN_INTERFACE));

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
