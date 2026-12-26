pub(crate) mod apart;
mod bumps;
mod unfolded;

use std::{borrow::Cow, io::Cursor, ops::Range};

use laurus_color::{ColoursIn, Transfer};
use laurus_core::{Coding, span};
use rayon::prelude::*;

pub(crate) use self::apart::{Unread, packed_after, read, with_levels_read_apart};
use self::bumps::Leans;
pub use self::{
    apart::{Levels, Since},
    bumps::{Bumps, FinishTimes, Over},
    unfolded::Cover,
};
use crate::{
    aseprite::{is_aseprite, laid_in},
    block,
    cells::{Cells, Laid, ReadAs, Tags, laid_out},
    dds,
    error::{Error, Result},
    ktx2::{self, Held},
    loose_sheet::LooseSheet,
    picture::{Coloured, Picture, decoded, size_of_a_picture},
    stored::Kind,
    tailored::Tailored,
};

const ACROSS_AND_DOWN_IN_A_DDS: [usize; 2] = [16, 12];
const ACROSS_AND_DOWN_IN_A_KTX2: [usize; 2] = [20, 24];
const LEVELS_AT_ONCE: usize = 1 << 12;
const LEAST_WEIGHT_OF_A_TEXEL: f32 = 1e-3;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Colour,
    CutColour { below: u8 },
    Normal,
    RoughnessAndMetalness,
    Occlusion,
    Data,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    pub coding: Coding,
    pub width: u32,
    pub height: u32,
    pub levels: Vec<Vec<u8>>,
    pub laid: Option<Laid>,
    pub colours: ColoursIn,
}

pub(crate) struct Level {
    pub width: u32,
    pub height: u32,
    pub texels: Vec<[f32; 4]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) most_across: Option<u32>,
    pub(crate) turns_green: bool,
    pub(crate) as_numbers: Option<bool>,
    pub(crate) unpacked: bool,
}

impl Asked {
    pub(crate) const NOTHING: Self = Self {
        most_across: None,
        turns_green: false,
        as_numbers: None,
        unpacked: false,
    };

    pub(crate) fn of(says: Tailored, read_as: ReadAs, source: &[u8], is_loose: bool) -> Self {
        let is_wider = |most: u32| longest_side_of(source).is_none_or(|side| side > most);

        Self {
            most_across: says
                .most_across
                .filter(|most| !is_loose && read_as.cells == Cells::Whole && is_wider(*most)),
            turns_green: says.turns_green == Some(true) && read_as.role == Role::Normal,
            as_numbers: match (read_as.role, says.as_numbers) {
                (Role::Colour | Role::CutColour { .. }, Some(true)) => Some(true),
                (Role::Data, Some(false)) => Some(false),
                _ => None,
            },
            unpacked: says.packs == Some(false),
        }
    }

    pub(crate) const fn does_nothing(self) -> bool {
        self.most_across.is_none()
            && !self.turns_green
            && self.as_numbers.is_none()
            && !self.unpacked
    }

    pub(crate) const fn is_only_held_to(self) -> Option<u32> {
        if !self.turns_green && self.as_numbers.is_none() && !self.unpacked {
            self.most_across
        } else {
            None
        }
    }

    pub(crate) const fn is_a_colour(self, role: Role) -> bool {
        match (role, self.as_numbers) {
            (Role::Colour | Role::CutColour { .. }, Some(true)) => false,
            (Role::Data, Some(false)) => true,
            (Role::Colour | Role::CutColour { .. }, _) => true,
            _ => false,
        }
    }

    pub(crate) const fn tags(self, read_as: ReadAs) -> Tags {
        if self.is_a_colour(read_as.role) {
            read_as.tags
        } else {
            Tags::PassedOver
        }
    }

    pub(crate) const fn coding(self, role: Role) -> Coding {
        let is_colour = self.is_a_colour(role);

        match (role, self.unpacked) {
            (_, false) if is_colour => Coding::FourCurvedChannelBlocks,
            (_, true) if is_colour => Coding::FourCurvedBytes,

            (Role::Normal | Role::RoughnessAndMetalness | Role::Occlusion, false) => {
                Coding::TwoChannelBlocks
            }

            (Role::Colour | Role::CutColour { .. } | Role::Data, false) => {
                Coding::FourChannelBlocks
            }

            (_, true) => Coding::FourBytes,
        }
    }

    pub(crate) const fn coding_of_blocks(self, role: Role, given: Coding) -> Coding {
        match (self.is_a_colour(role), given) {
            (true, Coding::FourChannelBlocks) => Coding::FourCurvedChannelBlocks,
            (false, Coding::FourCurvedChannelBlocks) => Coding::FourChannelBlocks,
            (_, given) => given,
        }
    }
}

impl Texture {
    pub fn least_alpha(&self) -> u8 {
        let texels = self.levels.first().map_or(&[][..], Vec::as_slice);

        match self.coding {
            Coding::FourBytes | Coding::FourCurvedBytes => texels
                .as_chunks::<4>()
                .0
                .par_iter()
                .map(|texel| texel[3])
                .min()
                .unwrap_or(0),

            Coding::TwoChannelBlocks | Coding::SharedExponent | Coding::LightBlocks => u8::MAX,

            Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks => texels
                .as_chunks::<{ block::BYTES }>()
                .0
                .par_iter()
                .map(block::least_alpha)
                .min()
                .unwrap_or(0),
        }
    }
}

impl Role {
    pub const fn tag(self) -> [u8; 2] {
        match self {
            Self::Colour => [0, 0],
            Self::CutColour { below } => [1, below],
            Self::Normal => [2, 0],
            Self::RoughnessAndMetalness => [3, 0],
            Self::Occlusion => [4, 0],
            Self::Data => [5, 0],
        }
    }

    #[cfg(test)]
    const fn coding(self) -> Coding {
        Asked::NOTHING.coding(self)
    }

    fn opened_as(self, is_colour: bool, pixel: [u8; 4], curve: &[f32; 256]) -> [f32; 4] {
        let plain = pixel.map(|part| f32::from(part) / 255.0);

        match self {
            _ if is_colour => [
                curve[usize::from(pixel[0])],
                curve[usize::from(pixel[1])],
                curve[usize::from(pixel[2])],
                plain[3],
            ],

            Self::Normal => [
                plain[0] * 2.0 - 1.0,
                plain[1] * 2.0 - 1.0,
                plain[2] * 2.0 - 1.0,
                1.0,
            ],

            Self::RoughnessAndMetalness => [plain[1], plain[2], 0.0, 1.0],
            Self::Occlusion => [plain[0], 0.0, 0.0, 1.0],
            Self::Colour | Self::CutColour { .. } | Self::Data => plain,
        }
    }

    #[cfg(test)]
    fn opened(self, pixel: [u8; 4], curve: &[f32; 256]) -> [f32; 4] {
        self.opened_as(Asked::default().is_a_colour(self), pixel, curve)
    }

    fn closed_as(self, coding: Coding, is_colour: bool, texel: [f32; 4]) -> [u8; 4] {
        let stepped = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;

        match self {
            _ if is_colour => {
                let curved =
                    |part: f32| stepped(Transfer::Srgb.encoded(f64::from(part.max(0.0))) as f32);

                [
                    curved(texel[0]),
                    curved(texel[1]),
                    curved(texel[2]),
                    stepped(texel[3]),
                ]
            }

            Self::Normal => {
                let length = (texel[0] * texel[0] + texel[1] * texel[1] + texel[2] * texel[2])
                    .sqrt()
                    .max(f32::MIN_POSITIVE);
                let out = if coding == Coding::FourBytes {
                    stepped(texel[2] / length * 0.5 + 0.5)
                } else {
                    0
                };

                [
                    stepped(texel[0] / length * 0.5 + 0.5),
                    stepped(texel[1] / length * 0.5 + 0.5),
                    out,
                    255,
                ]
            }

            Self::RoughnessAndMetalness if coding == Coding::FourBytes => {
                [0, stepped(texel[0]), stepped(texel[1]), 255]
            }

            Self::RoughnessAndMetalness | Self::Occlusion => {
                [stepped(texel[0]), stepped(texel[1]), 0, 255]
            }

            Self::Colour | Self::CutColour { .. } | Self::Data => texel.map(stepped),
        }
    }

    #[cfg(test)]
    fn closed(self, texel: [f32; 4]) -> [u8; 4] {
        self.closed_as(self.coding(), Asked::default().is_a_colour(self), texel)
    }
}

pub(crate) fn reach(at: u32, of: u32, from: u32) -> impl Iterator<Item = (u32, f32)> + Clone {
    let scale = from as f32 / of as f32;
    let (start, end) = (at as f32 * scale, (at + 1) as f32 * scale);
    let last = (end.ceil() as u32).min(from);

    (start.floor() as u32..last).filter_map(move |texel| {
        let weight = (end.min((texel + 1) as f32) - start.max(texel as f32)).max(0.0);

        (weight > 1e-4).then_some((texel, weight))
    })
}

impl Level {
    fn at(&self, x: u32, y: u32) -> [f32; 4] {
        self.texels[y as usize * self.width as usize + x as usize]
    }
}

fn averaged_rows(
    (width, height): (u32, u32),
    (to_width, to_height): (u32, u32),
    by_alpha: bool,
    rows: Range<u32>,
    texel: impl Fn(u32, u32) -> [f32; 4] + Sync,
) -> Vec<[f32; 4]> {
    rows.into_par_iter()
        .flat_map_iter(|y| {
            let texel = &texel;
            let down = reach(y, to_height, height);

            (0..to_width).map(move |x| {
                let mut sum = [0.0; 4];
                let mut all = 0.0;
                let mut weighed = 0.0;

                for (from_y, tall) in down.clone() {
                    for (from_x, wide) in reach(x, to_width, width) {
                        let texel = texel(from_x, from_y);
                        let area = tall * wide;

                        let weight = if by_alpha {
                            area * texel[3].max(LEAST_WEIGHT_OF_A_TEXEL)
                        } else {
                            area
                        };

                        sum[0] += texel[0] * weight;
                        sum[1] += texel[1] * weight;
                        sum[2] += texel[2] * weight;
                        sum[3] += texel[3] * area;
                        weighed += weight;
                        all += area;
                    }
                }

                [
                    sum[0] / weighed,
                    sum[1] / weighed,
                    sum[2] / weighed,
                    sum[3] / all,
                ]
            })
        })
        .collect()
}

pub(crate) fn halved_rows(
    (width, height): (u32, u32),
    by_alpha: bool,
    rows: Range<u32>,
    texel: impl Fn(u32, u32) -> [f32; 4] + Sync,
) -> Vec<[f32; 4]> {
    let half = Coding::level_of(width, height, 1);

    averaged_rows((width, height), half, by_alpha, rows, texel)
}

fn averaged(
    from: (u32, u32),
    (width, height): (u32, u32),
    by_alpha: bool,
    texel: impl Fn(u32, u32) -> [f32; 4] + Sync,
) -> Level {
    Level {
        width,
        height,
        texels: averaged_rows(from, (width, height), by_alpha, 0..height, texel),
    }
}

fn halved(
    width: u32,
    height: u32,
    by_alpha: bool,
    texel: impl Fn(u32, u32) -> [f32; 4] + Sync,
) -> Level {
    let half = Coding::level_of(width, height, 1);

    averaged((width, height), half, by_alpha, texel)
}

fn share_kept(alphas: impl Iterator<Item = u8>, below: u8) -> f64 {
    let (kept, all) = alphas.fold((0_u64, 0_u64), |(kept, all), alpha| {
        (kept + u64::from(alpha >= below), all + 1)
    });

    kept as f64 / all.max(1) as f64
}

fn keep_the_share(pixels: &mut [[u8; 4]], below: u8, share: f64) {
    let mut counts = [0_u64; 256];

    for pixel in pixels.iter() {
        counts[usize::from(pixel[3])] += 1;
    }

    let wanted = (share * pixels.len() as f64).round() as u64;
    let mut above = 0;
    let mut cut_at = 255;

    for alpha in (1..=255_usize).rev() {
        above += counts[alpha];
        cut_at = alpha;

        if above >= wanted {
            break;
        }
    }

    let scale = f32::from(below) / cut_at as f32;

    for pixel in pixels {
        pixel[3] = (f32::from(pixel[3]) * scale).round().min(255.0) as u8;
    }
}

fn texels_of_a_block(
    (width, height): (u32, u32),
    pixels: &[[u8; 4]],
    index: u32,
) -> [[u8; 4]; block::PIXELS] {
    let across = width.div_ceil(4);
    let (left, top) = (index % across * 4, index / across * 4);
    let mut block = [[0; 4]; block::PIXELS];

    for (at, pixel) in (0..).zip(&mut block) {
        let x = (left + at % 4).min(width - 1);
        let y = (top + at / 4).min(height - 1);

        *pixel = pixels[y as usize * width as usize + x as usize];
    }

    block
}

fn coded(coding: Coding, block: &[[u8; 4]; block::PIXELS]) -> [u8; block::BYTES] {
    if matches!(coding, Coding::TwoChannelBlocks) {
        block::two_channels(block)
    } else {
        block::four_channels(block)
    }
}

pub fn in_blocks(coding: Coding, width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    (0..width.div_ceil(4) * height.div_ceil(4))
        .into_par_iter()
        .with_min_len(LEVELS_AT_ONCE)
        .map_init(
            || span("code blocks"),
            |_, at| coded(coding, &texels_of_a_block((width, height), pixels, at)),
        )
        .collect::<Vec<_>>()
        .into_flattened()
}

fn stored_level(coding: Coding, width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    if coding.is_in_blocks() {
        in_blocks(coding, width, height, pixels)
    } else {
        pixels.as_flattened().to_vec()
    }
}

fn turn_green(pixels: &mut [[u8; 4]]) {
    for pixel in pixels {
        pixel[1] = 255 - pixel[1];
    }
}

fn closed(level: &Level, role: Role, coding: Coding, is_colour: bool) -> Vec<[u8; 4]> {
    level
        .texels
        .par_iter()
        .with_min_len(LEVELS_AT_ONCE)
        .map_init(
            || span("close a level"),
            |_, texel| role.closed_as(coding, is_colour, *texel),
        )
        .collect()
}

fn cooked_as(
    picture: &Picture,
    role: Role,
    asked: Asked,
    most_levels: u32,
    over: Option<Over<'_>>,
) -> Texture {
    let curve: [f32; 256] =
        std::array::from_fn(|step| Transfer::Srgb.decoded(step as f64 / 255.0) as f32);
    let is_colour = asked.is_a_colour(role);
    let coding = asked.coding(role);
    let Picture {
        width,
        height,
        ref pixels,
    } = *picture;
    let share = match role {
        Role::CutColour { below } => Some((
            below,
            share_kept(pixels.iter().map(|pixel| pixel[3]), below),
        )),

        _ => None,
    };

    let finest = {
        let texels: Cow<'_, [[u8; 4]]> = match role {
            Role::Colour | Role::CutColour { .. } | Role::Data => Cow::Borrowed(pixels),
            Role::Normal | Role::RoughnessAndMetalness | Role::Occlusion => pixels
                .par_iter()
                .map(|pixel| {
                    role.closed_as(coding, is_colour, role.opened_as(is_colour, *pixel, &curve))
                })
                .collect(),
        };

        stored_level(coding, width, height, &texels)
    };

    let mut levels = vec![finest];
    let mut level = halved(width, height, is_colour, |x, y| {
        role.opened_as(
            is_colour,
            pixels[y as usize * width as usize + x as usize],
            &curve,
        )
    });
    let mut leans = over.and_then(|over| Leans::of(over, coding));

    for _ in 1..Coding::most_levels(width, height).min(most_levels) {
        let mut pixels = closed(&level, role, coding, is_colour);

        if let Some((below, share)) = share {
            keep_the_share(&mut pixels, below, share);
        }

        if let Some(leans) = &mut leans {
            leans.widen(&mut pixels, (level.width, level.height));
        }

        levels.push(stored_level(coding, level.width, level.height, &pixels));
        level = halved(level.width, level.height, is_colour, |x, y| level.at(x, y));
    }

    Texture {
        coding,
        width,
        height,
        levels,
        laid: None,
        colours: ColoursIn::Bt709,
    }
}

#[cfg(test)]
fn cooked(picture: &Picture, role: Role, most_levels: u32, over: Option<Over<'_>>) -> Texture {
    cooked_as(picture, role, Asked::default(), most_levels, over)
}

fn cooked_in_cells(
    picture: &Picture,
    ReadAs { role, cells, .. }: ReadAs,
    asked: Asked,
    over: Option<Over<'_>>,
) -> Texture {
    match laid_out(picture, cells) {
        Some((picture, laid, levels)) => Texture {
            laid: Some(laid),
            ..cooked_as(&picture, role, asked, levels, None)
        },

        None => cooked_as(picture, role, asked, u32::MAX, over),
    }
}

fn levels_are_ours_to_make(blocks: &Texture, read_as: ReadAs, tags: Tags, asked: Asked) -> bool {
    let holds_cells = read_as.cells != Cells::Whole;
    let changes_space = tags == Tags::IntoTheWorkingSpace && blocks.colours != ColoursIn::Working;

    holds_cells || changes_space || asked.turns_green || asked.unpacked
}

pub(crate) fn is_in_blocks(bytes: &[u8]) -> bool {
    dds::is_dds(bytes) || ktx2::is_ktx2(bytes) && ktx2::holds_blocks(bytes)
}

fn number_at(bytes: &[u8], at: usize) -> Option<u32> {
    bytes
        .get(at..)?
        .first_chunk::<4>()
        .map(|number| u32::from_le_bytes(*number))
}

pub(crate) fn longest_side_of(bytes: &[u8]) -> Option<u32> {
    let [across, down] = if dds::is_dds(bytes) {
        ACROSS_AND_DOWN_IN_A_DDS
    } else if ktx2::is_ktx2(bytes) {
        ACROSS_AND_DOWN_IN_A_KTX2
    } else {
        let [width, height] = size_of_a_picture(bytes).ok()?;

        return Some(width.max(height));
    };

    Some(number_at(bytes, across)?.max(number_at(bytes, down)?))
}

fn pictured(bytes: &[u8], tags: Tags) -> Result<Coloured> {
    match tags {
        Tags::PassedOver => Ok(Coloured {
            picture: decoded(bytes)?,
            colours: ColoursIn::Bt709,
        }),

        Tags::Heeded => Coloured::of(bytes, None),
        Tags::IntoTheWorkingSpace => Coloured::of(bytes, Some(ColoursIn::Working)),
    }
}

fn held_in(bytes: &[u8], cells: Cells, tags: Tags) -> Result<Held> {
    if dds::is_dds(bytes) {
        dds::read(bytes).map(Held::Blocks)
    } else if ktx2::is_ktx2(bytes) {
        ktx2::read(bytes)
    } else if is_aseprite(bytes) {
        laid_in(bytes, cells.frames_laid()).map(|picture| {
            Held::Picture(Coloured {
                picture,
                colours: ColoursIn::Bt709,
            })
        })
    } else {
        pictured(bytes, tags).map(Held::Picture)
    }
}

const FACING_STRAIGHT_OUT: [u8; 4] = [128, 128, 255, 255];

fn clear_of(role: Role) -> [u8; 4] {
    match role {
        Role::Normal => FACING_STRAIGHT_OUT,
        Role::Colour
        | Role::CutColour { .. }
        | Role::RoughnessAndMetalness
        | Role::Occlusion
        | Role::Data => [0; 4],
    }
}

fn held_loose(
    bytes: &[u8],
    colour: &[u8],
    role: Role,
    tags: Tags,
    turns_green: bool,
) -> Result<Held> {
    let loose = LooseSheet::of_a_source(colour)?;

    if is_in_blocks(bytes) {
        return Err(Error::LooseSheetInBlocks);
    }

    let Coloured {
        mut picture,
        colours,
    } = pictured(bytes, tags)?;

    if turns_green {
        turn_green(&mut picture.pixels);
    }

    Ok(Held::Picture(Coloured {
        picture: loose.laid(&picture, clear_of(role))?,
        colours,
    }))
}

impl Texture {
    pub fn from_a_loose_sheet(
        bytes: &[u8],
        colour: &[u8],
        read_as: impl Into<ReadAs>,
    ) -> Result<Self> {
        Self::from_a_loose_sheet_as(bytes, colour, read_as, Asked::NOTHING)
    }

    pub(crate) fn from_a_loose_sheet_as(
        bytes: &[u8],
        colour: &[u8],
        read_as: impl Into<ReadAs>,
        asked: Asked,
    ) -> Result<Self> {
        let read_as = read_as.into();
        let tags = asked.tags(read_as);

        let held = held_loose(bytes, colour, read_as.role, tags, asked.turns_green)?;

        Ok(Self::of_held(
            held,
            read_as,
            tags,
            Asked {
                turns_green: false,
                ..asked
            },
            None,
        ))
    }

    pub fn from_source(bytes: &[u8], read_as: impl Into<ReadAs>) -> Result<Self> {
        Self::from_source_over(bytes, read_as, None)
    }

    pub fn from_source_over(
        bytes: &[u8],
        read_as: impl Into<ReadAs>,
        over: Option<Over<'_>>,
    ) -> Result<Self> {
        Self::from_source_as(bytes, read_as, over, Asked::NOTHING)
    }

    pub(crate) fn from_source_as(
        bytes: &[u8],
        read_as: impl Into<ReadAs>,
        over: Option<Over<'_>>,
        asked: Asked,
    ) -> Result<Self> {
        let read_as = read_as.into();
        let tags = asked.tags(read_as);

        let held = held_in(bytes, read_as.cells, tags)?;

        Ok(Self::of_held(held, read_as, tags, asked, over))
    }

    fn of_held(
        held: Held,
        read_as: ReadAs,
        tags: Tags,
        asked: Asked,
        over: Option<Over<'_>>,
    ) -> Self {
        let role = read_as.role;

        let given = match &held {
            Held::Blocks(texture)
                if matches!(read_as.cells, Cells::Adjoining(_))
                    && !asked.turns_green
                    && !asked.unpacked =>
            {
                texture
                    .levels
                    .first()
                    .cloned()
                    .zip(Some(asked.coding_of_blocks(role, texture.coding)))
            }

            Held::Blocks(_) | Held::Picture(_) => None,
        };
        let held = match held {
            Held::Blocks(texture) if levels_are_ours_to_make(&texture, read_as, tags, asked) => {
                texture
                    .unfolded_for(role)
                    .map_or(Held::Blocks(texture), Held::Picture)
            }

            held => held,
        };

        match held {
            Held::Blocks(texture) => {
                let mut texture = Self {
                    coding: asked.coding_of_blocks(role, texture.coding),
                    colours: if tags == Tags::PassedOver {
                        ColoursIn::Bt709
                    } else {
                        texture.colours
                    },
                    ..texture
                };

                if let Some(over) = over {
                    texture.widen_in_blocks(over);
                }

                texture
            }

            Held::Picture(picture) => {
                let Coloured {
                    mut picture,
                    colours,
                } = match tags {
                    Tags::PassedOver => Coloured {
                        colours: ColoursIn::Bt709,
                        ..picture
                    },

                    Tags::Heeded => picture,
                    Tags::IntoTheWorkingSpace => picture.kept_in(ColoursIn::Working),
                };

                if asked.turns_green {
                    turn_green(&mut picture.pixels);
                }

                let mut cooked = cooked_in_cells(&picture, read_as, asked, over);

                if let Some((finest, coding)) = given
                    && coding == cooked.coding
                    && tags != Tags::IntoTheWorkingSpace
                {
                    cooked.levels[0] = finest;
                }

                Self { colours, ..cooked }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn held_to(self, most: u32, role: Role) -> Self {
        self.held_to_as(most, role, Asked::default())
    }

    pub(crate) fn held_to_as(self, most: u32, role: Role, asked: Asked) -> Self {
        let has_too_few_levels = {
            let coarsest = self.levels.len().saturating_sub(1) as u32;
            let (width, height) = Coding::level_of(self.width, self.height, coarsest);

            width.max(height) > most
        };

        let whole = if has_too_few_levels
            && let Some(Coloured { picture, colours }) = self.unfolded_for(role)
        {
            Self {
                colours,
                ..cooked_as(&picture, role, asked, u32::MAX, None)
            }
        } else {
            self
        };

        whole.since(Since::SidesOf(most)).into()
    }

    pub fn packed(&self) -> Vec<u8> {
        apart::packed(self)
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        let length = bytes.len() as u64;

        apart::read(&mut Cursor::new(bytes), length, Since::Level(0))
            .map(Self::from)
            .map_err(|_| Error::Unreadable {
                kind: Kind::Texture,
            })
    }
}

const fn tag_of(coding: Coding) -> u8 {
    match coding {
        Coding::FourBytes => 0,
        Coding::FourCurvedBytes => 1,
        Coding::TwoChannelBlocks => 2,
        Coding::FourChannelBlocks => 3,
        Coding::FourCurvedChannelBlocks => 4,
        Coding::SharedExponent => 5,
        Coding::LightBlocks => 6,
    }
}

fn coding_of(tag: u8) -> Option<Coding> {
    Coding::ALL
        .into_iter()
        .find(|coding| tag_of(*coding) == tag)
}

#[cfg(test)]
mod tests {
    use laurus_core::Coding;

    use super::{
        Role, Texture, apart::tests::with_right_digests, cooked, halved, keep_the_share, share_kept,
    };
    use crate::picture::Picture;

    fn checkered(width: u32, height: u32) -> Picture {
        Picture {
            width,
            height,
            pixels: (0..width * height)
                .map(|at| {
                    if (at % width + at / width).is_multiple_of(2) {
                        [255; 4]
                    } else {
                        [0, 0, 0, 255]
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn a_checker_halves_to_the_light_it_gives_off_not_to_the_middle_code() {
        let picture = checkered(8, 8);
        let curve: [f32; 256] = std::array::from_fn(|step| step as f32 / 255.0);

        let level = halved(8, 8, true, |x, y| {
            Role::Colour.opened(picture.pixels[(y * 8 + x) as usize], &curve)
        });

        assert!(
            level
                .texels
                .iter()
                .all(|texel| (texel[0] - 0.5).abs() < 1e-6)
        );
        assert_eq!(Role::Colour.closed(level.texels[0]), [188, 188, 188, 255]);
    }

    #[test]
    fn numbers_kept_in_a_picture_halve_to_their_middle_and_colours_to_their_light() {
        let coarsest = |role: Role| {
            let texture = cooked(&checkered(8, 8), role, u32::MAX, None);
            let coarser = Texture {
                width: 4,
                height: 4,
                levels: texture.levels[1..].to_vec(),
                ..texture
            };

            coarser
                .unfolded_for(role)
                .expect("its pixels")
                .picture
                .pixels[0][0]
        };

        assert!(coarsest(Role::Data).abs_diff(128) <= 2);
        assert!(coarsest(Role::Colour).abs_diff(188) <= 2);
    }

    #[test]
    fn every_level_down_to_one_texel_is_made_whatever_the_shape() {
        for (width, height) in [(8, 8), (7, 3), (1, 5), (1, 1), (64, 2)] {
            for role in [
                Role::Colour,
                Role::CutColour { below: 128 },
                Role::Normal,
                Role::RoughnessAndMetalness,
                Role::Occlusion,
                Role::Data,
            ] {
                let texture = cooked(&checkered(width, height), role, u32::MAX, None);

                assert_eq!(
                    texture.levels.len(),
                    Coding::most_levels(width, height) as usize
                );
                assert_eq!(
                    Texture::unpacked(&texture.packed()).expect("what was packed"),
                    texture
                );
            }
        }
    }

    #[test]
    fn each_role_keeps_the_channels_it_reads_and_a_plain_value_is_not_taken_for_a_colour() {
        let picture = Picture {
            width: 4,
            height: 4,
            pixels: vec![[40, 90, 200, 255]; 16],
        };
        let kept = |role: Role| {
            let texture = cooked(&picture, role, 1, None);

            texture
                .unfolded_for(Role::Occlusion)
                .expect("its pixels")
                .picture
                .pixels[0]
        };

        let is_near = |kept: &[u8], drawn: &[u8]| {
            kept.iter()
                .zip(drawn)
                .all(|(kept, drawn)| kept.abs_diff(*drawn) <= 2)
        };

        assert!(is_near(&kept(Role::Occlusion)[..1], &[40]));
        assert!(is_near(&kept(Role::RoughnessAndMetalness)[..2], &[90, 200]));
        assert!(is_near(&kept(Role::Colour)[..3], &[40, 90, 200]));
        assert!(is_near(&kept(Role::Data)[..3], &[40, 90, 200]));
        assert_ne!(Role::Occlusion.tag(), Role::RoughnessAndMetalness.tag());
    }

    #[test]
    fn a_picture_is_cooked_to_the_same_bytes_however_many_threads_there_are() {
        let picture = Picture {
            width: 512,
            height: 512,
            pixels: (0_u32..512 * 512)
                .map(|at| {
                    at.wrapping_mul(0x9e37_79b1)
                        .rotate_left(at % 32)
                        .to_le_bytes()
                })
                .collect(),
        };
        let with = |threads: usize| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .expect("some threads")
                .install(|| cooked(&picture, Role::Colour, u32::MAX, None))
        };

        let alone = with(1);

        assert_eq!(alone, with(3));
        assert_eq!(alone, with(16));
    }

    #[test]
    fn a_coarse_level_covers_as_much_as_the_finest() {
        let mut pixels: Vec<[u8; 4]> = (0..100).map(|step| [0, 0, 0, step]).collect();

        keep_the_share(&mut pixels, 128, 0.3);

        let share = share_kept(pixels.iter().map(|pixel| pixel[3]), 128);

        assert!((share - 0.3).abs() < 0.02, "{share}");
    }

    #[test]
    fn a_texture_cut_short_or_mislabelled_is_refused() {
        let whole = cooked(&checkered(8, 8), Role::Colour, u32::MAX, None).packed();

        for length in 0..whole.len() {
            assert!(Texture::unpacked(&whole[..length]).is_err(), "{length}");
        }

        for (at, byte) in [(0, 9), (1, 1), (1, 6), (1, 8), (2, 0), (3, 255), (10, 200)] {
            let mut damaged = whole.clone();

            damaged[at] = byte;

            assert!(Texture::unpacked(&damaged).is_err(), "{at}");
            assert!(
                Texture::unpacked(&with_right_digests(&damaged)).is_err(),
                "{at}"
            );
        }
    }
}
