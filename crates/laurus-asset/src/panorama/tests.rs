use std::f64::consts::PI;

use exr::prelude::{
    Blocks, Compression, Encoding, Image, ImageAttributes, Layer, LayerAttributes, LineOrder,
    SpecificChannels, Vec2, WritableImage as _,
    attribute::{Chromaticities, EnvironmentMap},
};
use half::f16;
use laurus_color::Primaries;
use laurus_core::Coding;

use super::{
    ACROSS_A_BLOCK, MOST_ACROSS_A_PANORAMA, Panorama, levels::Rungs, opened, shared_exponent,
    sky_shown_in_srgb, solid_angle_in,
};
use crate::{
    block,
    error::{Coded, Error, Unsupported},
};

type Painted<'a> = &'a (dyn Fn(u32, u32) -> [f32; 3] + Sync);

const GREY: Painted<'_> = &|_, _| [0.5; 3];

fn four_bytes_of(light: [f32; 3]) -> [u8; 4] {
    let brightest = light.into_iter().fold(0.0, f32::max);

    if brightest <= 0.0 {
        return [0; 4];
    }

    let exponent = brightest.log2().floor() as i32 + 1;
    let [red, green, blue] = light.map(|part| (part * 2.0_f32.powi(8 - exponent)).min(255.0) as u8);

    [red, green, blue, (exponent + 128) as u8]
}

fn in_runs(row: &[[u8; 4]]) -> Vec<u8> {
    let [high, low] = (row.len() as u16).to_be_bytes();

    let mut bytes = vec![2, 2, high, low];

    for channel in 0..4 {
        for same in row.chunk_by(|one, other| one[channel] == other[channel]) {
            for run in same.chunks(127) {
                match run {
                    [one] => bytes.extend([1, one[channel]]),
                    [first, ..] => bytes.extend([128 + run.len() as u8, first[channel]]),
                    [] => {}
                }
            }
        }
    }

    bytes
}

fn by_repeats(row: &[[u8; 4]]) -> Vec<u8> {
    row.chunk_by(|one, other| one == other)
        .flat_map(|same| {
            let mut again = same.len() - 1;
            let mut bytes = same[0].to_vec();

            while again > 0 {
                bytes.extend([1, 1, 1, (again & 0xff) as u8]);
                again >>= 8;
            }

            bytes
        })
        .collect()
}

fn radiance(
    [width, height]: [u32; 2],
    said: &str,
    laid: &str,
    coded: fn(&[[u8; 4]]) -> Vec<u8>,
    painted: Painted<'_>,
) -> Vec<u8> {
    let mut bytes = format!("#?RADIANCE\n{said}FORMAT=32-bit_rle_rgbe\n\n{laid}\n").into_bytes();

    for y in 0..height {
        let row: Vec<[u8; 4]> = (0..width).map(|x| four_bytes_of(painted(x, y))).collect();

        bytes.extend(coded(&row));
    }

    bytes
}

pub(crate) fn in_radiance(sides: [u32; 2], painted: Painted<'_>) -> Vec<u8> {
    let laid = format!("-Y {} +X {}", sides[1], sides[0]);

    radiance(sides, "", &laid, in_runs, painted)
}

pub(crate) fn in_old_radiance(sides: [u32; 2], painted: Painted<'_>) -> Vec<u8> {
    let laid = format!("-Y {} +X {}", sides[1], sides[0]);

    radiance(sides, "EXPOSURE=1.0\n", &laid, by_repeats, painted)
}

pub(crate) fn in_openexr(
    [width, height]: [u32; 2],
    compression: Compression,
    (chromaticities, environment_map): (Option<Chromaticities>, Option<EnvironmentMap>),
    painted: Painted<'_>,
) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());

    let blocks = match compression {
        Compression::PIZ => Blocks::Tiles(Vec2(16, 16)),
        _ => Blocks::ScanLines,
    };
    let layer = Layer::new(
        (width as usize, height as usize),
        LayerAttributes {
            environment_map,
            ..LayerAttributes::default()
        },
        Encoding {
            compression,
            blocks,
            line_order: LineOrder::Increasing,
        },
        SpecificChannels::rgb(|Vec2(x, y)| {
            let [red, green, blue] = painted(x as u32, y as u32);

            (red, green, blue)
        }),
    );
    let mut image = Image::from_layer(layer);

    image.attributes = ImageAttributes {
        chromaticities,
        ..image.attributes
    };
    image
        .write()
        .non_parallel()
        .to_buffered(&mut bytes)
        .expect("an OpenEXR file");

    bytes.into_inner()
}

pub(crate) fn plain_openexr(sides: [u32; 2], painted: Painted<'_>) -> Vec<u8> {
    in_openexr(sides, Compression::ZIP16, (None, None), painted)
}

fn texels(of: &Panorama, level: usize) -> Vec<[f32; 3]> {
    let (width, height) = Coding::level_of(of.texture.width, of.texture.height, level as u32);

    let [width, height] = [width, height].map(|side| side as usize);
    let across = width.div_ceil(ACROSS_A_BLOCK);

    let blocks: Vec<[[f32; 3]; block::PIXELS]> = of.texture.levels[level]
        .as_chunks::<{ block::BYTES }>()
        .0
        .iter()
        .map(|block| {
            let mut lit = [[0.0; 3]; block::PIXELS];

            bcdec_rs::bc6h_float(block, lit.as_flattened_mut(), ACROSS_A_BLOCK * 3, false);

            lit
        })
        .collect();

    (0..width * height)
        .map(|at| {
            let (x, y) = (at % width, at / width);

            blocks[y / ACROSS_A_BLOCK * across + x / ACROSS_A_BLOCK]
                [y % ACROSS_A_BLOCK * ACROSS_A_BLOCK + x % ACROSS_A_BLOCK]
        })
        .collect()
}

fn texels_from_afar(of: &Panorama, level: usize) -> Vec<[f32; 3]> {
    of.from_afar.levels[level]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|texel| shared_exponent::unpacked(*texel))
        .collect()
}

fn cooked(bytes: &[u8]) -> Panorama {
    Panorama::from_source(bytes).expect("a panorama")
}

fn near(one: [f32; 3], other: [f32; 3], within: f32) -> bool {
    one.into_iter()
        .zip(other)
        .all(|(one, other)| (one - other).abs() <= within)
}

fn grey_of(light: f32) -> [f32; 3] {
    [light; 3]
}

#[test]
fn a_sky_reads_the_same_from_every_file_it_may_be_in() {
    let painted: Painted<'_> = &|x, y| grey_of(if x < 200 { 0.25 } else { 1.0 + (y / 64) as f32 });
    let sides = [640, 320];

    let files = [
        in_radiance(sides, painted),
        in_old_radiance(sides, painted),
        plain_openexr(sides, painted),
        in_openexr(sides, Compression::PIZ, (None, None), painted),
        in_openexr(sides, Compression::RLE, (None, None), painted),
        in_openexr(sides, Compression::Uncompressed, (None, None), painted),
    ];

    for (nth, file) in files.iter().enumerate() {
        let found = cooked(file);

        assert_eq!((found.texture.width, found.texture.height), (640, 320));
        assert_eq!(found.texture.levels.len(), 10);

        for (at, light) in (0..).zip(texels(&found, 0)) {
            let expected = painted(at % 640, at / 640);

            assert!(
                near(light, expected, 0.02),
                "file {nth}, texel {at}: {light:?}, not {expected:?}"
            );
        }
    }
}

#[test]
fn rows_written_from_below_or_from_the_right_are_turned_back() {
    let painted: Painted<'_> = &|x, y| grey_of((1 + x + 16 * y) as f32);
    let as_laid =
        |laid: &str, painted: Painted<'_>| cooked(&radiance([16, 8], "", laid, in_runs, painted));

    let upright = as_laid("-Y 8 +X 16", painted);
    let from_below = as_laid("+Y 8 +X 16", &|x, y| painted(x, 7 - y));
    let from_the_right = as_laid("-Y 8 -X 16", &|x, y| painted(15 - x, y));

    assert_eq!(upright, from_below);
    assert_eq!(upright, from_the_right);
}

#[test]
fn light_is_brought_from_what_the_file_says_of_its_primaries() {
    let red: Painted<'_> = &|_, _| [1.0, 0.0, 0.0];
    let into_working = |primaries: Primaries| {
        let into = primaries.adapted_to(Primaries::WORKING).expect("a matrix");

        [into.rows[0][0], into.rows[1][0], into.rows[2][0]].map(|part| part.max(0.0) as f32)
    };
    let of_p3 = Chromaticities {
        red: Vec2(0.680, 0.320),
        green: Vec2(0.265, 0.690),
        blue: Vec2(0.150, 0.060),
        white: Vec2(0.3127, 0.3290),
    };
    let first = |bytes: &[u8]| texels(&cooked(bytes), 0)[0];

    let said_in_radiance = radiance(
        [16, 8],
        "PRIMARIES= 0.680 0.320 0.265 0.690 0.150 0.060 0.3127 0.3290\n",
        "-Y 8 +X 16",
        in_runs,
        red,
    );
    let said_in_openexr = in_openexr([16, 8], Compression::ZIP16, (Some(of_p3), None), red);

    let bt709 = into_working(Primaries::BT709);
    let p3 = into_working(Primaries::DISPLAY_P3);

    assert!(!near(bt709, p3, 0.05));
    assert!(near(first(&in_radiance([16, 8], red)), bt709, 0.005));
    assert!(near(first(&plain_openexr([16, 8], red)), bt709, 0.005));
    assert!(near(first(&said_in_radiance), p3, 0.005));
    assert!(near(first(&said_in_openexr), p3, 0.005));
}

#[test]
fn a_coarser_level_weighs_every_row_by_the_sky_it_covers() {
    let sides = [64, 32];
    let mean = |painted: Painted<'_>| {
        let found = cooked(&plain_openexr(sides, painted));

        texels(&found, found.texture.levels.len() - 1)[0][0]
    };
    let near_the_poles: Painted<'_> = &|_, y| grey_of(if (4..28).contains(&y) { 1.0 } else { 3.0 });

    let covered: f64 = (0..32)
        .map(|row| {
            let light = f64::from(near_the_poles(0, row)[0]);

            light * solid_angle_in(row, 64, 32) * 64.0 / (4.0 * PI)
        })
        .sum();

    assert!((mean(GREY) - 0.5).abs() < 0.002);
    assert!((f64::from(mean(near_the_poles)) - covered).abs() < 0.01);
}

const SUN_ACROSS: f64 = 1.2 * PI / 180.0;

pub(crate) fn sunny(bearing: f64, up: f64) -> impl Fn(u32, u32) -> [f32; 3] {
    let toward = [
        up.cos() * bearing.sin(),
        up.sin(),
        -up.cos() * bearing.cos(),
    ];

    move |x, y| {
        let (along, down) = (
            ((f64::from(x) + 0.5) / 1024.0 - 0.5) * 2.0 * PI,
            (f64::from(y) + 0.5) / 512.0 * PI,
        );

        let cosine = down.sin() * along.sin() * toward[0] + down.cos() * toward[1]
            - down.sin() * along.cos() * toward[2];

        if cosine > (SUN_ACROSS / 2.0).cos() {
            [9000.0, 8000.0, 6000.0]
        } else {
            [0.2, 0.3, 0.6]
        }
    }
}

fn light_of_all(rows: &[[f32; 3]], width: u32, height: u32) -> [f64; 3] {
    let mut sum = [0.0; 3];

    for (at, light) in (0..).zip(rows) {
        for (sum, light) in sum.iter_mut().zip(light) {
            *sum += f64::from(*light) * solid_angle_in(at / width, width, height);
        }
    }

    sum
}

#[test]
fn a_sun_is_taken_out_where_it_stands_and_none_of_the_light_is_lost() {
    let (bearing, up) = (1.1, 0.7);

    let painted = sunny(bearing, up);
    let found = cooked(&plain_openexr([1024, 512], &painted));
    let sun = found.sun.expect("a sun");

    let toward = [
        up.cos() * bearing.sin(),
        up.sin(),
        -up.cos() * bearing.cos(),
    ];
    let cosine: f64 = toward
        .iter()
        .zip(sun.toward)
        .map(|(one, other)| one * f64::from(other))
        .sum();

    assert!(cosine > 0.05_f64.to_radians().cos(), "{:?}", sun.toward);
    assert!(
        (f64::from(sun.across) / SUN_ACROSS - 1.0).abs() < 0.05,
        "{}",
        sun.across
    );

    let into = Primaries::BT709
        .adapted_to(Primaries::WORKING)
        .expect("a matrix");
    let given: Vec<[f32; 3]> = (0..1024 * 512)
        .map(|at| (into * painted(at % 1024, at / 1024).map(f64::from)).map(|part| part as f32))
        .collect();
    let left = texels(&found, 0);

    let before = light_of_all(&given, 1024, 512);
    let after = light_of_all(&left, 1024, 512);

    for part in 0..3 {
        let kept = after[part] + f64::from(sun.light[part]);

        assert!((kept / before[part] - 1.0).abs() < 0.01, "{part}");
        assert!(f64::from(sun.light[part]) > after[part] * 0.1);
    }

    assert!(left.iter().flatten().all(|part| *part < 1.0));
}

#[test]
fn a_glow_about_a_sun_that_is_taken_out_is_left_without_an_edge() {
    const WIDE: u32 = 1024;
    const ROW: u32 = 128;
    const GREATEST_STEP_OF_THE_GLOW: f32 = 0.15;

    let degrees_apart = |x: u32, y: u32| {
        let [across, down] = [x as f32 - 512.0, y as f32 - ROW as f32];
        let shrunk = (ROW as f32 * PI as f32 / 512.0).sin();

        (across * shrunk).hypot(down) * 360.0 / WIDE as f32
    };
    let painted = |x, y| {
        let apart = degrees_apart(x, y);
        let glow = 1.0 + 2.0 * (-(apart / 5.0).powi(2)).exp();

        grey_of(if apart < 0.5 { 50_000.0 } else { glow })
    };

    let found = cooked(&plain_openexr([WIDE, 512], &painted));
    let first = (ROW * WIDE) as usize;

    let row = &texels(&found, 0)[first..first + WIDE as usize];

    assert!(found.sun.is_some());

    for (at, two) in row.windows(2).enumerate() {
        let step = (two[0][0] - two[1][0]).abs();

        assert!(step < GREATEST_STEP_OF_THE_GLOW, "{step} at {at}");
    }
}

#[test]
fn a_sky_without_a_sun_gives_none() {
    let clouded: Painted<'_> = &|x, _| grey_of(if x < 300 { 4.0 } else { 0.5 });
    let below: Painted<'_> = &|x, y| grey_of(if (x, y) == (400, 400) { 1e5 } else { 0.5 });
    let a_glint: Painted<'_> = &|x, y| grey_of(if (x, y) == (400, 60) { 20.0 } else { 0.5 });

    for painted in [GREY, clouded, below, a_glint, &|_, _| [0.0; 3]] {
        assert_eq!(cooked(&plain_openexr([1024, 512], painted)).sun, None);
    }
}

#[test]
fn nothing_that_is_not_finite_or_is_less_than_dark_is_kept() {
    let painted: Painted<'_> = &|x, _| match x {
        0 => [f32::NAN; 3],
        1 => [f32::INFINITY, 0.0, 0.0],
        2 => [f32::NEG_INFINITY; 3],
        3 => [-4.0, 1.0, -4.0],
        _ => [1.0; 3],
    };
    let found = cooked(&plain_openexr([64, 32], painted));

    for level in 0..found.texture.levels.len() {
        assert!(
            texels(&found, level)
                .iter()
                .flatten()
                .all(|part| part.is_finite() && *part >= 0.0)
        );
    }

    assert_eq!(texels(&found, 0)[0], [0.0; 3]);
    assert_eq!(texels(&found, 0)[2], [0.0; 3]);
}

#[test]
fn what_is_packed_unpacks_as_it_was_and_is_refused_cut_short() {
    let painted = sunny(0.3, 0.9);
    let with_a_sun = cooked(&plain_openexr([1024, 512], &painted));
    let without = cooked(&plain_openexr([16, 8], GREY));

    assert!(with_a_sun.sun.is_some());

    for panorama in [&with_a_sun, &without] {
        assert_eq!(
            &Panorama::unpacked(&panorama.packed()).expect("what was packed"),
            panorama
        );
    }

    let whole = without.packed();

    for length in 0..whole.len() {
        assert!(Panorama::unpacked(&whole[..length]).is_err(), "{length}");
    }
}

#[test]
fn what_is_no_whole_sky_is_refused_by_what_is_wrong_with_it() {
    let why = |bytes: &[u8]| Panorama::from_source(bytes).expect_err("a refusal");
    let of_radiance = |said, laid| radiance([16, 8], said, laid, in_runs, GREY);
    let cube = in_openexr(
        [16, 8],
        Compression::ZIP16,
        (None, Some(EnvironmentMap::Cube)),
        GREY,
    );
    let whole = in_radiance([16, 8], GREY);

    assert!(matches!(
        why(b"\x89PNG\r\n\x1a\n"),
        Error::Unsupported(Unsupported::SkyCoding)
    ));
    assert!(matches!(
        why(&in_radiance([16, 16], GREY)),
        Error::NotAWholeSky {
            width: 16,
            height: 16
        }
    ));
    assert!(matches!(
        why(&plain_openexr([16, 16], GREY)),
        Error::NotAWholeSky {
            width: 16,
            height: 16
        }
    ));
    assert!(matches!(
        why(&of_radiance("", "-Y 100000 +X 200000")),
        Error::SkyTooWide {
            width: 200_000,
            most: MOST_ACROSS_A_PANORAMA
        }
    ));
    assert!(matches!(
        why(&of_radiance("FORMAT=32-bit_rle_xyze\n", "-Y 8 +X 16")),
        Error::Unsupported(Unsupported::RadianceColours)
    ));
    assert!(matches!(
        why(&of_radiance("", "+X 16 -Y 8")),
        Error::Unsupported(Unsupported::RadianceLaying)
    ));
    assert!(matches!(
        why(&of_radiance("PRIMARIES= 0 0 0 0 0 0 0 0\n", "-Y 8 +X 16")),
        Error::DamagedPicture {
            coded: Coded::Radiance
        }
    ));
    assert!(matches!(
        why(&cube),
        Error::Unsupported(Unsupported::ExrCube)
    ));

    for length in 10..whole.len() {
        assert!(
            matches!(
                why(&whole[..length]),
                Error::DamagedPicture {
                    coded: Coded::Radiance
                }
            ),
            "{length}"
        );
    }

    let openexr = plain_openexr([16, 8], GREY);

    for length in 4..openexr.len() {
        assert!(
            matches!(
                why(&openexr[..length]),
                Error::DamagedPicture {
                    coded: Coded::OpenExr
                }
            ),
            "{length}"
        );
    }
}

#[test]
fn a_block_that_promises_more_than_it_covers_is_refused_before_room_is_made() {
    const PROMISES_ITS_RUNS_AT: usize = 7 * 8;

    let dark = plain_openexr([16, 8], &|_, _| [0.0; 3]);
    let mut file = in_openexr(
        [512, 256],
        Compression::DWAA(None),
        (None, None),
        &|x, y| grey_of(((x * 7 + y * 13) % 17) as f32),
    );
    let version = 2_u64.to_le_bytes();

    let begins = file
        .windows(version.len())
        .rposition(|window| window == version)
        .expect("a block of wavelets");

    assert!(Panorama::from_source(&dark).is_ok());
    assert!(Panorama::from_source(&file).is_ok());

    let promised = begins + PROMISES_ITS_RUNS_AT;

    file[promised..promised + 8].copy_from_slice(&(1_u64 << 59).to_le_bytes());

    assert!(matches!(
        Panorama::from_source(&file),
        Err(Error::DamagedPicture {
            coded: Coded::OpenExr
        })
    ));
}

#[test]
fn a_sky_is_shown_small_as_it_lies_out_of_every_file_it_may_be_in() {
    let painted: Painted<'_> = &|x, y| match (x < 700, y < 350) {
        (true, true) => [0.1, 0.2, 0.9],
        (false, true) => [0.9, 0.2, 0.1],
        _ => [0.05; 3],
    };
    let sides = [1400, 700];

    for file in [
        in_radiance(sides, painted),
        plain_openexr(sides, painted),
        in_openexr(sides, Compression::PIZ, (None, None), painted),
    ] {
        let shown = sky_shown_in_srgb(&file).expect("a sky shown small");
        let at = |x: u32, y: u32| shown.pixels[(y * shown.width + x) as usize];

        let ([left, right], below) = ([at(100, 60), at(400, 60)], at(250, 200));

        assert_eq!((shown.width, shown.height), (512, 256));
        assert!(left[2] > left[0] && right[0] > right[2]);
        assert!(below[0] < left[2] && below[0].abs_diff(below[2]) <= 2);
        assert!(shown.pixels.iter().all(|pixel| pixel[3] == u8::MAX));
    }
}

#[test]
fn a_dark_sky_and_a_bright_one_are_shown_by_their_own_middle_and_a_sun_moves_neither() {
    const MIDDLE_GREY: u8 = 118;

    let shown = |light: f32| {
        let painted = move |x, y| grey_of(if (x, y) == (300, 60) { 1e6 } else { light });
        let sky = sky_shown_in_srgb(&plain_openexr([1024, 512], &painted)).expect("a sky");

        [sky.pixels[0][1], sky.pixels[30 * 512 + 150][1]]
    };

    for light in [1e-4, 0.5, 4000.0] {
        let [around, sun] = shown(light);

        assert!(around.abs_diff(MIDDLE_GREY) <= 1, "{light}: {around}");
        assert_eq!(sun, u8::MAX, "{light}");
    }

    let night = sky_shown_in_srgb(&plain_openexr([64, 32], &|_, _| [0.0; 3])).expect("a sky");

    assert!(night.pixels.iter().all(|pixel| *pixel == [0, 0, 0, 255]));
}

fn clouded(x: u32, y: u32) -> [f32; 3] {
    let grain =
        (x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca6b)).wrapping_mul(0xc2b2_ae35);
    let uneven = 1.0 + (grain >> 24) as f32 / 255.0 * 0.1;

    let [along, down] = [x as f32 / 512.0, y as f32 / 256.0].map(|share| share * 2.0 * PI as f32);

    let billows = (along * 3.0 + (down * 5.0).sin()).sin() * (down * 4.0 + along).cos();
    let cloud = ((billows - 0.2) * 6.0).clamp(0.0, 1.0);

    [[0.3, 6.0], [0.6, 5.5], [1.6, 5.0]].map(|[sky, lit]| (sky + (lit - sky) * cloud) * uneven)
}

#[test]
fn as_much_light_comes_from_every_side_once_a_sky_is_in_blocks_and_every_texel_is_near_its_own() {
    const SIDES: [u32; 2] = [512, 256];
    const ACROSS_A_SIDE_LOOKED_TO: usize = 64;
    const MOST_OFF_FROM_A_SIDE: f64 = 0.003;
    const MOST_OFF_FROM_AFAR: f64 = 0.0015;
    const MOST_OFF_FROM_ALL: f64 = 0.0015;
    const MOST_STOPS_OFF: f64 = 0.03;

    let found = cooked(&plain_openexr(SIDES, &clouded));
    let into = Primaries::BT709
        .adapted_to(Primaries::WORKING)
        .expect("a matrix");

    let given: Vec<[f32; 3]> = (0..SIDES[0] * SIDES[1])
        .map(|at| {
            let texel =
                clouded(at % SIDES[0], at / SIDES[0]).map(|part| f16::from_f32(part).to_f32());

            (into * texel.map(f64::from)).map(|part| part as f32)
        })
        .collect();
    let kept = texels(&found, 0);

    let from = |light: &[[f32; 3]], width: usize, side: usize, channel: usize| -> f64 {
        let across = width * ACROSS_A_SIDE_LOOKED_TO / SIDES[0] as usize;
        let sides_along = width / across;

        let (left, top) = (side % sides_along * across, side / sides_along * across);

        (0..across * across)
            .map(|at| {
                let row = top + at / across;
                let solid_angle = solid_angle_in(row as u32, width as u32, width as u32 / 2);

                f64::from(light[row * width + left + at % across][channel]) * solid_angle
            })
            .sum()
    };

    let from_afar = [0, 1, 2].map(|level| texels_from_afar(&found, level));
    let each = [(&kept, 512, MOST_OFF_FROM_A_SIDE)].into_iter().chain(
        from_afar
            .iter()
            .zip([256, 128, 64])
            .map(|(light, width)| (light, width, MOST_OFF_FROM_AFAR)),
    );

    for (kept, width, most_off) in each {
        for side in 0..8 * 4 {
            for channel in 0..3 {
                let wanted = from(&given, SIDES[0] as usize, side, channel);
                let light = from(kept, width, side, channel);

                assert!(
                    (light / wanted - 1.0).abs() < most_off,
                    "{width} across, side {side}: {light}, and not {wanted}"
                );
            }
        }
    }

    let [all_given, all_kept] =
        [&given, &kept].map(|light| light_of_all(light, SIDES[0], SIDES[1]));

    for (given, kept) in all_given.into_iter().zip(all_kept) {
        assert!(
            (kept / given - 1.0).abs() < MOST_OFF_FROM_ALL,
            "{kept} of {given}"
        );
    }

    let squares: f64 = given
        .as_flattened()
        .iter()
        .zip(kept.as_flattened())
        .map(|(given, kept)| f64::from((kept / given).log2()).powi(2))
        .sum();
    let off_by = (squares / (given.len() * 3) as f64).sqrt();

    assert!(off_by < MOST_STOPS_OFF, "{off_by}");
}

#[test]
fn a_sky_as_wide_as_any_given_away_is_read_and_a_wider_one_is_told_the_most_there_may_be() {
    let row_of =
        |width: u32, light: [f32; 3]| by_repeats(&vec![four_bytes_of(light); width as usize]);
    let sky = |width: u32| {
        let height = width / 2;
        let head = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n");
        let last = row_of(width, [2.0; 3]);

        [
            head.into_bytes(),
            row_of(width, [1.0; 3]).repeat(height as usize - 1),
            last,
        ]
        .concat()
    };

    let widest = sky(MOST_ACROSS_A_PANORAMA);
    let opened = opened(&widest).expect("the widest sky");
    let mut seen = Vec::new();

    opened
        .rows(12_286..12_288, |first, rows| {
            seen.push((first, rows.len(), rows[0], rows[rows.len() - 1]));

            Ok(())
        })
        .expect("its last rows");

    assert_eq!(MOST_ACROSS_A_PANORAMA, 24_576);
    assert_eq!(seen, [(12_286, 2 * 24_576, [1.0; 3], [2.0; 3])]);

    let wider = Panorama::from_source(&sky(24_580)).expect_err("a refusal");

    assert_eq!(
        wider.to_string(),
        "the picture of a sky is 24580 texels across, and at most 24576 are read"
    );
}

#[test]
fn a_sky_read_a_few_rows_at_a_time_is_cooked_as_one_read_whole() {
    for (width, height) in [(64, 32), (90, 45), (22, 11), (2, 1)] {
        let texels: Vec<[f32; 3]> = (0..width * height)
            .map(|at| clouded(at % width, at / width))
            .collect();
        let across = width as usize;

        let mut whole = Rungs::of(width, height);

        whole.takes(0, &texels);

        let whole = whole.done();

        assert_eq!(
            whole[0].levels.len() as u32,
            Coding::most_levels(width, height)
        );

        for at_once in [1, 3, 5, 8] {
            let mut little_by_little = Rungs::of(width, height);

            for (nth, rows) in texels.chunks(across * at_once).enumerate() {
                little_by_little.takes(nth * at_once, rows);
            }

            assert_eq!(little_by_little.done(), whole, "{at_once} rows of {width}");
        }
    }
}

#[test]
fn a_sky_in_tiles_is_read_whole_and_one_whose_tiles_hold_too_much_of_it_is_refused() {
    const BYTES_THAT_SAY_HOW_LONG: usize = 4;

    let painted: Painted<'_> = &|x, y| [x as f32, y as f32, 1.0];
    let file = in_openexr([128, 64], Compression::PIZ, (None, None), painted);
    let opened = opened(&file).expect("a sky in tiles");
    let mut rows_seen = 0;

    opened
        .rows(9..40, |first, rows| {
            for (at, texel) in rows.iter().enumerate() {
                let (x, y) = (at % 128, first + at / 128);

                assert_eq!(*texel, [x as f32, y as f32, 1.0]);
            }

            rows_seen += rows.len() / 128;

            Ok(())
        })
        .expect("its rows");

    assert_eq!(rows_seen, 31);

    let mut in_great_tiles = file;

    let mut says = |named: &[u8], numbers: &[i32]| {
        let at = in_great_tiles
            .windows(named.len())
            .position(|window| window == named)
            .expect("an attribute")
            + named.len()
            + BYTES_THAT_SAY_HOW_LONG;

        for (nth, number) in numbers.iter().enumerate() {
            in_great_tiles[at + nth * 4..at + nth * 4 + 4].copy_from_slice(&number.to_le_bytes());
        }
    };

    says(b"dataWindow\0box2i\0", &[0, 0, 24_575, 12_287]);
    says(b"displayWindow\0box2i\0", &[0, 0, 24_575, 12_287]);
    says(b"tiles\0tiledesc\0", &[3072, 3072]);

    assert!(matches!(
        Panorama::from_source(&in_great_tiles),
        Err(Error::Unsupported(Unsupported::ExrTiles))
    ));
}
