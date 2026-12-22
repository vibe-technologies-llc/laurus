use image_webp::{ColorType, WebPEncoder};
use laurus_color::{ColoursIn, Transfer};

use super::{
    super::{
        Picture, decoded,
        told::{Misread, told_by},
    },
    Coloured, is_told_otherwise_than_srgb, misread_of, shown_in_srgb,
};
use crate::{
    cells::{ReadAs, Tags},
    texture::{Role, Texture},
};

const SIDE: u32 = 4;
const COLOURS: [[u8; 3]; 5] = [
    [128, 128, 128],
    [200, 120, 60],
    [60, 100, 140],
    [90, 140, 80],
    [150, 130, 170],
];
const ADOBE_RGB_BY_LITTLE_CMS: [[u8; 3]; 5] = [
    [129, 129, 129],
    [224, 121, 53],
    [20, 100, 143],
    [53, 141, 75],
    [159, 131, 173],
];
const ADOBE_RGB: [[f64; 3]; 3] = [
    [0.609_74, 0.311_11, 0.019_47],
    [0.205_28, 0.625_67, 0.060_87],
    [0.149_19, 0.063_22, 0.744_57],
];
const POWER_OF_ADOBE_RGB: f64 = 563.0 / 256.0;
const DISPLAY_P3_BY_CODES: [u8; 4] = [12, 13, 0, 1];
const PHOTOGRAPH: &[u8] = include_bytes!("../../../tests/coloured.jpg");

#[derive(Clone, Copy, Default)]
struct Said<'a> {
    codes: Option<[u8; 4]>,
    profile: Option<&'a [u8]>,
    is_srgb: bool,
    gamma: Option<f32>,
    primaries: Option<[(f32, f32); 4]>,
}

fn fixed(value: f64) -> [u8; 4] {
    ((value * 65_536.0).round() as i32).to_be_bytes()
}

pub fn of_a_power(power: f64) -> Vec<u8> {
    [
        b"curv\0\0\0\0\0\0\0\x01",
        &((power * 256.0).round() as u16).to_be_bytes()[..],
        &[0, 0],
    ]
    .concat()
}

pub fn of_a_table(power: f64) -> Vec<u8> {
    let steps: u32 = 1024;

    let mut curve = b"curv\0\0\0\0".to_vec();

    curve.extend(steps.to_be_bytes());
    curve.extend((0..steps).flat_map(|step| {
        let light = (f64::from(step) / f64::from(steps - 1)).powf(power);

        ((light * 65_535.0).round() as u16).to_be_bytes()
    }));

    curve
}

pub fn of_pieces(kind: u16, said: &[f64]) -> Vec<u8> {
    let mut curve = b"para\0\0\0\0".to_vec();

    curve.extend(kind.to_be_bytes());
    curve.extend([0, 0]);
    curve.extend(said.iter().copied().flat_map(fixed));
    curve
}

pub fn profile_of(colours: &[u8; 4], tags: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut profile = vec![0; 128];
    let mut at = 132 + tags.len() * 12;

    profile[16..20].copy_from_slice(colours);
    profile[20..24].copy_from_slice(b"XYZ ");
    profile[36..40].copy_from_slice(b"acsp");
    profile.extend((tags.len() as u32).to_be_bytes());

    for (named, held) in tags {
        profile.extend(*named);
        profile.extend((at as u32).to_be_bytes());
        profile.extend((held.len() as u32).to_be_bytes());
        at += held.len();
    }

    profile.extend(tags.iter().flat_map(|(_, held)| held.iter().copied()));
    profile
}

pub fn profile_of_adobe_rgb(curve: &[u8]) -> Vec<u8> {
    let [red, green, blue] = ADOBE_RGB.map(|colourant| {
        let mut held = b"XYZ \0\0\0\0".to_vec();

        held.extend(colourant.into_iter().flat_map(fixed));
        held
    });

    profile_of(
        b"RGB ",
        &[
            (b"rXYZ", red),
            (b"gXYZ", green),
            (b"bXYZ", blue),
            (b"rTRC", curve.to_vec()),
            (b"gTRC", curve.to_vec()),
            (b"bTRC", curve.to_vec()),
        ],
    )
}

fn png_of(
    (side, depth): (u32, png::BitDepth),
    samples: &[u8],
    colours: png::ColorType,
    said: Said<'_>,
) -> Vec<u8> {
    let mut bytes = Vec::new();

    let bytes_of_a_texel = colours.samples() * depth as usize / 8;
    let texels = (samples.len() / bytes_of_a_texel) as u32;
    let mut info = png::Info::with_size(side, texels / side);

    info.color_type = colours;
    info.bit_depth = depth;
    info.icc_profile = said.profile.map(Into::into);
    info.source_gamma = said.gamma.map(png::ScaledFloat::new);
    info.source_chromaticities = said
        .primaries
        .map(|[white, red, green, blue]| png::SourceChromaticities::new(white, red, green, blue));

    let mut encoder = png::Encoder::with_info(&mut bytes, info).expect("an encoder");

    if said.is_srgb {
        encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    }

    let mut writer = encoder.write_header().expect("a header");

    if let Some(codes) = said.codes {
        writer
            .write_chunk(png::chunk::cICP, &codes)
            .expect("the codes");
    }

    writer.write_image_data(samples).expect("samples");
    drop(writer);
    bytes
}

fn drawn(said: Said<'_>) -> Vec<u8> {
    png_of(
        (COLOURS.len() as u32, png::BitDepth::Eight),
        COLOURS.as_flattened(),
        png::ColorType::Rgb,
        said,
    )
}

pub fn with_a_profile(profile: &[u8]) -> Vec<u8> {
    drawn(Said {
        profile: Some(profile),
        ..Said::default()
    })
}

pub fn told_by_codes_and_by_gamma() -> [Vec<u8>; 2] {
    [
        drawn(Said {
            codes: Some(DISPLAY_P3_BY_CODES),
            ..Said::default()
        }),
        drawn(Said {
            gamma: Some(1.0 / 2.2),
            primaries: Some([(0.345_7, 0.358_5), (0.64, 0.33), (0.21, 0.71), (0.15, 0.06)]),
            ..Said::default()
        }),
    ]
}

pub fn jpeg_with(profile: &[u8]) -> Vec<u8> {
    let held = [&b"ICC_PROFILE\0\x01\x01"[..], profile].concat();
    let length = (held.len() as u16 + 2).to_be_bytes();

    [
        &PHOTOGRAPH[..2],
        b"\xff\xe2",
        &length,
        &held,
        &PHOTOGRAPH[2..],
    ]
    .concat()
}

pub fn webp_with(profile: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();

    let mut encoder = WebPEncoder::new(&mut bytes);

    encoder.set_icc_profile(profile.to_vec());
    encoder
        .encode(
            COLOURS.as_flattened(),
            COLOURS.len() as u32,
            1,
            ColorType::Rgb8,
        )
        .expect("a WebP file");
    bytes
}

fn colours_of(picture: &Picture) -> Vec<[u8; 3]> {
    picture
        .pixels
        .iter()
        .map(|[r, g, b, _]| [*r, *g, *b])
        .collect()
}

fn furthest(found: &[[u8; 3]], wanted: &[[u8; 3]]) -> u8 {
    assert_eq!(found.len(), wanted.len());

    found
        .as_flattened()
        .iter()
        .zip(wanted.as_flattened())
        .map(|(found, wanted)| found.abs_diff(*wanted))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_picture_of_adobe_rgb_is_seen_as_little_cms_shows_it_however_it_says_so() {
    let of_adobe_rgb = profile_of_adobe_rgb(&of_a_power(POWER_OF_ADOBE_RGB));

    let pictures = [
        with_a_profile(&of_adobe_rgb),
        with_a_profile(&profile_of_adobe_rgb(&of_a_table(POWER_OF_ADOBE_RGB))),
        with_a_profile(&profile_of_adobe_rgb(&of_pieces(0, &[POWER_OF_ADOBE_RGB]))),
        with_a_profile(&profile_of_adobe_rgb(&of_pieces(
            3,
            &[POWER_OF_ADOBE_RGB, 1.0, 0.0, 1.0, 0.0],
        ))),
        webp_with(&of_adobe_rgb),
        drawn(Said {
            gamma: Some(1.0 / POWER_OF_ADOBE_RGB as f32),
            primaries: Some([(0.312_7, 0.329), (0.64, 0.33), (0.21, 0.71), (0.15, 0.06)]),
            ..Said::default()
        }),
    ];

    for (which, bytes) in pictures.iter().enumerate() {
        let seen = shown_in_srgb(bytes).expect("a picture");
        let kept = Coloured::of(bytes, None).expect("a picture");

        assert_eq!(misread_of(bytes), None, "{which}");
        assert_eq!(kept.colours, ColoursIn::Working, "{which}");
        assert!(
            furthest(&colours_of(&seen), &ADOBE_RGB_BY_LITTLE_CMS) <= 1,
            "{which}: {:?}",
            colours_of(&seen)
        );
        assert!(
            furthest(
                &colours_of(&kept.kept_in(ColoursIn::Bt709).picture),
                &ADOBE_RGB_BY_LITTLE_CMS
            ) <= 3,
            "{which}"
        );
    }
}

#[test]
fn a_photograph_with_a_profile_is_the_one_without_it_taken_through_the_profile() {
    let profile = profile_of_adobe_rgb(&of_a_power(POWER_OF_ADOBE_RGB));
    let plain = decoded(PHOTOGRAPH).expect("a photograph");

    let as_a_png = png_of(
        (plain.width, png::BitDepth::Eight),
        plain.pixels.as_flattened(),
        png::ColorType::Rgba,
        Said {
            profile: Some(&profile),
            ..Said::default()
        },
    );
    let [photograph, copied] =
        [jpeg_with(&profile), as_a_png].map(|bytes| Coloured::of(&bytes, None).expect("a picture"));

    assert_eq!(photograph.colours, ColoursIn::Working);
    assert_eq!(photograph.picture.pixels, copied.picture.pixels);
    assert_ne!(photograph.picture.pixels, plain.pixels);
}

#[test]
fn what_is_of_display_p3_is_kept_as_it_is_and_what_says_it_is_srgb_is_not_touched() {
    let of_display_p3 = drawn(Said {
        codes: Some(DISPLAY_P3_BY_CODES),
        ..Said::default()
    });
    let kept = Coloured::of(&of_display_p3, None).expect("a picture");
    let seen = shown_in_srgb(&of_display_p3).expect("a picture");

    assert_eq!(kept.colours, ColoursIn::DisplayP3);
    assert_eq!(colours_of(&kept.picture), COLOURS);
    assert!(is_told_otherwise_than_srgb(&of_display_p3));
    assert!(colours_of(&seen)[1][0] > COLOURS[1][0]);
    assert!(colours_of(&seen)[1][2] < COLOURS[1][2]);

    let unmoved = [
        Said::default(),
        Said {
            is_srgb: true,
            ..Said::default()
        },
        Said {
            gamma: Some(0.454_55),
            ..Said::default()
        },
        Said {
            codes: Some([1, 13, 0, 1]),
            ..Said::default()
        },
    ];

    for said in unmoved {
        let bytes = drawn(said);
        let kept = Coloured::of(&bytes, None).expect("a picture");

        assert!(!is_told_otherwise_than_srgb(&bytes));
        assert_eq!(kept.colours, ColoursIn::Bt709);
        assert_eq!(colours_of(&kept.picture), COLOURS);
        assert_eq!(ReadAs::from(Role::Colour).tag_of_its_colours(&bytes), None);
    }
}

#[test]
fn codes_are_heeded_before_a_profile_and_a_profile_before_a_gamma() {
    let of_adobe_rgb = profile_of_adobe_rgb(&of_a_power(POWER_OF_ADOBE_RGB));

    let by_all = drawn(Said {
        codes: Some(DISPLAY_P3_BY_CODES),
        profile: Some(&of_adobe_rgb),
        gamma: Some(1.0),
        ..Said::default()
    });
    let by_two = drawn(Said {
        profile: Some(&of_adobe_rgb),
        gamma: Some(1.0),
        ..Said::default()
    });

    assert_eq!(
        Coloured::of(&by_all, None).expect("a picture").colours,
        ColoursIn::DisplayP3
    );
    assert_eq!(told_by(&by_two), told_by(&with_a_profile(&of_adobe_rgb)));
}

#[test]
fn what_is_said_of_colours_and_not_understood_is_told_and_read_as_srgb() {
    let of_tables = profile_of(b"RGB ", &[(b"A2B0", vec![0; 32])]);
    let of_inks = profile_of(b"CMYK", &[]);
    let whole = profile_of_adobe_rgb(&of_a_power(2.2));

    let wrong = [
        (with_a_profile(&of_tables), Misread::MadeOfTables),
        (
            with_a_profile(&of_inks),
            Misread::OtherColours { named: *b"CMYK" },
        ),
        (with_a_profile(b"no profile"), Misread::DamagedProfile),
        (
            with_a_profile(&whole[..whole.len() - 8]),
            Misread::DamagedProfile,
        ),
        (
            drawn(Said {
                codes: Some([99, 13, 0, 1]),
                ..Said::default()
            }),
            Misread::UnknownCodes {
                primaries: 99,
                curve: 13,
            },
        ),
        (
            drawn(Said {
                primaries: Some([(0.3, 0.3); 4]),
                ..Said::default()
            }),
            Misread::SpansNothing,
        ),
    ];

    for (bytes, why) in wrong {
        let read = Coloured::of(&bytes, None).expect("a picture");

        assert_eq!(misread_of(&bytes), Some(why));
        assert!(!is_told_otherwise_than_srgb(&bytes));
        assert_eq!(read.colours, ColoursIn::Bt709);
        assert_eq!(colours_of(&read.picture), COLOURS);
    }
}

#[test]
fn a_grey_picture_is_lit_by_the_one_curve_of_its_profile() {
    let profile = profile_of(b"GRAY", &[(b"kTRC", of_a_power(1.0))]);

    let bytes = png_of(
        (SIDE, png::BitDepth::Eight),
        &[0, 55, 128, 255],
        png::ColorType::Grayscale,
        Said {
            profile: Some(&profile),
            ..Said::default()
        },
    );
    let read = Coloured::of(&bytes, None).expect("a picture");
    let wanted = [0.0, 55.0, 128.0, 255.0_f64]
        .map(|step| [(Transfer::Srgb.encoded(step / 255.0) * 255.0).round() as u8; 3]);

    assert_eq!(read.colours, ColoursIn::Bt709);
    assert_eq!(colours_of(&read.picture), wanted);
}

#[test]
fn a_dark_step_that_eight_bits_would_lose_is_kept_of_a_linear_picture_of_sixteen() {
    let steps = [0_u16, 60, 120, 65_535];
    let samples: Vec<u8> = steps.iter().flat_map(|step| step.to_be_bytes()).collect();

    let bytes = png_of(
        (SIDE, png::BitDepth::Sixteen),
        &samples,
        png::ColorType::Grayscale,
        Said {
            gamma: Some(1.0),
            ..Said::default()
        },
    );
    let read = Coloured::of(&bytes, None).expect("a picture");

    assert_eq!(
        colours_of(&read.picture),
        [[0; 3], [3; 3], [6; 3], [255; 3]]
    );
}

#[test]
fn a_tag_is_heeded_by_what_is_a_colour_alone_and_asked_for_in_the_working_space_it_comes_so() {
    let [tagged, _] = told_by_codes_and_by_gamma();
    let plain = drawn(Said::default());

    let read = |bytes: &[u8], role, tags| {
        Texture::from_source(
            bytes,
            ReadAs {
                tags,
                ..ReadAs::from(role)
            },
        )
        .expect("a texture")
    };

    for role in [Role::Normal, Role::RoughnessAndMetalness] {
        for tags in [Tags::Heeded, Tags::IntoTheWorkingSpace] {
            assert_eq!(read(&tagged, role, tags), read(&plain, role, Tags::Heeded));
        }
    }

    for role in [Role::Colour, Role::CutColour { below: 128 }] {
        let [passed_over, heeded, taken] =
            [Tags::PassedOver, Tags::Heeded, Tags::IntoTheWorkingSpace]
                .map(|tags| read(&tagged, role, tags));

        assert_eq!(passed_over, read(&plain, role, Tags::Heeded));
        assert_eq!(heeded.colours, ColoursIn::DisplayP3);
        assert_eq!(heeded.levels, passed_over.levels);
        assert_eq!(taken.colours, ColoursIn::Working);
        assert_ne!(taken.levels, heeded.levels);
        assert_eq!(
            read(&plain, role, Tags::IntoTheWorkingSpace).colours,
            ColoursIn::Working
        );
    }
}
