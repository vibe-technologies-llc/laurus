mod described;
mod older;

use std::ops::Range;

use basisu::{DecodeFlags, SourceFormat, TargetFormat, Transcoder};
use laurus_color::ColoursIn;
use laurus_core::Coding;
use ruzstd::decoding::FrameDecoder;

use self::older::Older;
use crate::{
    error::{Coded, Error, Result, Unsupported},
    picture::{Coloured, Picture, sound},
    texture::Texture,
};

const STARTS_A_KTX2: &[u8] = b"\xabKTX 20\xbb\r\n\x1a\n";
const FORMAT_AT: usize = 12;
const WIDTH_AT: usize = 20;
const HEIGHT_AT: usize = 24;
const DEPTH_AT: usize = 28;
const LAYERS_AT: usize = 32;
const FACES_AT: usize = 36;
const LEVELS_AT: usize = 40;
const PACKED_BY_AT: usize = 44;
const DESCRIPTION_AT: usize = 48;
const KEYS_AT: usize = 56;
const FIRST_LEVEL_AT: usize = 80;
const BYTES_OF_A_LEVEL: usize = 24;

const MADE_BY_BASIS: u32 = 0;
const BC1: Range<u32> = 131..133;
const BC1_WITH_HOLES: Range<u32> = 133..135;
const BC3: Range<u32> = 137..139;
const BC4: u32 = 139;
const BC5: u32 = 141;
const BC7: u32 = 145;
const BC7_CURVED: u32 = 146;

const PACKED_BY_NOTHING: u32 = 0;
const PACKED_BY_ZSTD: u32 = 2;

pub enum Held {
    Blocks(Texture),
    Picture(Coloured),
}

#[derive(Clone, Copy)]
enum Form {
    Ours(Coding),
    Older(Older),
}

struct File<'a>(&'a [u8]);

const fn damaged() -> Error {
    Error::DamagedPicture { coded: Coded::Ktx2 }
}

pub fn is_ktx2(bytes: &[u8]) -> bool {
    bytes.starts_with(STARTS_A_KTX2)
}

fn form_of(format: u32) -> Result<Form> {
    Ok(match format {
        BC5 => Form::Ours(Coding::TwoChannelBlocks),
        BC7 => Form::Ours(Coding::FourChannelBlocks),
        BC7_CURVED => Form::Ours(Coding::FourCurvedChannelBlocks),
        BC4 => Form::Older(Older::OneChannel),
        one if BC1.contains(&one) => Form::Older(Older::Colour { has_holes: false }),
        one if BC1_WITH_HOLES.contains(&one) => Form::Older(Older::Colour { has_holes: true }),
        one if BC3.contains(&one) => Form::Older(Older::ColourAndAlpha),
        other => return Err(Error::Unsupported(Unsupported::Ktx2Format(other))),
    })
}

impl Form {
    const fn bytes_of(self, width: u32, height: u32) -> u64 {
        match self {
            Self::Ours(coding) => coding.bytes_of(width, height),
            Self::Older(older) => older.bytes_of(width, height),
        }
    }
}

impl<'a> File<'a> {
    fn number(&self, at: usize) -> Result<u32> {
        self.0
            .get(at..)
            .and_then(|rest| rest.first_chunk::<4>())
            .map(|four| u32::from_le_bytes(*four))
            .ok_or_else(damaged)
    }

    fn long(&self, at: usize) -> Result<usize> {
        let long = u64::from(self.number(at)?) | u64::from(self.number(at + 4)?) << 32;

        usize::try_from(long).map_err(|_| damaged())
    }

    fn cut(&self, at: usize, length: usize) -> Result<&'a [u8]> {
        self.0
            .get(at..)
            .and_then(|rest| rest.get(..length))
            .ok_or_else(damaged)
    }

    fn part(&self, said_at: usize) -> Result<&'a [u8]> {
        self.cut(
            self.number(said_at)? as usize,
            self.number(said_at + 4)? as usize,
        )
    }

    fn colours(&self) -> ColoursIn {
        self.part(DESCRIPTION_AT)
            .map_or(ColoursIn::Bt709, described::colours_in)
    }

    fn level(&self, level: u32, wanted: u64) -> Result<Vec<u8>> {
        let said_at = FIRST_LEVEL_AT + level as usize * BYTES_OF_A_LEVEL;
        let stored = self.cut(self.long(said_at)?, self.long(said_at + 8)?)?;
        let wanted = usize::try_from(wanted).map_err(|_| damaged())?;

        match self.number(PACKED_BY_AT)? {
            PACKED_BY_NOTHING if stored.len() == wanted => Ok(stored.to_vec()),
            PACKED_BY_ZSTD if self.long(said_at + 16)? == wanted => unpacked(stored, wanted),
            PACKED_BY_NOTHING | PACKED_BY_ZSTD => Err(damaged()),
            other => Err(Error::Unsupported(Unsupported::Ktx2Packing(other))),
        }
    }

    fn picture(&self, (width, height): (u32, u32)) -> Result<Picture> {
        let basis = Transcoder::new(self.0).map_err(|_| damaged())?;
        let format = basis.source_format();

        if !matches!(format, SourceFormat::Etc1s | SourceFormat::UastcLdr) {
            return Err(Error::Unsupported(Unsupported::Ktx2Basis));
        }

        if basis.is_video() {
            return Err(Error::Unsupported(Unsupported::Ktx2Shape));
        }

        if !described::says_colours(self.part(DESCRIPTION_AT)?, format)? {
            return Err(Error::Unsupported(Unsupported::Ktx2Channels));
        }

        let mut pixels = vec![[0; 4]; width as usize * height as usize];

        basis
            .transcode_into(
                0,
                TargetFormat::Rgba32,
                DecodeFlags::NONE,
                pixels.as_flattened_mut(),
            )
            .map_err(|_| damaged())?;

        Ok(Picture {
            width,
            height,
            pixels,
        })
    }
}

fn unpacked(stored: &[u8], wanted: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; wanted];

    match FrameDecoder::new().decode_all(stored, &mut bytes) {
        Ok(written) if written == wanted => Ok(bytes),
        _ => Err(damaged()),
    }
}

pub fn holds_blocks(bytes: &[u8]) -> bool {
    File(bytes)
        .number(FORMAT_AT)
        .and_then(form_of)
        .is_ok_and(|form| matches!(form, Form::Ours(_)))
}

pub fn colours_in(bytes: &[u8]) -> ColoursIn {
    File(bytes).colours()
}

pub fn read(bytes: &[u8]) -> Result<Held> {
    let file = File(bytes);

    let format = file.number(FORMAT_AT)?;
    let width = file.number(WIDTH_AT)?;
    let height = file.number(HEIGHT_AT)?;
    let levels = file.number(LEVELS_AT)?.max(1);

    if height == 0
        || file.number(DEPTH_AT)? != 0
        || file.number(LAYERS_AT)? > 1
        || file.number(FACES_AT)? != 1
    {
        return Err(Error::Unsupported(Unsupported::Ktx2Shape));
    }

    sound(width, height)?;

    if levels > Coding::most_levels(width, height) {
        return Err(damaged());
    }

    if !described::is_laid_as_it_comes(file.part(KEYS_AT)?)? {
        return Err(Error::Unsupported(Unsupported::Ktx2Laying));
    }

    let colours = file.colours();

    if format == MADE_BY_BASIS {
        return file
            .picture((width, height))
            .map(|picture| Held::Picture(Coloured { picture, colours }));
    }

    let form = form_of(format)?;
    let level = |level| {
        let (width, height) = Coding::level_of(width, height, level);

        file.level(level, form.bytes_of(width, height))
    };

    match form {
        Form::Ours(coding) => Ok(Held::Blocks(Texture {
            coding,
            width,
            height,
            levels: (0..levels).map(level).collect::<Result<_>>()?,
            laid: None,
            colours,
        })),

        Form::Older(older) => Ok(Held::Picture(Coloured {
            picture: Picture {
                width,
                height,
                pixels: older.unfolded(&level(0)?, (width, height)),
            },
            colours,
        })),
    }
}

#[cfg(test)]
pub mod tests;
