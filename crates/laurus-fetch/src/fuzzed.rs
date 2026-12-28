use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, Write as _},
    path::Path,
};

use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    Form, Holds, Kind, MOST_BYTES_OF_AN_ASSET, MOST_THOUSANDS_OF_A_SKY, Offer, Stop, ambient_cg,
    archive::{model_unpacked, sky_unpacked, unpacked},
    error::Result,
    names::is_a_word,
    poly_haven,
};

const MODELS: &str = include_str!("../tests/answers/poly-haven/models.json");
const TEXTURES: &str = include_str!("../tests/answers/poly-haven/textures.json");
const SKIES: &str = include_str!("../tests/answers/poly-haven/hdris.json");
const FILES_OF_A_SKY: &str =
    include_str!("../tests/answers/poly-haven/files-kloofendal_48d_partly_cloudy_puresky.json");
const FILES_OF_A_MODEL: &str = include_str!("../tests/answers/poly-haven/files-ArmChair_01.json");
const FILES_OF_A_MATERIAL: &str =
    include_str!("../tests/answers/poly-haven/files-brick_floor.json");
const MATERIALS: &str = include_str!("../tests/answers/ambientcg/materials.json");
const AMBIENTCG_MODELS: &str = include_str!("../tests/answers/ambientcg/models.json");
const HDRIS: &str = include_str!("../tests/answers/ambientcg/hdris.json");
const AN_ARCHIVE_OF_A_MODEL: &[u8] =
    include_bytes!("../tests/answers/ambientcg/3DMango001_HQ-1K-JPG.zip");
const AN_ARCHIVE_OF_A_SKY: &[u8] =
    include_bytes!("../tests/answers/ambientcg/NightEnvironmentHDRI012_1K.zip");
const AN_ARCHIVE: &[u8] = include_bytes!("../tests/answers/ambientcg/Metal032_1K-JPG.zip");
const WORDS: [&str; 22] = [
    "\"ArmChair_01\"",
    "\"name\"",
    "\"dimensions\"",
    "\"download_count\"",
    "\"thumbnail_url\"",
    "\"include\"",
    "\"md5\"",
    "\"size\"",
    "\"url\"",
    "\"1k\"",
    "\"gltf\"",
    "\"hdri\"",
    "\"hdr\"",
    "\"exr\"",
    "\"8K\"",
    "\"../a.bin\"",
    "\"https://dl.polyhaven.org/\"",
    "\"https://example.org/\"",
    "1e308",
    "18446744073709551615",
    "null",
    "{}",
];

fn is_sound(offer: &Offer) {
    assert!(is_a_word(&offer.id));
    assert!(!offer.name.contains(char::is_control));
    assert!(
        offer
            .metres
            .iter()
            .flatten()
            .all(|side| side.is_finite() && *side > 0.0)
    );

    offer.forms.iter().for_each(is_a_sound_form);
}

fn is_a_sound_form(form: &Form) {
    let parts = form.holds.parts();
    let names: BTreeSet<&str> = parts.iter().map(|part| part.named.as_str()).collect();

    assert!((1..=MOST_BYTES_OF_AN_ASSET).contains(&form.bytes));
    assert!(
        !matches!(form.holds, Holds::Sky(_) | Holds::SkyInAnArchive { .. })
            || form.thousands <= MOST_THOUSANDS_OF_A_SKY
    );
    assert_eq!(names.len(), parts.len());

    for part in parts {
        assert!(part.address.as_str().starts_with("https://"));
        assert!(
            Path::new(&part.named)
                .components()
                .all(|part| matches!(part, std::path::Component::Normal(_)))
        );
    }
}

fn verdict<T>(read: Result<Vec<T>>, sound: impl Fn(&T)) -> Verdict {
    let verdict = Verdict::of(&read);

    read.iter().flatten().for_each(sound);

    verdict
}

#[test]
fn what_poly_haven_lists_is_offers_that_make_sense_or_refused() {
    Fuzzer::of_text([MODELS, TEXTURES, SKIES], WORDS).each(|bytes| {
        verdict(poly_haven::offers_in(Kind::Material, bytes), is_sound);
        verdict(poly_haven::offers_in(Kind::Sky, bytes), is_sound);

        verdict(poly_haven::offers_in(Kind::Model, bytes), is_sound)
    });
}

#[test]
fn the_files_poly_haven_names_are_its_own_and_stay_in_their_folder_or_are_refused() {
    let seeds = [FILES_OF_A_MODEL, FILES_OF_A_MATERIAL, FILES_OF_A_SKY];

    Fuzzer::of_text(seeds, WORDS).each(|bytes| {
        let [as_a_model, as_a_material, as_a_sky] = [
            (Kind::Model, "ArmChair_01"),
            (Kind::Material, "brick_floor"),
            (Kind::Sky, "kloofendal_48d_partly_cloudy_puresky"),
        ]
        .map(|(kind, id)| verdict(poly_haven::forms_in(kind, id, bytes), is_a_sound_form));

        match (as_a_model, as_a_material, as_a_sky) {
            (Verdict::Taken, ..) | (_, Verdict::Taken, _) | (.., Verdict::Taken) => Verdict::Taken,
            (refused, ..) => refused,
        }
    });
}

#[test]
fn what_ambientcg_lists_is_offers_that_make_sense_or_refused() {
    Fuzzer::of_text([MATERIALS, AMBIENTCG_MODELS, HDRIS], WORDS).each(|bytes| {
        let offers = |kind| ambient_cg::page_in(kind, 0, bytes).map(|page| page.offers);

        verdict(offers(Kind::Model), is_sound);
        verdict(offers(Kind::Sky), is_sound);

        verdict(offers(Kind::Material), is_sound)
    });
}

fn an_archive_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));

    for (name, bytes) in files {
        archive
            .start_file(
                *name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .expect("an entry");
        archive.write_all(bytes).expect("its bytes");
    }

    archive.finish().expect("an archive").into_inner()
}

#[test]
fn an_archive_of_any_bytes_is_unpacked_into_its_folder_alone_or_refused() {
    let scratch = Scratch::made();
    let into = scratch.path("into");
    let seeds = [
        AN_ARCHIVE.to_vec(),
        an_archive_of(&[
            ("../../out_Color.png", b"a colour"),
            ("deep/er_Roughness.jpg", &[7; 4096]),
            ("notes.txt", b"words"),
        ]),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        fs::remove_dir_all(&into).ok();
        fs::create_dir_all(&into).expect("a folder");

        let read = unpacked(Cursor::new(bytes), &into, &Stop::default());

        if let Ok(maps) = &read {
            for (map, file) in maps {
                assert!(into.join(file).is_file(), "{map:?} is {file}");
            }
        }

        assert_eq!(
            fs::read_dir(scratch.folder()).expect("the folder").count(),
            1,
            "something was written out of its folder"
        );

        Verdict::of(&read)
    });
}

#[test]
fn a_sky_in_an_archive_of_any_bytes_is_unpacked_under_its_own_name_or_refused() {
    let scratch = Scratch::made();
    let into = scratch.path("into");
    let seeds = [
        AN_ARCHIVE_OF_A_SKY.to_vec(),
        an_archive_of(&[
            ("../../out_1K_HDR.exr", &[7; 4096]),
            ("out_TONEMAPPED.jpg", b"another picture"),
        ]),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        fs::remove_dir_all(&into).ok();
        fs::create_dir_all(&into).expect("a folder");

        let read = sky_unpacked(Cursor::new(bytes), &into, "night.exr", &Stop::default());

        assert!(read.is_err() || into.join("night.exr").is_file());
        assert_eq!(
            fs::read_dir(scratch.folder()).expect("the folder").count(),
            1,
            "something was written out of its folder"
        );

        Verdict::of(&read)
    });
}

#[test]
fn a_model_in_an_archive_of_any_bytes_is_unpacked_into_its_folder_alone_or_refused() {
    let scratch = Scratch::made();
    let into = scratch.path("into");
    let seeds = [
        AN_ARCHIVE_OF_A_MODEL.to_vec(),
        an_archive_of(&[
            ("low.obj", b"v 0 0 0\n"),
            (
                "high.obj",
                b"mtllib materials/high.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n",
            ),
            (
                "materials/high.mtl",
                b"newmtl m\nmap_Kd textures/color.png\nmap_bump -bm 1.5 -o 0 0 textures/norm.jpg\n",
            ),
            ("textures/color.png", &[7; 64]),
            ("textures/norm.jpg", &[9; 64]),
        ]),
    ];

    Fuzzer::of_bytes(seeds).each(|bytes| {
        fs::remove_dir_all(&into).ok();
        fs::create_dir_all(&into).expect("a folder");

        let read = model_unpacked(Cursor::new(bytes), &into, &Stop::default());

        if let Ok(file) = &read {
            assert!(into.join(file).is_file(), "{file}");
        }

        assert_eq!(
            fs::read_dir(scratch.folder()).expect("the folder").count(),
            1,
            "something was written out of its folder"
        );

        Verdict::of(&read)
    });
}
