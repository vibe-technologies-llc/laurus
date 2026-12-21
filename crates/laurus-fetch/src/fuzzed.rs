use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, Write as _},
    path::Path,
};

use laurus_fuzz::{Fuzzer, Scratch, Verdict};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    Form, Holds, Kind, MOST_BYTES_OF_AN_ASSET, Offer, Part, Stop, ambient_cg, archive::unpacked,
    error::Result, names::is_a_word, poly_haven,
};

const MODELS: &str = include_str!("../tests/answers/poly-haven/models.json");
const TEXTURES: &str = include_str!("../tests/answers/poly-haven/textures.json");
const FILES_OF_A_MODEL: &str = include_str!("../tests/answers/poly-haven/files-ArmChair_01.json");
const FILES_OF_A_MATERIAL: &str =
    include_str!("../tests/answers/poly-haven/files-brick_floor.json");
const MATERIALS: &str = include_str!("../tests/answers/ambientcg/materials.json");
const AN_ARCHIVE: &[u8] = include_bytes!("../tests/answers/ambientcg/Metal032_1K-JPG.zip");
const WORDS: [&str; 18] = [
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
    let parts: Vec<&Part> = match &form.holds {
        Holds::Model { itself, beside } => beside.iter().chain([itself]).collect(),
        Holds::Maps(maps) => maps.iter().map(|(_, part)| part).collect(),
        Holds::Archive(part) => vec![part],
    };
    let names: BTreeSet<&str> = parts.iter().map(|part| part.named.as_str()).collect();

    assert!((1..=MOST_BYTES_OF_AN_ASSET).contains(&form.bytes));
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
    Fuzzer::of_text([MODELS, TEXTURES], WORDS).each(|bytes| {
        verdict(poly_haven::offers_in(Kind::Material, bytes), is_sound);

        verdict(poly_haven::offers_in(Kind::Model, bytes), is_sound)
    });
}

#[test]
fn the_files_poly_haven_names_are_its_own_and_stay_in_their_folder_or_are_refused() {
    Fuzzer::of_text([FILES_OF_A_MODEL, FILES_OF_A_MATERIAL], WORDS).each(|bytes| {
        let as_a_model = poly_haven::forms_in(Kind::Model, "ArmChair_01", bytes);
        let as_a_material = poly_haven::forms_in(Kind::Material, "brick_floor", bytes);

        match (
            verdict(as_a_model, is_a_sound_form),
            verdict(as_a_material, is_a_sound_form),
        ) {
            (Verdict::Taken, _) | (_, Verdict::Taken) => Verdict::Taken,
            (refused, _) => refused,
        }
    });
}

#[test]
fn what_ambientcg_lists_is_offers_that_make_sense_or_refused() {
    Fuzzer::of_text([MATERIALS], WORDS).each(|bytes| {
        verdict(
            ambient_cg::page_in(0, bytes).map(|page| page.offers),
            is_sound,
        )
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
