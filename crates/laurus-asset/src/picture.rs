pub mod coloured;
pub mod profile;
mod told;

use std::io::Cursor;

use image_webp::{ColorType, EncoderParams, WebPDecoder, WebPEncoder};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

pub use self::{
    coloured::{Coloured, colours_kept_in, is_told_otherwise_than_srgb, misread_of, shown_in_srgb},
    told::Misread,
};
use crate::{
    aseprite, dds,
    error::{Coded, Error, Result, Unsupported},
    ktx2,
};

pub const LONGEST_SIDE: u32 = 16_384;

const MOST_ONE_BYTE_INFLATES_TO: u64 = 1032;
const MOST_OF_A_PALETTE: usize = 256 * 3;
const STARTS_A_PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const STARTS_A_JPEG: &[u8] = b"\xff\xd8\xff";
const STARTS_A_RIFF: &[u8] = b"RIFF";
const SAYS_A_RIFF_IS_A_WEBP: &[u8] = b"WEBP";
const SAID_WITHIN_A_RIFF_AT: usize = 8;
const ITS_FIRST_FRAME_ALONE: [u32; 2] = [1, 1];
const MOST_BYTES_READ_IN_SIXTEEN_BITS: usize = 1 << 28;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

struct Deep {
    width: u32,
    height: u32,
    pixels: Vec<[u16; 4]>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Is {
    Png,
    Jpeg,
    Webp,
    Aseprite,
}

pub fn as_png(picture: &Picture) -> Result<Vec<u8>> {
    let Picture { width, height, .. } = *picture;
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, width, height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(picture.pixels.as_flattened()))
        .map_err(|_| Error::PictureSize { width, height })?;

    Ok(bytes)
}

pub fn as_small_webp(picture: &Picture, quality: u8) -> Result<Vec<u8>> {
    let Picture { width, height, .. } = *picture;
    let coloured: Vec<u8> = picture
        .pixels
        .iter()
        .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
        .collect();

    let mut bytes = Vec::new();
    let mut asked = EncoderParams::default();
    let mut encoder = WebPEncoder::new(&mut bytes);

    asked.use_lossy = true;
    asked.lossy_quality = quality;
    encoder.set_params(asked);
    encoder
        .encode(&coloured, width, height, ColorType::Rgb8)
        .map_err(|_| Error::PictureSize { width, height })?;

    Ok(bytes)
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

fn out_of_webp(bytes: &[u8]) -> Result<Picture> {
    let damaged = || Error::DamagedPicture { coded: Coded::Webp };
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(|_| damaged())?;

    let (width, height) = decoder.dimensions();
    let has_alpha = decoder.has_alpha();

    sound(width, height)?;

    if decoder.is_animated() {
        return Err(Error::Unsupported(Unsupported::MovingWebp));
    }

    let mut bytes = vec![0; decoder.output_buffer_size().ok_or_else(damaged)?];

    decoder.read_image(&mut bytes).map_err(|_| damaged())?;
    drop(decoder);

    let pixels = if has_alpha {
        spread(&bytes, |pixel| pixel)
    } else {
        spread(&bytes, |[r, g, b]| [r, g, b, 255])
    };

    whole(width, height, pixels, damaged())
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

fn is_webp(bytes: &[u8]) -> bool {
    bytes.starts_with(STARTS_A_RIFF)
        && bytes
            .get(SAID_WITHIN_A_RIFF_AT..)
            .is_some_and(|said| said.starts_with(SAYS_A_RIFF_IS_A_WEBP))
}

impl Is {
    fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(STARTS_A_PNG) {
            Some(Self::Png)
        } else if bytes.starts_with(STARTS_A_JPEG) {
            Some(Self::Jpeg)
        } else if is_webp(bytes) {
            Some(Self::Webp)
        } else {
            aseprite::is_aseprite(bytes).then_some(Self::Aseprite)
        }
    }
}

pub fn is_a_png(beginning: &[u8]) -> bool {
    beginning.starts_with(STARTS_A_PNG)
}

pub fn is_a_plain_picture(beginning: &[u8]) -> bool {
    Is::of(beginning).is_some()
}

pub fn begins_as_a_picture(beginning: &[u8]) -> bool {
    is_a_plain_picture(beginning) || dds::is_dds(beginning) || ktx2::is_ktx2(beginning)
}

pub fn size_of_a_picture(bytes: &[u8]) -> Result<[u32; 2]> {
    let damaged = |coded| move || Error::DamagedPicture { coded };

    let [width, height] = match Is::of(bytes) {
        Some(Is::Png) => {
            let reader = png_in(bytes, png::Transformations::IDENTITY)?;

            [reader.info().width, reader.info().height]
        }

        Some(Is::Jpeg) => {
            let mut decoder = JpegDecoder::new(ZCursor::new(bytes));

            decoder
                .decode_headers()
                .ok()
                .and_then(|()| decoder.info())
                .map(|info| [info.width, info.height].map(u32::from))
                .ok_or_else(damaged(Coded::Jpeg))?
        }

        Some(Is::Webp) => WebPDecoder::new(Cursor::new(bytes))
            .map(|decoder| <[u32; 2]>::from(decoder.dimensions()))
            .map_err(|_| damaged(Coded::Webp)())?,

        Some(Is::Aseprite) => aseprite::size_of_a_frame(bytes)?,
        None => return Err(Error::Unsupported(Unsupported::ImageCoding)),
    };

    sound(width, height)?;

    Ok([width, height])
}

fn deep_png(bytes: &[u8]) -> Result<Option<Deep>> {
    let damaged = || Error::DamagedPicture { coded: Coded::Png };
    let mut reader = png_in(bytes, png::Transformations::EXPAND)?;

    let size = reader.output_buffer_size().ok_or_else(damaged)?;
    let (colours, depth) = reader.output_color_type();

    if depth != png::BitDepth::Sixteen || size > MOST_BYTES_READ_IN_SIXTEEN_BITS {
        return Ok(None);
    }

    let mut bytes = vec![0; size];

    let read = reader.next_frame(&mut bytes).map_err(|_| damaged())?;
    let (samples, _) = bytes[..read.buffer_size()].as_chunks::<2>();
    let samples: Vec<u16> = samples
        .iter()
        .map(|sample| u16::from_be_bytes(*sample))
        .collect();

    let spread: Vec<[u16; 4]> = match colours {
        png::ColorType::Grayscale => samples
            .iter()
            .map(|grey| [*grey, *grey, *grey, u16::MAX])
            .collect(),

        png::ColorType::GrayscaleAlpha => samples
            .as_chunks()
            .0
            .iter()
            .map(|[grey, alpha]| [*grey, *grey, *grey, *alpha])
            .collect(),

        png::ColorType::Rgb => samples
            .as_chunks()
            .0
            .iter()
            .map(|[r, g, b]| [*r, *g, *b, u16::MAX])
            .collect(),

        png::ColorType::Rgba => samples.as_chunks().0.to_vec(),
        png::ColorType::Indexed => return Err(damaged()),
    };

    if spread.len() != read.width as usize * read.height as usize {
        return Err(damaged());
    }

    Ok(Some(Deep {
        width: read.width,
        height: read.height,
        pixels: spread,
    }))
}

pub fn decoded(bytes: &[u8]) -> Result<Picture> {
    match Is::of(bytes) {
        Some(Is::Png) => out_of_png(bytes),
        Some(Is::Jpeg) => out_of_jpeg(bytes),
        Some(Is::Webp) => out_of_webp(bytes),
        Some(Is::Aseprite) => aseprite::laid_in(bytes, ITS_FIRST_FRAME_ALONE),
        None => Err(Error::Unsupported(Unsupported::ImageCoding)),
    }
}

#[cfg(test)]
pub mod tests {
    use image_webp::{ColorType, EncoderParams, WebPEncoder};

    use super::{LONGEST_SIDE, Picture, decoded};
    use crate::{
        error::{Coded, Error, Unsupported},
        terrain::Heights,
    };

    const HAS_ALPHA: u8 = 1 << 4;
    const MOVES: u8 = 1 << 1;

    pub fn as_webp(picture: &Picture, is_lossy: bool, with_alpha: bool) -> Vec<u8> {
        let mut bytes = Vec::new();

        let mut asked = EncoderParams::default();
        let mut encoder = WebPEncoder::new(&mut bytes);

        asked.use_lossy = is_lossy;
        asked.lossy_quality = 95;
        encoder.set_params(asked);

        let (texels, colour) = if with_alpha {
            (picture.pixels.as_flattened().to_vec(), ColorType::Rgba8)
        } else {
            let without = picture.pixels.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]);

            (without.collect(), ColorType::Rgb8)
        };

        encoder
            .encode(&texels, picture.width, picture.height, colour)
            .expect("a WebP file");

        bytes
    }

    pub fn in_a_canvas(webp: &[u8], flags: u8, (width, height): (u32, u32)) -> Vec<u8> {
        let mut inside = b"WEBPVP8X".to_vec();

        inside.extend(10_u32.to_le_bytes());
        inside.extend([flags, 0, 0, 0]);

        for side in [width, height] {
            inside.extend(&(side - 1).to_le_bytes()[..3]);
        }

        inside.extend(&webp[12..]);

        [
            b"RIFF",
            &(inside.len() as u32).to_le_bytes()[..],
            &inside[..],
        ]
        .concat()
    }

    fn in_one_frame(webp: &[u8], (width, height): (u32, u32)) -> Vec<u8> {
        const BYTES_OF_THE_PLACE: usize = 6;
        const BYTES_OF_THE_TIME: usize = 4;

        let mut frame = vec![0; BYTES_OF_THE_PLACE];

        for side in [width, height] {
            frame.extend(&(side - 1).to_le_bytes()[..3]);
        }

        frame.extend([0; BYTES_OF_THE_TIME]);
        frame.extend(&webp[12..]);

        [
            &webp[..12],
            b"ANIM\x06\0\0\0\0\0\0\0\0\0ANMF",
            &(frame.len() as u32).to_le_bytes()[..],
            &frame,
        ]
        .concat()
    }

    fn waves(width: u32, height: u32) -> Picture {
        let wave = |at: u32| ((f64::from(at) * 0.2).sin() * 100.0 + 128.0) as u8;

        Picture {
            width,
            height,
            pixels: (0..width * height)
                .map(|at| {
                    let (x, y) = (at % width, at / width);

                    [wave(x), wave(x), wave(x), wave(y)]
                })
                .collect(),
        }
    }

    #[test]
    fn a_webp_without_loss_comes_back_to_the_bit_and_one_with_loss_comes_near() {
        const MOST_OFF_WITH_LOSS: u8 = 6;

        const ODD: (u32, u32) = (61, 35);
        const OF_WHOLE_BLOCKS: (u32, u32) = (64, 48);

        for (is_lossy, (width, height)) in [(false, ODD), (true, OF_WHOLE_BLOCKS)] {
            let drawn = waves(width, height);

            for with_alpha in [true, false] {
                let wanted: Vec<[u8; 4]> = drawn
                    .pixels
                    .iter()
                    .map(|[r, g, b, a]| [*r, *g, *b, if with_alpha { *a } else { 255 }])
                    .collect();

                let read = decoded(&as_webp(&drawn, is_lossy, with_alpha)).expect("a picture");
                let furthest = read
                    .pixels
                    .iter()
                    .zip(&wanted)
                    .flat_map(|(read, wanted)| {
                        [0, 1, 2].map(|part| read[part].abs_diff(wanted[part]))
                    })
                    .max();
                let most_off = if is_lossy { MOST_OFF_WITH_LOSS } else { 0 };

                assert_eq!((read.width, read.height), (width, height));
                assert!(furthest <= Some(most_off), "{is_lossy}: {furthest:?}");
                assert!(
                    read.pixels
                        .iter()
                        .zip(&wanted)
                        .all(|(read, wanted)| read[3] == wanted[3])
                );
            }
        }
    }

    #[test]
    fn a_webp_that_moves_is_too_large_or_is_cut_short_is_refused_by_what_is_wrong() {
        let whole = as_webp(&waves(8, 8), false, true);

        let around = in_a_canvas(&whole, HAS_ALPHA, (8, 8));
        let too_large = in_a_canvas(&whole, HAS_ALPHA, (LONGEST_SIDE + 1, 8));
        let moving = in_a_canvas(&in_one_frame(&whole, (8, 8)), MOVES, (8, 8));

        assert!(decoded(&around).is_ok());
        assert!(matches!(
            decoded(&too_large),
            Err(Error::PictureSize { .. })
        ));
        assert!(matches!(
            decoded(&moving),
            Err(Error::Unsupported(Unsupported::MovingWebp))
        ));

        for length in 12..whole.len() - 1 {
            assert!(
                matches!(
                    decoded(&whole[..length]),
                    Err(Error::DamagedPicture { coded: Coded::Webp })
                ),
                "{length}"
            );
        }
    }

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
