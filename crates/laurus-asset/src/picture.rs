use std::io::Cursor;

use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

use crate::error::{Coded, Error, Result, Unsupported};

pub const LONGEST_SIDE: u32 = 16_384;

const MOST_ONE_BYTE_INFLATES_TO: u64 = 1032;
const MOST_OF_A_PALETTE: usize = 256 * 3;
const STARTS_A_PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const STARTS_A_JPEG: &[u8] = b"\xff\xd8\xff";

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

pub const fn sound(width: u32, height: u32) -> Result<()> {
    if width == 0 || height == 0 || width > LONGEST_SIDE || height > LONGEST_SIDE {
        Err(Error::PictureSize { width, height })
    } else {
        Ok(())
    }
}

fn spread<const N: usize>(bytes: &[u8], to: impl Fn([u8; N]) -> [u8; 4]) -> Vec<[u8; 4]> {
    bytes
        .as_chunks::<N>()
        .0
        .iter()
        .map(|one| to(*one))
        .collect()
}

fn has_whole_colours(palette: &[u8]) -> bool {
    !palette.is_empty() && palette.len() <= MOST_OF_A_PALETTE && palette.len().is_multiple_of(3)
}

pub fn png_in(bytes: &[u8], read_as: png::Transformations) -> Result<png::Reader<Cursor<&[u8]>>> {
    let damaged = || Error::DamagedPicture { coded: Coded::Png };
    let mut decoder = png::Decoder::new(Cursor::new(bytes));

    decoder.set_transformations(read_as);

    let reader = decoder.read_info().map_err(|_| damaged())?;
    let info = reader.info();

    sound(info.width, info.height)?;

    let inflated = info.raw_bytes() as u64;
    let could_hold = (bytes.len() as u64).saturating_mul(MOST_ONE_BYTE_INFLATES_TO);

    if inflated > could_hold || !info.palette.as_deref().is_none_or(has_whole_colours) {
        return Err(damaged());
    }

    Ok(reader)
}

fn out_of_png(bytes: &[u8]) -> Result<Picture> {
    let damaged = Error::DamagedPicture { coded: Coded::Png };
    let mut reader = png_in(bytes, png::Transformations::normalize_to_color8())?;

    let mut bytes = vec![0; reader.output_buffer_size().unwrap_or(0)];

    let Ok(read) = reader.next_frame(&mut bytes) else {
        return Err(damaged);
    };
    let bytes = &bytes[..read.buffer_size()];

    let pixels = match read.color_type {
        png::ColorType::Grayscale => spread(bytes, |[grey]| [grey, grey, grey, 255]),
        png::ColorType::GrayscaleAlpha => spread(bytes, |[grey, alpha]| [grey, grey, grey, alpha]),
        png::ColorType::Rgb => spread(bytes, |[r, g, b]| [r, g, b, 255]),
        png::ColorType::Rgba => spread(bytes, |pixel| pixel),
        png::ColorType::Indexed => return Err(damaged),
    };

    whole(read.width, read.height, pixels, damaged)
}

fn out_of_jpeg(bytes: &[u8]) -> Result<Picture> {
    let damaged = Error::DamagedPicture { coded: Coded::Jpeg };
    let options = DecoderOptions::default()
        .set_max_width(LONGEST_SIDE as usize)
        .set_max_height(LONGEST_SIDE as usize)
        .jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);

    let Ok(pixels) = decoder.decode() else {
        return Err(damaged);
    };
    let Some(info) = decoder.info() else {
        return Err(damaged);
    };

    whole(
        u32::from(info.width),
        u32::from(info.height),
        spread(&pixels, |pixel| pixel),
        damaged,
    )
}

fn whole(width: u32, height: u32, pixels: Vec<[u8; 4]>, damaged: Error) -> Result<Picture> {
    sound(width, height)?;

    if pixels.len() == width as usize * height as usize {
        Ok(Picture {
            width,
            height,
            pixels,
        })
    } else {
        Err(damaged)
    }
}

pub fn decoded(bytes: &[u8]) -> Result<Picture> {
    if bytes.starts_with(STARTS_A_PNG) {
        out_of_png(bytes)
    } else if bytes.starts_with(STARTS_A_JPEG) {
        out_of_jpeg(bytes)
    } else {
        Err(Error::Unsupported(Unsupported::ImageCoding))
    }
}

#[cfg(test)]
mod tests {
    use super::{LONGEST_SIDE, decoded};
    use crate::{
        error::{Coded, Error},
        terrain::Heights,
    };

    fn png_with(palette: Option<&[u8]>, (width, height): (u32, u32)) -> Vec<u8> {
        let mut bytes = Vec::new();

        let mut info = png::Info::with_size(width, height);

        if let Some(palette) = palette {
            info.color_type = png::ColorType::Indexed;
            info.palette = Some(palette.into());
        }

        let mut writer = png::Encoder::with_info(&mut bytes, info)
            .and_then(png::Encoder::write_header)
            .expect("a header");

        writer
            .write_chunk(png::chunk::IDAT, &[0x78, 0x9C, 0x63, 0x60, 0, 0])
            .expect("the beginning of samples");
        drop(writer);
        bytes
    }

    fn is_refused(bytes: &[u8]) -> bool {
        let damaged = |error| matches!(error, Error::DamagedPicture { coded: Coded::Png });

        decoded(bytes).is_err_and(damaged) && Heights::decoded(bytes).is_err_and(damaged)
    }

    #[test]
    fn a_palette_that_ends_within_a_colour_or_holds_too_many_is_refused() {
        for length in [0, 1, 20, 257 * 3] {
            assert!(
                is_refused(&png_with(Some(&vec![9; length]), (8, 8))),
                "{length}"
            );
        }
    }

    #[test]
    fn a_picture_larger_than_its_bytes_could_hold_is_refused_before_it_is_made_room_for() {
        assert!(is_refused(&png_with(None, (LONGEST_SIDE, LONGEST_SIDE))));
    }
}
