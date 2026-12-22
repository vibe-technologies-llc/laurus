use laurus_color::ColoursIn;
use laurus_core::Coding;

use crate::{
    error::{Coded, Error, Result, Unsupported},
    picture::sound,
    texture::Texture,
};

const STARTS_A_DDS: &[u8] = b"DDS ";
const END_OF_THE_HEADER: usize = 128;
const END_OF_THE_EXTENDED_HEADER: usize = 148;
const HEIGHT_AT: usize = 12;
const WIDTH_AT: usize = 16;
const LEVELS_AT: usize = 28;
const CODE_AT: usize = 84;
const FORMAT_AT: usize = 128;
const DIMENSION_AT: usize = 132;
const FLAGS_AT: usize = 136;
const COUNT_AT: usize = 140;
const CUBE_AT: usize = 112;
const TWO_DIMENSIONS: u32 = 3;
const IS_A_CUBE: u32 = 4;
const ANY_CUBE_OR_VOLUME: u32 = 0x0020_0200;
const BC5: u32 = 83;
const BC7: u32 = 98;
const BC7_CURVED: u32 = 99;

pub fn is_dds(bytes: &[u8]) -> bool {
    bytes.starts_with(STARTS_A_DDS)
}

pub fn read(bytes: &[u8]) -> Result<Texture> {
    let damaged = || Error::DamagedPicture { coded: Coded::Dds };
    let number = |at: usize| {
        bytes
            .get(at..)
            .and_then(|rest| rest.first_chunk::<4>())
            .map(|four| u32::from_le_bytes(*four))
            .ok_or_else(damaged)
    };
    let code = number(CODE_AT)?.to_le_bytes();

    let (format, pixels_at) = match &code {
        b"DX10" => {
            if number(DIMENSION_AT)? != TWO_DIMENSIONS
                || number(FLAGS_AT)? & IS_A_CUBE != 0
                || number(COUNT_AT)? > 1
            {
                return Err(Error::Unsupported(Unsupported::DdsShape));
            }

            (number(FORMAT_AT)?, END_OF_THE_EXTENDED_HEADER)
        }

        b"ATI2" | b"BC5U" => (BC5, END_OF_THE_HEADER),
        _ => (0, END_OF_THE_HEADER),
    };
    let coding = match format {
        BC5 => Coding::TwoChannelBlocks,
        BC7 => Coding::FourChannelBlocks,
        BC7_CURVED => Coding::FourCurvedChannelBlocks,
        other => return Err(Error::Unsupported(Unsupported::DdsFormat(other))),
    };
    let width = number(WIDTH_AT)?;
    let height = number(HEIGHT_AT)?;
    let count = number(LEVELS_AT)?.max(1);

    sound(width, height)?;

    if number(CUBE_AT)? & ANY_CUBE_OR_VOLUME != 0 {
        return Err(Error::Unsupported(Unsupported::DdsShape));
    }

    if count > Coding::most_levels(width, height) {
        return Err(damaged());
    }

    let mut left = bytes.get(pixels_at..).ok_or_else(damaged)?;
    let mut levels = Vec::with_capacity(count as usize);

    for level in 0..count {
        let (width, height) = Coding::level_of(width, height, level);

        let wanted = usize::try_from(coding.bytes_of(width, height)).map_err(|_| damaged())?;
        let (level, rest) = left.split_at_checked(wanted).ok_or_else(damaged)?;

        levels.push(level.to_vec());
        left = rest;
    }

    Ok(Texture {
        coding,
        width,
        height,
        levels,
        laid: None,
        colours: ColoursIn::Bt709,
    })
}
