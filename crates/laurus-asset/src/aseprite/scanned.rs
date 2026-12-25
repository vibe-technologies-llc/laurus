use std::{collections::BTreeMap, sync::Arc};

use super::{
    Goes, MOST_FRAMES, MOST_SLICE_KEYS, MOST_SLICES, MOST_TAGS, Slice, SliceKey, Tag, blend::Blend,
};
use crate::{
    error::{Error, Result, Unsupported},
    picture::sound,
};

const BYTES_OF_THE_HEADER: usize = 128;
const MAGIC: u16 = 0xa5e0;
const MAGIC_AT: usize = 4;
const DEPTH_AT: usize = 12;
const MAGIC_OF_A_FRAME: u16 = 0xf1fa;
const LEAST_BYTES_OF_A_CHUNK: usize = 6;
const COUNTED_BY_THE_NEW_FIELD: u16 = 0xffff;
const MILLISECONDS_UNSAID: u16 = 100;
const COLOURS_UNSAID: usize = 256;
const MOST_LAYERS: usize = 4096;
const MOST_GROUPS_WITHIN_ONE_ANOTHER: usize = 32;

const LAYERS_HAVE_OPACITY: u32 = 1;
const GROUPS_ARE_MIXED_APART: u32 = 2;

const IS_SHOWN: u16 = 1;
const IS_THE_BACKGROUND: u16 = 8;
const IS_FOR_REFERENCE: u16 = 64;

const OLD_PALETTE: u16 = 0x0004;
const OLD_PALETTE_IN_SIX_BITS: u16 = 0x0011;
const LAYER: u16 = 0x2004;
const CEL: u16 = 0x2005;
const PROFILE: u16 = 0x2007;
const TAGS: u16 = 0x2018;
const PALETTE: u16 = 0x2019;
const TILESET: u16 = 0x2023;
const SLICE: u16 = 0x2022;
const SLICES_HAVE_NINE_PATCHES: u32 = 1;
const SLICES_HAVE_PIVOTS: u32 = 2;
const BYTES_OF_A_NINE_PATCH: usize = 16;
const LEAST_BYTES_OF_A_SLICE_KEY: usize = 20;

const PROFILE_OF_NONE: u16 = 0;
const PROFILE_OF_SRGB: u16 = 1;
const HAS_A_GAMMA_OF_ITS_OWN: u16 = 1;

const COLOUR_HAS_A_NAME: u16 = 1;

const TILES_ARE_ELSEWHERE: u32 = 1;
const TILES_ARE_HELD: u32 = 2;
const THE_FIRST_TILE_IS_EMPTY: u32 = 4;
const BITS_OF_A_TILE: u16 = 32;

pub type Palette = [[u8; 4]; 256];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Layers,
    GroupsWithinOneAnother,
    Frames,
    Tags,
    Slices,
    SliceKeys,
    PixelsLaid,
    PixelsMixed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Amiss {
    #[error("is cut short, or tells of more than it holds")]
    CutShort,
    #[error("has no frame where frame {frame} begins")]
    NotAFrame { frame: usize },
    #[error("holds no frame")]
    NoFrames,
    #[error("holds more than {most} of {what:?}")]
    PastABound { what: Bound, most: u64 },
    #[error("draws in frame {frame} on layer {layer}, which it does not have")]
    NoSuchLayer { frame: usize, layer: usize },
    #[error("links frame {frame} of layer {layer} to frame {to}, where nothing was drawn before")]
    LinksToNothing {
        frame: usize,
        layer: usize,
        to: usize,
    },
    #[error("lays tiles of tileset {tileset}, which it does not have")]
    NoSuchTileset { tileset: u32 },
    #[error("has a tileset {tileset} whose tiles have no size")]
    TilesOfNoSize { tileset: u32 },
    #[error("does not unpack into the pixels it says it holds")]
    DamagedPixels,
    #[error("tags frames {from} to {to} of {frames}")]
    TagsNoFrames { from: u32, to: u32, frames: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Colours,
    Greys,
    Indices { clear: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerIs {
    Drawn,
    Group,
    Tiled { tileset: u32 },
    Unknown { kind: u16 },
}

pub struct Layer {
    pub is: LayerIs,
    pub within: Option<usize>,
    pub is_shown: bool,
    pub is_the_background: bool,
    pub blend: u16,
    pub opacity: u8,
}

#[derive(Clone, Copy)]
pub enum Stored<'a> {
    Plainly(&'a [u8]),
    Deflated(&'a [u8]),
}

#[derive(Clone, Copy)]
pub struct Masks {
    pub number: u32,
    pub across: u32,
    pub down: u32,
    pub over: u32,
}

#[derive(Clone, Copy)]
pub enum Held<'a> {
    Pixels(Stored<'a>),
    Tiles {
        bits: u16,
        masks: Masks,
        stored: Stored<'a>,
    },
    Unknown {
        kind: u16,
    },
}

#[derive(Clone, Copy)]
pub struct Cel<'a> {
    pub at: [i32; 2],
    pub size: [u32; 2],
    pub opacity: u8,
    pub lifted: i32,
    pub held: Held<'a>,
}

pub struct Frame<'a> {
    pub milliseconds: u32,
    pub palette: Arc<Palette>,
    pub cels: BTreeMap<usize, Cel<'a>>,
}

#[derive(Clone, Copy)]
pub struct Tileset<'a> {
    pub tiles: u32,
    pub size: [u32; 2],
    pub first_is_empty: bool,
    pub stored: Option<Stored<'a>>,
    pub is_elsewhere: bool,
}

pub struct File<'a> {
    pub size: [u32; 2],
    pub depth: Depth,
    pub groups_are_mixed_apart: bool,
    pub layers: Vec<Layer>,
    pub frames: Vec<Frame<'a>>,
    pub tilesets: BTreeMap<u32, Tileset<'a>>,
    pub tags: Vec<Tag>,
    pub slices: Vec<Slice>,
    pub has_a_profile: bool,
}

struct Header {
    size: [u32; 2],
    frames: usize,
    depth: Depth,
    flags: u32,
    milliseconds: u16,
    colours: usize,
}

struct Bytes<'a>(&'a [u8]);

struct Scan<'a> {
    header: Header,
    file: File<'a>,
    groups: Vec<usize>,
    palette: Arc<Palette>,
    has_a_new_palette: bool,
}

fn amiss<T>(why: Amiss) -> Result<T> {
    Err(Error::AmissInAseprite { why })
}

fn past<T>(what: Bound, most: usize) -> Result<T> {
    amiss(Amiss::PastABound {
        what,
        most: most as u64,
    })
}

impl<'a> Bytes<'a> {
    fn taken(&mut self, count: usize) -> Result<&'a [u8]> {
        let Some((taken, left)) = self.0.split_at_checked(count) else {
            return amiss(Amiss::CutShort);
        };

        self.0 = left;

        Ok(taken)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut fixed = [0; N];

        fixed.copy_from_slice(self.taken(N)?);

        Ok(fixed)
    }

    fn byte(&mut self) -> Result<u8> {
        self.fixed::<1>().map(|[byte]| byte)
    }

    fn word(&mut self) -> Result<u16> {
        self.fixed().map(u16::from_le_bytes)
    }

    fn signed_word(&mut self) -> Result<i32> {
        self.fixed()
            .map(|bytes| i32::from(i16::from_le_bytes(bytes)))
    }

    fn long(&mut self) -> Result<u32> {
        self.fixed().map(u32::from_le_bytes)
    }

    fn signed_long(&mut self) -> Result<i64> {
        self.fixed()
            .map(|bytes| i64::from(i32::from_le_bytes(bytes)))
    }

    fn passes(&mut self, count: usize) -> Result<()> {
        self.taken(count).map(|_| ())
    }

    fn text(&mut self) -> Result<String> {
        let length = usize::from(self.word()?);

        self.taken(length)
            .map(|text| String::from_utf8_lossy(text).into_owned())
    }

    fn passes_a_text(&mut self) -> Result<()> {
        let length = usize::from(self.word()?);

        self.passes(length)
    }

    fn two_words(&mut self) -> Result<[u32; 2]> {
        Ok([u32::from(self.word()?), u32::from(self.word()?)])
    }
}

pub fn is_one(beginning: &[u8]) -> bool {
    let word_at = |at: usize| {
        beginning
            .get(at..at + 2)
            .map(|word| u16::from(word[0]) | u16::from(word[1]) << 8)
    };

    word_at(MAGIC_AT) == Some(MAGIC) && matches!(word_at(DEPTH_AT), Some(8 | 16 | 32))
}

pub fn size_in(bytes: &[u8]) -> Result<[u32; 2]> {
    Header::read(&mut Bytes(bytes)).map(|header| header.size)
}

impl Header {
    fn read(bytes: &mut Bytes<'_>) -> Result<Self> {
        let mut said = Bytes(bytes.taken(BYTES_OF_THE_HEADER)?);

        said.passes(6)?;

        let frames = usize::from(said.word()?);
        let size = said.two_words()?;
        let depth = said.word()?;
        let flags = said.long()?;
        let milliseconds = said.word()?;

        said.passes(8)?;

        let clear = said.byte()?;

        said.passes(3)?;

        let colours = usize::from(said.word()?);
        let pixel = [said.byte()?, said.byte()?];

        sound(size[0], size[1])?;

        let is_square = pixel.contains(&0) || pixel[0] == pixel[1];

        if !is_square {
            return Err(Error::Unsupported(Unsupported::AsepritePixels {
                wide: pixel[0],
                high: pixel[1],
            }));
        }

        if frames == 0 {
            return amiss(Amiss::NoFrames);
        }

        if frames > MOST_FRAMES {
            return past(Bound::Frames, MOST_FRAMES);
        }

        Ok(Self {
            size,
            frames,
            depth: match depth {
                8 => Depth::Indices { clear },
                16 => Depth::Greys,
                32 => Depth::Colours,

                bits => {
                    return Err(Error::Unsupported(Unsupported::AsepriteDepth { bits }));
                }
            },
            flags,
            milliseconds: if milliseconds == 0 {
                MILLISECONDS_UNSAID
            } else {
                milliseconds
            },
            colours: if colours == 0 {
                COLOURS_UNSAID
            } else {
                colours
            },
        })
    }

    fn palette(&self) -> Palette {
        let mut palette = [[0; 4]; 256];

        for colour in palette.iter_mut().take(self.colours) {
            *colour = [0, 0, 0, u8::MAX];
        }

        palette
    }
}

impl Depth {
    pub const fn bytes(self) -> usize {
        match self {
            Self::Colours => 4,
            Self::Greys => 2,
            Self::Indices { .. } => 1,
        }
    }
}

const fn out_of_six_bits(part: u8) -> u8 {
    let part = part & 0x3f;

    part << 2 | part >> 4
}

impl<'a> Scan<'a> {
    fn old_palette(&mut self, mut said: Bytes<'a>, widened: impl Fn(u8) -> u8) -> Result<()> {
        let palette = Arc::make_mut(&mut self.palette);
        let mut from = 0;

        for _ in 0..said.word()? {
            from += usize::from(said.byte()?);

            let count = match said.byte()? {
                0 => 256,
                count => usize::from(count),
            };

            for at in from..from + count {
                let [red, green, blue] = said.fixed::<3>()?.map(&widened);

                if let Some(colour) = palette.get_mut(at) {
                    *colour = [red, green, blue, u8::MAX];
                }
            }
        }

        Ok(())
    }

    fn palette(&mut self, mut said: Bytes<'a>) -> Result<()> {
        let palette = Arc::make_mut(&mut self.palette);
        let colours = said.long()? as usize;
        let [from, to] = [said.long()? as usize, said.long()? as usize];

        said.passes(8)?;

        if colours > 0 {
            palette
                .iter_mut()
                .skip(colours)
                .for_each(|gone| *gone = [0; 4]);
        }

        for at in from..=to.min(palette.len() - 1) {
            let flags = said.word()?;

            palette[at] = said.fixed()?;

            if flags & COLOUR_HAS_A_NAME != 0 {
                said.passes_a_text()?;
            }
        }

        Ok(())
    }

    fn layer(&mut self, mut said: Bytes<'a>) -> Result<()> {
        let flags = said.word()?;
        let kind = said.word()?;
        let deep = usize::from(said.word()?);

        said.passes(4)?;

        let blend = said.word()?;
        let opacity = said.byte()?;

        said.passes(3)?;
        said.passes_a_text()?;

        let is = match kind {
            0 => LayerIs::Drawn,
            1 => LayerIs::Group,

            2 => LayerIs::Tiled {
                tileset: said.long()?,
            },

            kind => LayerIs::Unknown { kind },
        };

        if self.file.layers.len() == MOST_LAYERS {
            return past(Bound::Layers, MOST_LAYERS);
        }

        self.groups.truncate(deep);

        let number = self.file.layers.len();
        let within = self.groups.last().copied();
        let is_the_background = flags & IS_THE_BACKGROUND != 0;
        let is_mixed =
            !is_the_background && (is != LayerIs::Group || self.file.groups_are_mixed_apart);
        let has_opacity = is_mixed && self.header.flags & LAYERS_HAVE_OPACITY != 0;

        if is == LayerIs::Group {
            if self.groups.len() == MOST_GROUPS_WITHIN_ONE_ANOTHER {
                return past(
                    Bound::GroupsWithinOneAnother,
                    MOST_GROUPS_WITHIN_ONE_ANOTHER,
                );
            }

            self.groups.push(number);
        }

        self.file.layers.push(Layer {
            is,
            within,
            is_shown: flags & IS_SHOWN != 0
                && flags & IS_FOR_REFERENCE == 0
                && within.is_none_or(|group| self.file.layers[group].is_shown),
            is_the_background,
            blend: if is_mixed { blend } else { 0 },
            opacity: if has_opacity { opacity } else { u8::MAX },
        });

        Ok(())
    }

    fn cel(&mut self, mut said: Bytes<'a>, frame: &mut Frame<'a>) -> Result<()> {
        let number = self.file.frames.len();
        let layer = usize::from(said.word()?);
        let at = [said.signed_word()?, said.signed_word()?];
        let opacity = said.byte()?;
        let kind = said.word()?;
        let lifted = said.signed_word()?;

        said.passes(5)?;

        if self
            .file
            .layers
            .get(layer)
            .is_none_or(|layer| layer.is == LayerIs::Group)
        {
            return amiss(Amiss::NoSuchLayer {
                frame: number,
                layer,
            });
        }

        let (size, held) = match kind {
            0 => (said.two_words()?, Held::Pixels(Stored::Plainly(said.0))),

            1 => {
                let to = usize::from(said.word()?);
                let linked = self
                    .file
                    .frames
                    .get(to)
                    .and_then(|frame| frame.cels.get(&layer));

                let Some(linked) = linked else {
                    return amiss(Amiss::LinksToNothing {
                        frame: number,
                        layer,
                        to,
                    });
                };

                (linked.size, linked.held)
            }

            2 => (said.two_words()?, Held::Pixels(Stored::Deflated(said.0))),

            3 => {
                let size = said.two_words()?;
                let bits = said.word()?;
                let masks = Masks {
                    number: said.long()?,
                    across: said.long()?,
                    down: said.long()?,
                    over: said.long()?,
                };

                said.passes(10)?;

                (
                    size,
                    Held::Tiles {
                        bits,
                        masks,
                        stored: Stored::Deflated(said.0),
                    },
                )
            }

            kind => ([0; 2], Held::Unknown { kind }),
        };

        frame.cels.insert(
            layer,
            Cel {
                at,
                size,
                opacity,
                lifted,
                held,
            },
        );

        Ok(())
    }

    fn profile(&mut self, mut said: Bytes<'a>) -> Result<()> {
        let kind = said.word()?;
        let flags = said.word()?;

        let is_known = kind == PROFILE_OF_NONE
            || kind == PROFILE_OF_SRGB && flags & HAS_A_GAMMA_OF_ITS_OWN == 0;

        self.file.has_a_profile |= !is_known;

        Ok(())
    }

    fn tags(&mut self, mut said: Bytes<'a>) -> Result<()> {
        let count = usize::from(said.word()?);
        let frames = self.header.frames as u32;

        said.passes(8)?;

        if self.file.tags.len() + count > MOST_TAGS {
            return past(Bound::Tags, MOST_TAGS);
        }

        for _ in 0..count {
            let [from, to] = said.two_words()?;
            let goes = said.byte()?;
            let times = u32::from(said.word()?);

            said.passes(10)?;

            if from > to || to >= frames {
                return amiss(Amiss::TagsNoFrames { from, to, frames });
            }

            self.file.tags.push(Tag {
                name: said.text()?,
                from,
                to,
                goes: match goes {
                    0 => Goes::Forward,
                    1 => Goes::Backward,
                    2 => Goes::ToAndFro,
                    3 => Goes::FroAndTo,

                    way => {
                        return Err(Error::Unsupported(Unsupported::AsepriteWay { way }));
                    }
                },
                times: (times > 0).then_some(times),
            });
        }

        Ok(())
    }

    fn tileset(&mut self, mut said: Bytes<'a>) -> Result<()> {
        let number = said.long()?;
        let flags = said.long()?;
        let tiles = said.long()?;
        let size = said.two_words()?;

        said.passes(16)?;
        said.passes_a_text()?;

        if size.contains(&0) {
            return amiss(Amiss::TilesOfNoSize { tileset: number });
        }

        let is_elsewhere = flags & TILES_ARE_ELSEWHERE != 0;

        if is_elsewhere {
            said.passes(8)?;
        }

        let stored = if flags & TILES_ARE_HELD != 0 {
            let length = said.long()? as usize;

            Some(Stored::Deflated(said.taken(length)?))
        } else {
            None
        };

        self.file.tilesets.insert(
            number,
            Tileset {
                tiles,
                size,
                first_is_empty: flags & THE_FIRST_TILE_IS_EMPTY != 0,
                stored,
                is_elsewhere,
            },
        );

        Ok(())
    }

    fn slice(&mut self, mut said: Bytes<'a>) -> Result<()> {
        let count = said.long()? as usize;
        let flags = said.long()?;

        said.passes(4)?;

        let name = said.text()?;

        if self.file.slices.len() == MOST_SLICES {
            return past(Bound::Slices, MOST_SLICES);
        }

        let kept: usize = self.file.slices.iter().map(|slice| slice.keys.len()).sum();

        if count > MOST_SLICE_KEYS - kept {
            return past(Bound::SliceKeys, MOST_SLICE_KEYS);
        }

        if count > said.0.len() / LEAST_BYTES_OF_A_SLICE_KEY {
            return amiss(Amiss::CutShort);
        }

        let mut keys = Vec::with_capacity(count);

        for _ in 0..count {
            let frame = said.long()?;
            let origin = [said.signed_long()?, said.signed_long()?];
            let size = [said.long()?, said.long()?];

            if flags & SLICES_HAVE_NINE_PATCHES != 0 {
                said.passes(BYTES_OF_A_NINE_PATCH)?;
            }

            let pivot = if flags & SLICES_HAVE_PIVOTS != 0 {
                let [across, down] = [said.signed_long()?, said.signed_long()?];

                Some([origin[0] + across, origin[1] + down])
            } else {
                None
            };

            keys.push(SliceKey {
                frame,
                origin,
                size,
                pivot: pivot.filter(|_| !size.contains(&0)),
            });
        }

        keys.sort_by_key(|key| key.frame);
        self.file.slices.push(Slice { name, keys });

        Ok(())
    }

    fn chunk(&mut self, kind: u16, said: Bytes<'a>, frame: &mut Frame<'a>) -> Result<()> {
        match kind {
            OLD_PALETTE if !self.has_a_new_palette => self.old_palette(said, |part| part),

            OLD_PALETTE_IN_SIX_BITS if !self.has_a_new_palette => {
                self.old_palette(said, out_of_six_bits)
            }

            PALETTE => {
                self.has_a_new_palette = true;
                self.palette(said)
            }

            LAYER => self.layer(said),
            CEL => self.cel(said, frame),
            PROFILE => self.profile(said),
            TAGS => self.tags(said),
            TILESET => self.tileset(said),
            SLICE => self.slice(said),
            _ => Ok(()),
        }
    }

    fn frame(&mut self, bytes: &mut Bytes<'a>) -> Result<()> {
        let length = bytes.long()? as usize;
        let Some(length) = length.checked_sub(size_of::<u32>()) else {
            return amiss(Amiss::CutShort);
        };
        let mut said = Bytes(bytes.taken(length)?);

        if said.word()? != MAGIC_OF_A_FRAME {
            return amiss(Amiss::NotAFrame {
                frame: self.file.frames.len(),
            });
        }

        let before = said.word()?;
        let milliseconds = match said.word()? {
            0 => self.header.milliseconds,
            milliseconds => milliseconds,
        };

        said.passes(2)?;

        let chunks = match said.long()? {
            0 if before != COUNTED_BY_THE_NEW_FIELD => u32::from(before),
            chunks => chunks,
        };
        let mut frame = Frame {
            milliseconds: u32::from(milliseconds),
            palette: Arc::clone(&self.palette),
            cels: BTreeMap::new(),
        };

        for _ in 0..chunks {
            let length = said.long()? as usize;
            let kind = said.word()?;
            let Some(length) = length.checked_sub(LEAST_BYTES_OF_A_CHUNK) else {
                return amiss(Amiss::CutShort);
            };

            let within = Bytes(said.taken(length)?);

            self.chunk(kind, within, &mut frame)?;
        }

        frame.palette = Arc::clone(&self.palette);
        self.file.frames.push(frame);

        Ok(())
    }
}

impl<'a> File<'a> {
    pub fn read(bytes: &'a [u8]) -> Result<Self> {
        let mut bytes = Bytes(bytes);

        let header = Header::read(&mut bytes)?;
        let frames = header.frames;
        let mut scan = Scan {
            palette: Arc::new(header.palette()),
            file: Self {
                size: header.size,
                depth: header.depth,
                groups_are_mixed_apart: header.flags & GROUPS_ARE_MIXED_APART != 0,
                layers: Vec::new(),
                frames: Vec::new(),
                tilesets: BTreeMap::new(),
                tags: Vec::new(),
                slices: Vec::new(),
                has_a_profile: false,
            },
            header,
            groups: Vec::new(),
            has_a_new_palette: false,
        };

        for _ in 0..frames {
            scan.frame(&mut bytes)?;
        }

        Ok(scan.file)
    }

    fn tiles_can_be_shown(&self, tileset: u32) -> Result<()> {
        match self.tilesets.get(&tileset) {
            None => amiss(Amiss::NoSuchTileset { tileset }),
            Some(Tileset {
                stored: Some(_), ..
            }) => Ok(()),

            Some(Tileset { is_elsewhere, .. }) => {
                if *is_elsewhere {
                    Err(Error::Unsupported(Unsupported::AsepriteTilesElsewhere {
                        tileset,
                    }))
                } else {
                    amiss(Amiss::NoSuchTileset { tileset })
                }
            }
        }
    }

    pub fn can_be_shown(&self) -> Result<()> {
        for layer in self.layers.iter().filter(|layer| layer.is_shown) {
            if Blend::of(layer.blend).is_none() {
                return Err(Error::Unsupported(Unsupported::AsepriteBlend {
                    mode: layer.blend,
                }));
            }

            if let LayerIs::Unknown { kind } = layer.is {
                return Err(Error::Unsupported(Unsupported::AsepriteLayer { kind }));
            }
        }

        let shown = self.frames.iter().flat_map(|frame| &frame.cels);

        for (layer, cel) in shown.filter(|(layer, _)| self.layers[**layer].is_shown) {
            match (cel.held, self.layers[*layer].is) {
                (Held::Unknown { kind }, _) => {
                    return Err(Error::Unsupported(Unsupported::AsepriteCel { kind }));
                }

                (Held::Tiles { bits, .. }, _) if bits != BITS_OF_A_TILE => {
                    return Err(Error::Unsupported(Unsupported::AsepriteTiles { bits }));
                }

                (Held::Tiles { .. }, LayerIs::Tiled { tileset }) => {
                    self.tiles_can_be_shown(tileset)?;
                }

                (Held::Tiles { .. }, _) | (Held::Pixels(_), LayerIs::Tiled { .. }) => {
                    return Err(Error::Unsupported(Unsupported::AsepriteCelOfAnotherLayer {
                        layer: *layer,
                    }));
                }

                (Held::Pixels(_), _) => {}
            }
        }

        Ok(())
    }
}
