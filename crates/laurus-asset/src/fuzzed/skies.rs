use std::fs;

use exr::prelude::{Compression, Vec2, attribute::Chromaticities};
use laurus_fuzz::{Fuzzer, Scratch, Verdict};

use super::{LARGEST_PICTURE, LONG_ENOUGH_FOR_THE_LARGEST_PICTURE, sealed};
use crate::{
    library::{
        shelf::{NOTES, PANORAMAS},
        sky_in_a_note,
    },
    model::BYTES_OF_A_NAME,
    panorama::{
        Panorama,
        kept::{
            tests::{all_in_one, with_right_digests},
            with_what_is_seen_from_afar_apart,
        },
        sky_shown_in_srgb,
        tests::{in_old_radiance, in_openexr, in_radiance},
    },
    stored::{BYTES_OF_A_HEADER, Kind},
    texture::apart::tests::with_right_digests as with_right_digests_of_levels,
};

const SIDES: [u32; 2] = [16, 8];
const BYTES_THAT_SAY_HOW: usize = 4;
const BYTES_BEFORE_A_SKY: usize = BYTES_OF_A_HEADER + BYTES_THAT_SAY_HOW;
const BYTES_THAT_SAY_THERE_IS_NO_SUN: usize = 1;
const BYTES_OF_A_LENGTH: usize = 8;
const BYTES_BEFORE_ITS_ONE_TEXTURE: usize =
    BYTES_THAT_SAY_HOW + BYTES_THAT_SAY_THERE_IS_NO_SUN + BYTES_OF_A_LENGTH;
const COMPRESSED_AS: [Compression; 9] = [
    Compression::Uncompressed,
    Compression::RLE,
    Compression::ZIP1,
    Compression::ZIP16,
    Compression::PIZ,
    Compression::PXR24,
    Compression::B44,
    Compression::B44A,
    Compression::DWAA(None),
];

fn painted(x: u32, y: u32) -> [f32; 3] {
    match (x, y) {
        (5, 2) => [9000.0, 8000.0, 7000.0],
        (_, 0..4) => [0.2, 0.3, 0.1 * x as f32],
        _ => [0.1; 3],
    }
}

fn holds(panorama: &Panorama) {
    let again = Panorama::unpacked(&panorama.packed()).expect("what was packed is read again");

    assert_eq!(&again, panorama);
}

fn is_a_sky(bytes: &[u8]) -> Verdict {
    let read = Panorama::from_source(bytes);
    let shown = sky_shown_in_srgb(bytes);

    assert_eq!(read.is_ok(), shown.is_ok());

    if let (Ok(panorama), Ok(shown)) = (&read, &shown) {
        holds(panorama);

        assert!(shown.width <= panorama.texture.width);
        assert!(shown.height <= panorama.texture.height);
        assert_eq!(shown.pixels.len() as u32, shown.width * shown.height);
    }

    Verdict::of(&read)
}

#[test]
fn a_radiance_file_of_any_bytes_is_a_sky_or_refused() {
    let seeds = [
        in_radiance(SIDES, &painted),
        in_old_radiance(SIDES, &painted),
    ];

    Fuzzer::of_bytes(seeds)
        .within(LARGEST_PICTURE)
        .no_longer_than(LONG_ENOUGH_FOR_THE_LARGEST_PICTURE)
        .each(is_a_sky);
}

#[test]
fn an_openexr_file_of_any_bytes_is_a_sky_or_refused() {
    let of_p3 = Chromaticities {
        red: Vec2(0.680, 0.320),
        green: Vec2(0.265, 0.690),
        blue: Vec2(0.150, 0.060),
        white: Vec2(0.3127, 0.3290),
    };
    let seeds = COMPRESSED_AS
        .map(|compression| in_openexr(SIDES, compression, (Some(of_p3), None), &painted));

    Fuzzer::of_bytes(seeds)
        .within(LARGEST_PICTURE)
        .no_longer_than(LONG_ENOUGH_FOR_THE_LARGEST_PICTURE)
        .each(is_a_sky);
}

#[test]
fn a_panorama_of_any_bytes_is_whole_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("panorama");

    let seeds = [
        in_radiance(SIDES, &painted),
        in_radiance(SIDES, &|_, _| [1.0; 3]),
    ]
    .map(|file| {
        let panorama = Panorama::from_source(&file).expect("a panorama");

        PANORAMAS
            .keeps(&path, &panorama.packed())
            .expect("a panorama is kept");

        fs::read(&path).expect("what was kept")
    });

    Fuzzer::of_bytes(seeds)
        .sealed_by(|bytes| {
            let (header, payload) = bytes.split_at(bytes.len().min(BYTES_BEFORE_A_SKY));

            let bytes = [header, &with_right_digests(payload)].concat();

            sealed(&bytes, Kind::Panorama, PANORAMAS.steps)
        })
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            PANORAMAS.looks(&path).expect("a file that is there");

            let read = PANORAMAS.looked_into(&path, Panorama::unpacked);

            if let Ok(panorama) = &read {
                holds(panorama);
            }

            Verdict::of(&read)
        });
}

#[test]
fn a_sky_kept_in_one_texture_is_stepped_up_or_refused_whatever_its_bytes() {
    let sky = Panorama::from_source(&in_radiance(SIDES, &|_, _| [1.0; 3])).expect("a panorama");
    let before = [&[1, 0, 0, 0][..], &all_in_one(&sky, &sky.from_afar)].concat();

    Fuzzer::of_bytes([before])
        .sealed_by(|bytes| {
            let (before, texture) = bytes.split_at(bytes.len().min(BYTES_BEFORE_ITS_ONE_TEXTURE));

            [before, &with_right_digests_of_levels(texture)].concat()
        })
        .each(|bytes| {
            let read = with_what_is_seen_from_afar_apart(bytes.to_vec())
                .and_then(|stepped| Panorama::unpacked(&stepped[BYTES_THAT_SAY_HOW..]));

            if let Ok(panorama) = &read {
                holds(panorama);
            }

            Verdict::of(&read)
        });
}

#[test]
fn a_note_of_a_sky_of_any_bytes_is_a_name_or_refused() {
    let scratch = Scratch::made();
    let path = scratch.path("note");

    NOTES
        .keeps(&path, &[7; BYTES_OF_A_NAME])
        .expect("a note is kept");

    let seed = fs::read(&path).expect("what was kept");

    Fuzzer::of_bytes([seed])
        .sealed_by(|bytes| sealed(bytes, Kind::Note, NOTES.steps))
        .each(|bytes| {
            fs::write(&path, bytes).expect("a scratch file");

            NOTES.looks(&path).expect("a file that is there");

            let read = NOTES.looked_into(&path, sky_in_a_note);
            let from_bytes = NOTES.looked_into_bytes(&path, bytes.to_vec(), sky_in_a_note);

            assert_eq!(read.is_ok(), from_bytes.is_ok());

            if let Ok(name) = &read {
                assert_eq!(from_bytes.expect("the same name"), *name);
                assert_eq!(
                    NOTES
                        .looked_into_bytes(&path, NOTES.packed_bytes(name), sky_in_a_note)
                        .expect("what was packed"),
                    *name
                );
            }

            Verdict::of(&read)
        });
}
