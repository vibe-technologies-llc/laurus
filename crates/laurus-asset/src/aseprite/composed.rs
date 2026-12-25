use std::{borrow::Cow, collections::BTreeMap};

use fdeflate::decompress_to_vec_bounded;
use rayon::prelude::*;

use super::{
    blend::{Blend, Pixel, both},
    scanned::{Amiss, Bound, Cel, Depth, File, Frame, Held, LayerIs, Masks, Palette, Stored},
};
use crate::{
    error::{Error, Result},
    picture::{Picture, sound},
};

const MOST_PIXELS_LAID: u64 = 1 << 26;
const MOST_PIXELS_MIXED: u64 = 1 << 28;
const BYTES_OF_A_TILE: usize = 4;
const NO_TILE: u32 = u32::MAX;
const CLEAR: Pixel = [0; 4];

struct Tiles {
    pixels: Vec<u8>,
    size: [usize; 2],
    count: usize,
    first_is_empty: bool,
}

struct Composer<'a> {
    file: &'a File<'a>,
    tilesets: BTreeMap<u32, Tiles>,
    within: BTreeMap<Option<usize>, Vec<usize>>,
}

struct Ordered {
    layer: usize,
    order: i64,
    lifted: i64,
}

struct Turned {
    number: usize,
    across: bool,
    down: bool,
    over: bool,
}

fn amiss(why: Amiss) -> Error {
    Error::AmissInAseprite { why }
}

fn within(what: Bound, pixels: u64, most: u64) -> Result<()> {
    if pixels > most {
        Err(amiss(Amiss::PastABound { what, most }))
    } else {
        Ok(())
    }
}

fn area([wide, high]: [u32; 2]) -> u64 {
    u64::from(wide) * u64::from(high)
}

impl<'a> Stored<'a> {
    fn unpacked(self, bytes: usize) -> Result<Cow<'a, [u8]>> {
        let damaged = || amiss(Amiss::DamagedPixels);

        match self {
            Self::Plainly(held) => held.get(..bytes).map(Cow::Borrowed).ok_or_else(damaged),

            Self::Deflated(held) => decompress_to_vec_bounded(held, bytes)
                .ok()
                .filter(|unpacked| unpacked.len() == bytes)
                .map(Cow::Owned)
                .ok_or_else(damaged),
        }
    }
}

impl Masks {
    fn turned(self, tile: u32) -> Turned {
        let has = |mask: u32| mask != 0 && tile & mask == mask;
        let number = (tile & self.number)
            .checked_shr(self.number.trailing_zeros())
            .unwrap_or(0);

        Turned {
            number: number as usize,
            across: has(self.across),
            down: has(self.down),
            over: has(self.over),
        }
    }
}

impl Turned {
    fn read_at(&self, [x, y]: [usize; 2], [wide, high]: [usize; 2]) -> Option<[usize; 2]> {
        let x = if self.across { wide - 1 - x } else { x };
        let y = if self.down { high - 1 - y } else { y };

        let [x, y] = if self.over { [y, x] } else { [x, y] };

        (x < wide && y < high).then_some([x, y])
    }
}

fn colour_of(
    depth: Depth,
    palette: &Palette,
    is_the_background: bool,
    bytes: &[u8],
) -> Option<Pixel> {
    match (depth, bytes) {
        (Depth::Colours, [red, green, blue, alpha]) => Some([*red, *green, *blue, *alpha]),
        (Depth::Greys, [grey, alpha]) => Some([*grey, *grey, *grey, *alpha]),

        (Depth::Indices { clear }, [index]) if is_the_background || *index != clear => {
            Some(palette[usize::from(*index)])
        }

        _ => None,
    }
}

impl<'a> Composer<'a> {
    fn within_bounds(file: &'a File<'a>, frames: usize) -> Result<Self> {
        let mut within: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();

        for (number, layer) in file.layers.iter().enumerate() {
            let around = layer.within.filter(|_| file.groups_are_mixed_apart);

            within.entry(around).or_default().push(number);
        }

        let composer = Self {
            file,
            tilesets: BTreeMap::new(),
            within,
        };

        composer.can_be_mixed(frames)?;

        Ok(composer)
    }

    fn cels_shown(&self, frames: usize) -> impl Iterator<Item = (usize, &'a Cel<'a>)> {
        self.file.frames[..frames]
            .iter()
            .flat_map(|frame| &frame.cels)
            .map(|(layer, cel)| (*layer, cel))
            .filter(|(layer, _)| self.file.layers[*layer].is_shown)
    }

    fn tilesets_shown(&self, frames: usize) -> Vec<u32> {
        let mut shown: Vec<u32> = self
            .cels_shown(frames)
            .filter_map(|(layer, _)| match self.file.layers[layer].is {
                LayerIs::Tiled { tileset } => Some(tileset),
                _ => None,
            })
            .collect();

        shown.sort_unstable();
        shown.dedup();

        shown
    }

    fn can_be_mixed(&self, frames: usize) -> Result<()> {
        let of_a_frame = area(self.file.size);
        let groups = if self.file.groups_are_mixed_apart {
            self.file
                .layers
                .iter()
                .filter(|layer| layer.is == LayerIs::Group && layer.is_shown)
                .count() as u64
        } else {
            0
        };

        let of_groups = groups
            .saturating_mul(2)
            .saturating_mul(of_a_frame)
            .saturating_mul(frames as u64);
        let of_tilesets = self
            .tilesets_shown(frames)
            .into_iter()
            .filter_map(|tileset| self.file.tilesets.get(&tileset))
            .map(|tileset| area(tileset.size).saturating_mul(u64::from(tileset.tiles)))
            .fold(0, u64::saturating_add);
        let of_cels = self
            .cels_shown(frames)
            .map(|(_, cel)| match cel.held {
                Held::Tiles { .. } => area(cel.size) + of_a_frame,
                Held::Pixels(_) | Held::Unknown { .. } => area(cel.size),
            })
            .fold(0, u64::saturating_add);

        within(
            Bound::PixelsMixed,
            of_groups
                .saturating_add(of_tilesets)
                .saturating_add(of_cels),
            MOST_PIXELS_MIXED,
        )
    }

    fn unpacks_the_tilesets(&mut self, frames: usize) -> Result<()> {
        for number in self.tilesets_shown(frames) {
            let missing = || amiss(Amiss::NoSuchTileset { tileset: number });

            let tileset = self.file.tilesets.get(&number).ok_or_else(missing)?;
            let stored = tileset.stored.ok_or_else(missing)?;
            let pixels = area(tileset.size) as usize * tileset.tiles as usize;

            self.tilesets.insert(
                number,
                Tiles {
                    pixels: stored
                        .unpacked(pixels * self.file.depth.bytes())?
                        .into_owned(),
                    size: tileset.size.map(|side| side as usize),
                    count: tileset.tiles as usize,
                    first_is_empty: tileset.first_is_empty,
                },
            );
        }

        Ok(())
    }

    fn in_order(&self, around: Option<usize>, frame: &Frame<'_>) -> Vec<Ordered> {
        let layers = self.within.get(&around).map_or(&[][..], Vec::as_slice);
        let mut ordered: Vec<Ordered> = layers
            .iter()
            .enumerate()
            .map(|(at, layer)| {
                let lifted = frame.cels.get(layer).map_or(0, |cel| i64::from(cel.lifted));

                Ordered {
                    layer: *layer,
                    order: at as i64 + lifted,
                    lifted,
                }
            })
            .filter(|ordered| self.file.layers[ordered.layer].is_shown)
            .collect();

        ordered.sort_by_key(|ordered| (ordered.order, ordered.lifted));

        ordered
    }

    fn mixes_a_cel(
        &self,
        (number, cel): (usize, &Cel<'_>),
        palette: &Palette,
        onto: &mut [Pixel],
    ) -> Result<()> {
        let layer = &self.file.layers[number];
        let depth = self.file.depth;
        let bytes_of_a_pixel = depth.bytes();
        let opacity = both(cel.opacity, layer.opacity);

        let blend = Blend::of(layer.blend)
            .unwrap_or(Blend::Normal)
            .within(depth);

        let [wide, high] = cel.size.map(|side| side as usize);

        if wide == 0 || high == 0 {
            return Ok(());
        }

        let mut mixes = |[x, y]: [usize; 2], bytes: &[u8]| {
            if let Some(colour) = colour_of(depth, palette, layer.is_the_background, bytes) {
                let under = &mut onto[y * self.file.size[0] as usize + x];

                *under = blend.mixes(*under, colour, opacity);
            }
        };

        match cel.held {
            Held::Unknown { .. } => {}

            Held::Pixels(stored) => {
                let pixels = stored.unpacked(wide * high * bytes_of_a_pixel)?;
                let [across, down] = self.seen_of(cel.at, [wide, high]);

                for y in down {
                    for x in across.clone() {
                        let [within_x, within_y] = from_its_corner([x, y], cel.at);

                        let from = (within_y * wide + within_x) * bytes_of_a_pixel;

                        mixes([x, y], &pixels[from..from + bytes_of_a_pixel]);
                    }
                }
            }

            Held::Tiles { masks, stored, .. } => {
                let LayerIs::Tiled { tileset } = layer.is else {
                    return Ok(());
                };
                let tiles = &self.tilesets[&tileset];
                let laid = stored.unpacked(wide * high * BYTES_OF_A_TILE)?;
                let (laid, _) = laid.as_chunks::<BYTES_OF_A_TILE>();
                let [tile_wide, tile_high] = tiles.size;

                let [across, down] = self.seen_of(cel.at, [wide * tile_wide, high * tile_high]);

                for y in down {
                    for x in across.clone() {
                        let [within_x, within_y] = from_its_corner([x, y], cel.at);

                        let tile = laid[within_y / tile_high * wide + within_x / tile_wide];

                        if let Some(from) = tiles.texel(
                            (u32::from_le_bytes(tile), masks),
                            [within_x % tile_wide, within_y % tile_high],
                        ) {
                            let from = from * bytes_of_a_pixel;

                            mixes([x, y], &tiles.pixels[from..from + bytes_of_a_pixel]);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn seen_of(&self, at: [i32; 2], size: [usize; 2]) -> [std::ops::Range<usize>; 2] {
        [0, 1].map(|axis| {
            let from = i64::from(at[axis]);
            let whole = i64::from(self.file.size[axis]);

            let to = (from + size[axis] as i64).clamp(0, whole);

            from.clamp(0, to) as usize..to as usize
        })
    }

    fn mixes_those_within(
        &self,
        around: Option<usize>,
        frame: &Frame<'_>,
        onto: &mut [Pixel],
    ) -> Result<()> {
        for Ordered { layer: number, .. } in self.in_order(around, frame) {
            let layer = &self.file.layers[number];

            if layer.is == LayerIs::Group {
                if !self.file.groups_are_mixed_apart {
                    continue;
                }

                let mut apart = vec![CLEAR; onto.len()];
                let blend = Blend::of(layer.blend)
                    .unwrap_or(Blend::Normal)
                    .within(self.file.depth);

                self.mixes_those_within(Some(number), frame, &mut apart)?;

                for (under, over) in onto.iter_mut().zip(apart) {
                    *under = blend.mixes(*under, over, layer.opacity);
                }
            } else if let Some(cel) = frame.cels.get(&number) {
                self.mixes_a_cel((number, cel), &frame.palette, onto)?;
            }
        }

        Ok(())
    }

    fn frame(&self, frame: &Frame<'_>) -> Result<Vec<Pixel>> {
        let mut mixed = vec![CLEAR; area(self.file.size) as usize];

        self.mixes_those_within(None, frame, &mut mixed)?;

        Ok(mixed)
    }
}

fn from_its_corner(at: [usize; 2], corner: [i32; 2]) -> [usize; 2] {
    [0, 1].map(|axis| (at[axis] as i64 - i64::from(corner[axis])) as usize)
}

impl Tiles {
    fn texel(&self, (tile, masks): (u32, Masks), at: [usize; 2]) -> Option<usize> {
        let turned = masks.turned(tile);

        let is_empty = if self.first_is_empty {
            turned.number == 0
        } else {
            tile == NO_TILE
        };

        if is_empty || turned.number >= self.count {
            return None;
        }

        let [wide, high] = self.size;
        let [x, y] = turned.read_at(at, self.size)?;

        Some((turned.number * high + y) * wide + x)
    }
}

struct Laying<'a> {
    composer: Composer<'a>,
    shown: usize,
    size: [u32; 2],
}

impl<'a> Laying<'a> {
    fn of(file: &'a File<'a>, [columns, rows]: [u32; 2]) -> Result<Self> {
        let [wide, high] = file.size;

        let size = [wide.saturating_mul(columns), high.saturating_mul(rows)];
        let shown = file.frames.len().min(columns as usize * rows as usize);

        sound(size[0], size[1])?;
        within(Bound::PixelsLaid, area(size), MOST_PIXELS_LAID)?;

        Ok(Self {
            composer: Composer::within_bounds(file, shown)?,
            shown,
            size,
        })
    }
}

pub fn can_be_laid(file: &File<'_>, grid: [u32; 2]) -> Result<()> {
    Laying::of(file, grid).map(|_| ())
}

pub fn laid(file: &File<'_>, grid: [u32; 2]) -> Result<Picture> {
    let [wide, high] = file.size;
    let [columns, rows] = grid.map(|along| along.max(1));

    let Laying {
        mut composer,
        shown,
        size: [width, height],
    } = Laying::of(file, [columns, rows])?;

    composer.unpacks_the_tilesets(shown)?;

    let mut pixels = vec![CLEAR; area([width, height]) as usize];
    let [wide, width_laid] = [wide, width].map(|side| side as usize);

    pixels
        .par_chunks_mut(width_laid * high as usize)
        .zip(file.frames[..shown].par_chunks(columns as usize))
        .try_for_each(|(band, frames)| {
            for (column, frame) in frames.iter().enumerate() {
                let mixed = composer.frame(frame)?;

                for (row, from) in band
                    .chunks_exact_mut(width_laid)
                    .zip(mixed.chunks_exact(wide))
                {
                    row[column * wide..][..wide].copy_from_slice(from);
                }
            }

            Ok(())
        })?;

    Ok(Picture {
        width,
        height,
        pixels,
    })
}
