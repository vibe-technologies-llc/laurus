use imgio::{
    Format, Surface,
    basis::{BasisCodec, BasisEncodeOptions},
    ktx2::{BasisKtx2Options, Ktx2Desc, Supercompression, WriteOptions, encode_basis, write},
};
use laurus_color::ColoursIn;
use laurus_core::Coding;

use super::{
    DESCRIPTION_AT, FIRST_LEVEL_AT, FORMAT_AT, HEIGHT_AT, Held, LAYERS_AT, LEVELS_AT, PACKED_BY_AT,
    WIDTH_AT, read,
};
use crate::{
    cells::{ReadAs, Tags},
    error::{Coded, Error, Unsupported},
    picture::{LONGEST_SIDE, Picture, is_told_otherwise_than_srgb, shown_in_srgb},
    texture::{Role, Texture, in_blocks},
};

const MODEL_WITHIN_A_DESCRIPTION: usize = 12;
const CHANNEL_WITHIN_A_DESCRIPTION: usize = 31;
const MODEL_OF_XUASTC: u8 = 169;

pub const ZSTD: Supercompression = Supercompression::Zstd(3);

pub fn sloped(width: u32, height: u32, with_alpha: bool) -> Picture {
    let share = |at: u32, of: u32| (at * 255 / of.max(2).saturating_sub(1)).min(255) as u8;

    Picture {
        width,
        height,
        pixels: (0..width * height)
            .map(|at| {
                let (x, y) = (at % width, at / width);
                let alpha = if with_alpha { share(y, height) } else { 255 };

                [share(x, width), share(y, height), 128, alpha]
            })
            .collect(),
    }
}

pub fn by_basis(picture: &Picture, codec: BasisCodec, zstd: Option<i32>) -> Vec<u8> {
    let surface = Surface::new(
        Format::Rgba8Srgb,
        picture.width,
        picture.height,
        picture.pixels.as_flattened(),
    )
    .expect("a surface");
    let options = BasisEncodeOptions {
        codec,
        mipmaps: true,
        threads: 1,
        ..BasisEncodeOptions::default()
    };
    let around = BasisKtx2Options {
        zstd,
        key_values: &[("KTXorientation", b"rd\0"), ("KTXwriter", b"a test\0")],
    };

    encode_basis(&[surface], &options, &around)
        .expect("a KTX2 file")
        .to_vec()
}

pub fn around_blocks(
    format: Format,
    (width, height): (u32, u32),
    levels: &[Vec<u8>],
    options: &WriteOptions<'_>,
) -> Vec<u8> {
    let levels: Vec<&[u8]> = levels.iter().map(Vec::as_slice).collect();

    write(
        &Ktx2Desc {
            format,
            width,
            height,
            layers: 0,
            faces: 1,
            levels: levels.len() as u32,
            depth: 0,
        },
        &levels,
        options,
    )
    .expect("a KTX2 file")
    .to_vec()
}

const fn packed_by(supercompression: Supercompression) -> WriteOptions<'static> {
    WriteOptions {
        supercompression,
        key_values: &[],
    }
}

fn tossed(bytes: usize) -> Vec<u8> {
    let mut dice = 0x9E37_79B9_7F4A_7C15_u64;

    (0..bytes)
        .map(|_| {
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;

            dice as u8
        })
        .collect()
}

fn picture_in(bytes: &[u8]) -> Picture {
    match read(bytes).expect("what was written") {
        Held::Picture(picture) => picture.picture,
        Held::Blocks(_) => panic!("blocks where a picture was written"),
    }
}

fn furthest(found: &[[u8; 4]], wanted: &[[u8; 4]]) -> u8 {
    assert_eq!(found.len(), wanted.len());

    found
        .as_flattened()
        .iter()
        .zip(wanted.as_flattened())
        .map(|(found, wanted)| found.abs_diff(*wanted))
        .max()
        .unwrap_or(0)
}

fn mean_square(found: &[[u8; 4]], wanted: &[[u8; 4]]) -> f64 {
    let (found, wanted) = (found.as_flattened(), wanted.as_flattened());
    let sum: f64 = found
        .iter()
        .zip(wanted)
        .map(|(found, wanted)| f64::from(found.abs_diff(*wanted)).powi(2))
        .sum();

    sum / found.len() as f64
}

#[test]
fn what_basis_universal_packed_comes_back_as_it_was_drawn() {
    const OF_ETC1S: f64 = 100.0;
    const OF_UASTC: f64 = 5.0;

    for (size, with_alpha) in [((64, 64), true), ((64, 48), false), ((37, 21), true)] {
        let drawn = sloped(size.0, size.1, with_alpha);

        for (codec, zstd, most) in [
            (BasisCodec::Etc1s, None, OF_ETC1S),
            (BasisCodec::UastcLdr4x4, None, OF_UASTC),
            (BasisCodec::UastcLdr4x4, Some(3), OF_UASTC),
        ] {
            let back = picture_in(&by_basis(&drawn, codec, zstd));
            let off = mean_square(&back.pixels, &drawn.pixels);

            assert_eq!((back.width, back.height), size);
            assert!(off < most, "{codec:?} {size:?}: {off}");
            assert!(with_alpha || back.pixels.iter().all(|pixel| pixel[3] == 255));
        }
    }
}

#[test]
fn blocks_that_are_ours_already_are_taken_to_the_bit_with_every_level() {
    let (width, height) = (36, 20);

    for (format, wanted) in [
        (Format::Bc5Unorm, Coding::TwoChannelBlocks),
        (Format::Bc7Unorm, Coding::FourChannelBlocks),
        (Format::Bc7Srgb, Coding::FourCurvedChannelBlocks),
    ] {
        let levels: Vec<Vec<u8>> = (0..Coding::most_levels(width, height))
            .map(|level| {
                let (width, height) = Coding::level_of(width, height, level);

                in_blocks(wanted, width, height, &sloped(width, height, true).pixels)
            })
            .collect();

        for packed in [Supercompression::None, ZSTD] {
            let file = around_blocks(format, (width, height), &levels, &packed_by(packed));

            let Held::Blocks(texture) = read(&file).expect("what was written") else {
                panic!("a picture where blocks were written");
            };

            assert_eq!(
                texture,
                Texture {
                    coding: wanted,
                    width,
                    height,
                    levels: levels.clone(),
                    laid: None,
                    colours: ColoursIn::Bt709,
                }
            );
        }
    }
}

#[test]
fn older_blocks_of_any_bits_are_unfolded_as_another_decoder_does() {
    const A_ROUNDING_APART: u8 = 1;
    const SIZE: (u32, u32) = (61, 35);

    for (format, bytes_of_a_block) in [
        (Format::Bc1Unorm, 8),
        (Format::Bc1Srgb, 8),
        (Format::Bc3Unorm, 16),
        (Format::Bc3Srgb, 16),
        (Format::Bc4Unorm, 8),
    ] {
        let blocks = SIZE.0.div_ceil(4) * SIZE.1.div_ceil(4);
        let level = tossed((blocks * bytes_of_a_block) as usize);

        let wanted = imgio::decode_to_buffer(format, &level, SIZE.0, SIZE.1).expect("a picture");
        let wanted: Vec<[u8; 4]> = match format {
            Format::Bc4Unorm => wanted
                .iter()
                .map(|grey| [*grey, *grey, *grey, 255])
                .collect(),
            _ => wanted.as_chunks().0.to_vec(),
        };

        let file = around_blocks(format, SIZE, &[level], &packed_by(ZSTD));
        let found = picture_in(&file);

        assert_eq!((found.width, found.height), SIZE);
        assert!(
            furthest(&found.pixels, &wanted) <= A_ROUNDING_APART,
            "{format:?}"
        );
    }
}

#[test]
fn one_red_block_without_holes_is_opaque_where_the_same_one_with_them_is_not() {
    const WITHOUT_HOLES: u32 = 131;

    let of_the_lesser_end_first = [0x00, 0x00, 0x00, 0xF8, 0xE4, 0xE4, 0xE4, 0xE4].to_vec();
    let with_holes = around_blocks(
        Format::Bc1Unorm,
        (4, 4),
        &[of_the_lesser_end_first],
        &WriteOptions::default(),
    );
    let without = with_a_number(&with_holes, FORMAT_AT, WITHOUT_HOLES);

    let row = |bytes: &[u8]| picture_in(bytes).pixels[..4].to_vec();

    assert_eq!(
        row(&with_holes),
        [[0, 0, 0, 255], [255, 0, 0, 255], [128, 0, 0, 255], [0; 4]]
    );
    assert_eq!(row(&without)[3], [0, 0, 0, 255]);
}

fn with_a_number(bytes: &[u8], at: usize, number: u32) -> Vec<u8> {
    let mut bytes = bytes.to_vec();

    bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());

    bytes
}

fn refused(bytes: &[u8]) -> Option<Unsupported> {
    match read(bytes) {
        Err(Error::Unsupported(unsupported)) => Some(unsupported),
        _ => None,
    }
}

#[test]
fn a_file_of_a_shape_or_a_form_we_do_not_read_is_refused_by_what_it_is() {
    const ASTC: u32 = 157;
    const ZLIB: u32 = 3;

    let level = vec![vec![0x40; 16]];
    let plain = around_blocks(
        Format::Bc7Srgb,
        (4, 4),
        &level,
        &packed_by(Supercompression::None),
    );
    let with = |at, number| with_a_number(&plain, at, number);
    let saying = |key, value: &[u8]| {
        around_blocks(
            Format::Bc7Srgb,
            (4, 4),
            &level,
            &WriteOptions {
                supercompression: Supercompression::None,
                key_values: &[(key, value)],
            },
        )
    };

    assert!(read(&plain).is_ok());
    assert!(read(&saying("KTXswizzle", b"rgba\0")).is_ok());

    assert_eq!(
        refused(&with(FORMAT_AT, ASTC)),
        Some(Unsupported::Ktx2Format(ASTC))
    );
    assert_eq!(refused(&with(LAYERS_AT, 2)), Some(Unsupported::Ktx2Shape));
    assert_eq!(refused(&with(HEIGHT_AT, 0)), Some(Unsupported::Ktx2Shape));
    assert_eq!(
        refused(&with(PACKED_BY_AT, ZLIB)),
        Some(Unsupported::Ktx2Packing(ZLIB))
    );
    assert_eq!(
        refused(&saying("KTXorientation", b"ru\0")),
        Some(Unsupported::Ktx2Laying)
    );
    assert_eq!(
        refused(&saying("KTXswizzle", b"rrrg\0")),
        Some(Unsupported::Ktx2Laying)
    );
}

fn described_by(mut file: Vec<u8>, at: usize, byte: u8) -> Vec<u8> {
    let description = file[DESCRIPTION_AT..]
        .first_chunk::<4>()
        .map(|four| u32::from_le_bytes(*four) as usize)
        .expect("where it is described");

    file[description + at] = byte;

    file
}

#[test]
fn two_channels_in_the_place_of_colours_are_refused() {
    const RED_WITH_GREEN_FOR_ALPHA: u8 = 5;

    let file = by_basis(&sloped(8, 8, true), BasisCodec::UastcLdr4x4, None);
    let file = described_by(file, CHANNEL_WITHIN_A_DESCRIPTION, RED_WITH_GREEN_FOR_ALPHA);

    assert_eq!(refused(&file), Some(Unsupported::Ktx2Channels));
}

#[test]
fn a_form_of_basis_universal_other_than_the_two_is_refused() {
    const SQUEEZED_AGAIN: u32 = 5;
    const SAID_OF_WHAT_IS_SHARED_AT: usize = 64;
    const ANY_OFFSET_AND_LENGTH_AT: usize = FIRST_LEVEL_AT + 4;

    let file = by_basis(&sloped(1, 1, true), BasisCodec::UastcLdr4x4, None);
    let file = described_by(file, MODEL_WITHIN_A_DESCRIPTION, MODEL_OF_XUASTC);

    let file = with_a_number(&file, PACKED_BY_AT, SQUEEZED_AGAIN);
    let file = with_a_number(&file, FIRST_LEVEL_AT + 16, 0);
    let file = with_a_number(
        &file,
        SAID_OF_WHAT_IS_SHARED_AT,
        ANY_OFFSET_AND_LENGTH_AT as u32,
    );
    let file = with_a_number(&file, SAID_OF_WHAT_IS_SHARED_AT + 8, 12);

    assert_eq!(refused(&file), Some(Unsupported::Ktx2Basis));
}

#[test]
fn a_file_that_is_cut_short_or_lies_of_its_size_is_refused_before_room_is_made() {
    let is_damaged = |bytes: &[u8]| {
        matches!(
            read(bytes),
            Err(Error::DamagedPicture { coded: Coded::Ktx2 })
        )
    };
    let level = vec![vec![0x40; 64]];

    for packed in [Supercompression::None, ZSTD] {
        let whole = around_blocks(Format::Bc7Srgb, (8, 8), &level, &packed_by(packed));

        let wide = with_a_number(&whole, WIDTH_AT, LONGEST_SIDE);
        let too_wide = with_a_number(&whole, WIDTH_AT, LONGEST_SIDE + 1);
        let deep = with_a_number(&whole, LEVELS_AT, 5);

        assert!(is_damaged(&wide) && is_damaged(&deep));
        assert!(matches!(read(&too_wide), Err(Error::PictureSize { .. })));

        for length in 12..whole.len() {
            assert!(is_damaged(&whole[..length]), "{length}");
        }
    }
}

#[test]
fn the_curve_of_blocks_is_the_one_their_role_asks_for() {
    let level = vec![vec![0x40; 16]];
    let file = |format| around_blocks(format, (4, 4), &level, &packed_by(Supercompression::None));
    let coding = |format, role| {
        Texture::from_source(&file(format), role)
            .expect("a texture")
            .coding
    };

    assert_eq!(
        coding(Format::Bc7Unorm, Role::Colour),
        Coding::FourCurvedChannelBlocks
    );
    assert_eq!(
        coding(Format::Bc7Srgb, Role::Normal),
        Coding::FourChannelBlocks
    );
}

pub fn with_primaries(bytes: &[u8], primaries: u8) -> Vec<u8> {
    const SAID_WITHIN_THE_DESCRIPTION_AT: usize = 13;

    let mut whole = bytes.to_vec();

    let description = whole[DESCRIPTION_AT..]
        .first_chunk()
        .copied()
        .map(u32::from_le_bytes)
        .expect("where it is described");

    whole[description as usize + SAID_WITHIN_THE_DESCRIPTION_AT] = primaries;
    whole
}

#[test]
fn the_colours_a_ktx2_says_its_picture_is_of_are_heeded_by_what_is_a_colour_alone() {
    const OF_DISPLAY_P3: u8 = 10;
    const OF_BT2020: u8 = 4;
    const OF_ACES: u8 = 11;

    let drawn = sloped(16, 16, false);
    let level = in_blocks(Coding::FourCurvedChannelBlocks, 16, 16, &drawn.pixels);

    let files = [
        around_blocks(Format::Bc7Srgb, (16, 16), &[level], &packed_by(ZSTD)),
        by_basis(&drawn, BasisCodec::UastcLdr4x4, None),
    ];

    for file in &files {
        for (primaries, wanted) in [
            (OF_DISPLAY_P3, ColoursIn::DisplayP3),
            (OF_BT2020, ColoursIn::Working),
            (OF_ACES, ColoursIn::Bt709),
        ] {
            let bytes = with_primaries(file, primaries);
            let read = |role, tags| {
                Texture::from_source(
                    &bytes,
                    ReadAs {
                        tags,
                        ..ReadAs::from(role)
                    },
                )
                .expect("a texture")
            };

            let as_a_colour = read(Role::Colour, Tags::Heeded);
            let as_data = read(Role::RoughnessAndMetalness, Tags::Heeded);
            let in_working = read(Role::Colour, Tags::IntoTheWorkingSpace);

            assert_eq!(as_a_colour.colours, wanted);
            assert_eq!(as_data.colours, ColoursIn::Bt709);
            assert_eq!(in_working.colours, ColoursIn::Working);
            assert_eq!(
                in_working.levels[0] == as_a_colour.levels[0],
                wanted == ColoursIn::Working
            );
            assert_eq!(
                is_told_otherwise_than_srgb(&bytes),
                wanted != ColoursIn::Bt709
            );
        }
    }
}

#[test]
fn a_ktx2_is_seen_as_another_decoder_unfolds_it_and_one_of_two_channels_is_refused() {
    let drawn = sloped(37, 21, true);

    let blocks = |coding, format| {
        let level = in_blocks(coding, 37, 21, &drawn.pixels);

        around_blocks(format, (37, 21), &[level], &packed_by(ZSTD))
    };
    let as_another_decoder_does = imgio::decode_to_buffer(
        Format::Bc7Unorm,
        &in_blocks(Coding::FourCurvedChannelBlocks, 37, 21, &drawn.pixels),
        37,
        21,
    )
    .expect("a picture");
    let seen = shown_in_srgb(&blocks(Coding::FourCurvedChannelBlocks, Format::Bc7Srgb))
        .expect("a picture");

    assert_eq!((seen.width, seen.height), (37, 21));
    assert_eq!(seen.pixels.as_flattened(), &as_another_decoder_does[..]);
    assert!(matches!(
        shown_in_srgb(&blocks(Coding::TwoChannelBlocks, Format::Bc5Unorm)),
        Err(Error::Unsupported(Unsupported::TwoChannelsAsAPicture))
    ));
}
