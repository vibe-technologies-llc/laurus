use super::{Misdrawn, Sound};
use crate::picture::{LONGEST_SIDE, Picture};

pub const APART: u32 = 8;

const SPARE: f64 = 1.1;
const EVEN: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Atlas {
    pub size: [u32; 2],
    pub places: Vec<[u32; 2]>,
}

pub struct Cutting<'a> {
    pub picture: &'a Picture,
    pub area: [u32; 4],
}

const fn with_its_edge(side: u32) -> u32 {
    side.saturating_add(2 * APART)
}

pub fn seen_in(picture: &Picture, [left, top, wide, high]: [u32; 4]) -> Option<[u32; 4]> {
    let mut seen: Option<[u32; 4]> = None;

    for down in top..top + high {
        let row = &picture.pixels[(down * picture.width + left) as usize..][..wide as usize];
        let is_seen = |texel: &[u8; 4]| texel[3] != 0;

        let (Some(first), Some(last)) =
            (row.iter().position(is_seen), row.iter().rposition(is_seen))
        else {
            continue;
        };

        let [first, last] = [first, last].map(|across| left + across as u32);

        seen = Some(
            seen.map_or([first, down, last, down], |[from, above, to, _]| {
                [from.min(first), above, to.max(last), down]
            }),
        );
    }

    seen.map(|[from, above, to, below]| [from, above, to - from + 1, below - above + 1])
}

impl Atlas {
    pub fn of(sizes: &[[u32; 2]]) -> Sound<Self> {
        let too_large = || Misdrawn::TooLarge { most: LONGEST_SIDE };

        let covered: f64 = sizes
            .iter()
            .map(|size| size.map(|side| f64::from(with_its_edge(side))))
            .map(|[wide, high]| wide * high)
            .sum();
        let widest = sizes.iter().map(|[wide, _]| with_its_edge(*wide)).max();

        let across = ((covered * SPARE).sqrt().ceil() as u32)
            .max(widest.unwrap_or(1))
            .next_multiple_of(EVEN);

        if across > LONGEST_SIDE {
            return Err(too_large());
        }

        let mut tallest_first: Vec<usize> = (0..sizes.len()).collect();

        tallest_first.sort_by_key(|at| std::cmp::Reverse(sizes[*at][1]));

        let mut places = vec![[0; 2]; sizes.len()];
        let [mut left, mut top, mut row] = [0_u32; 3];

        for at in tallest_first {
            let [wide, high] = sizes[at].map(with_its_edge);

            if left + wide > across {
                left = 0;
                top += row;
                row = 0;
            }

            places[at] = [left + APART, top + APART];
            left += wide;
            row = row.max(high);

            if top.saturating_add(row) > LONGEST_SIDE {
                return Err(too_large());
            }
        }

        Ok(Self {
            size: [across, (top + row).next_multiple_of(EVEN)],
            places,
        })
    }

    pub fn drawn<'a>(
        &self,
        cuttings: impl IntoIterator<Item = Option<Cutting<'a>>>,
        blank: [u8; 4],
    ) -> Picture {
        let [width, height] = self.size;

        let mut pixels = vec![blank; width as usize * height as usize];

        for (place, cutting) in self.places.iter().zip(cuttings) {
            let Some(Cutting {
                picture,
                area: [left, top, wide, high],
            }) = cutting
            else {
                continue;
            };

            for down in 0..with_its_edge(high) {
                let from = top + down.saturating_sub(APART).min(high - 1);
                let to = place[1] - APART + down;

                for along in 0..with_its_edge(wide) {
                    let across = left + along.saturating_sub(APART).min(wide - 1);
                    let at = to as usize * width as usize + (place[0] - APART + along) as usize;

                    pixels[at] = picture.pixels[(from * picture.width + across) as usize];
                }
            }
        }

        Picture {
            width,
            height,
            pixels,
        }
    }
}
