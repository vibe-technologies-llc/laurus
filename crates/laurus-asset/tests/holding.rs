use std::fs;

use laurus_asset::{
    BROUGHT, COOKED, Cells, Library, Pack, Packing, ReadAs, Role, RoughnessIn, Since, Surface,
    files, imported,
};
use laurus_color::ColoursIn;
use laurus_core::Coding;
use serde_json::json;

use crate::{
    Scratch,
    importing::{Bench, square},
};

const BC5: u32 = 83;
const BC7: u32 = 98;

fn picture(width: u32, height: u32) -> Vec<u8> {
    let texels: Vec<u8> = (0..width * height)
        .flat_map(|at| [at as u8, (at / width * 5) as u8, 90, 255])
        .collect();
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, width, height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut writer = encoder.write_header().expect("a header");

    writer.write_image_data(&texels).expect("pixels");
    drop(writer);

    bytes
}

fn dds_of_one_level(width: u32, height: u32, format: u32, blocks: &[u8]) -> Vec<u8> {
    let mut bytes = b"DDS ".to_vec();

    bytes.resize(148, 0);

    for (at, number) in [
        (12, height),
        (16, width),
        (28, 1),
        (84, u32::from_le_bytes(*b"DX10")),
        (128, format),
        (132, 3),
        (140, 1),
    ] {
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    bytes.extend_from_slice(blocks);

    bytes
}

fn png_of(width: u32, height: u32, pixels: &[[u8; 4]], cicp: Option<[u8; 4]>) -> Vec<u8> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, width, height);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    let mut writer = encoder.write_header().expect("a header");

    if let Some(cicp) = cicp {
        writer
            .write_chunk(png::chunk::ChunkType(*b"cICP"), &cicp)
            .expect("cICP");
    }

    writer
        .write_image_data(pixels.as_flattened())
        .expect("pixels");
    drop(writer);

    bytes
}

fn rule_of(named: &str, body: &str) -> String {
    format!("laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"{named}\"\n{body}\n")
}

fn held_to(most: u32, named: &str) -> String {
    rule_of(named, &format!("most_across = {most}"))
}

fn first_texel_of(coding: Coding, bytes: &[u8]) -> [u8; 4] {
    match coding {
        Coding::FourBytes | Coding::FourCurvedBytes => bytes[..4].try_into().expect("four bytes"),

        Coding::TwoChannelBlocks => {
            let mut pairs = [[0_u8; 2]; 16];

            bcdec_rs::bc5(&bytes[..16], pairs.as_flattened_mut(), 8, false);

            [pairs[0][0], pairs[0][1], 0, 255]
        }

        Coding::FourChannelBlocks | Coding::FourCurvedChannelBlocks => {
            let mut pixels = [[0_u8; 4]; 16];

            bcdec_rs::bc7(&bytes[..16], pixels.as_flattened_mut(), 16);

            pixels[0]
        }

        Coding::SharedExponent | Coding::LightBlocks => [0; 4],
    }
}

#[test]
fn a_picture_held_to_a_side_is_the_levels_of_the_whole_one_that_fit() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let png = scratch.write("rocks.png", &picture(64, 32));

    let whole = library.picture(&png, Role::Colour).expect("a picture");

    scratch.write(BROUGHT, held_to(20, "rocks.png").as_bytes());

    let held = library.picture(&png, Role::Colour).expect("a picture");
    let again = library
        .levels_of_a_picture(&png, Role::Colour, Since::Level(1))
        .expect("a picture");

    assert_eq!((held.it.width, held.it.height), (16, 8));
    assert_eq!(held.it.levels, whole.it.levels[2..]);
    assert_eq!((held.unheld, whole.unheld), (Some(whole.name), None));
    assert_ne!(held.name, whole.name);
    assert_eq!((again.name, again.it.left_out), (held.name, 1));
}

#[test]
fn a_picture_that_fits_already_or_that_is_cut_by_its_texels_keeps_its_name() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let png = scratch.write("rocks.png", &picture(64, 32));
    let sheet = ReadAs {
        cells: Cells::Tiles([8; 2]),
        ..Role::Colour.into()
    };

    let whole = library.picture(&png, Role::Colour).expect("a picture");
    let cells = library.picture(&png, sheet).expect("a sheet");

    scratch.write(BROUGHT, held_to(64, "*").as_bytes());

    assert_eq!(
        library.picture(&png, Role::Colour).expect("a picture").name,
        whole.name
    );

    scratch.write(BROUGHT, held_to(8, "*").as_bytes());

    assert_eq!(
        library.picture(&png, sheet).expect("a sheet").name,
        cells.name
    );
}

#[test]
fn a_model_takes_its_linked_pictures_as_they_are_asked_to_be() {
    let bench = Bench::set_up();
    let document = square(|document| {
        document["images"] = json!([{ "uri": "rust.png" }]);
    });

    let path = bench.scratch.write("rusty.gltf", document.as_bytes());

    bench.scratch.write("rust.png", &picture(64, 64));

    let textures = || {
        let cooked = imported(&path, &bench.library).expect("a model");
        let sides: Vec<u32> = cooked
            .it
            .textures
            .iter()
            .map(|name| bench.library.texture(name).expect("a texture").width)
            .collect();

        (cooked.name, sides)
    };

    let (as_it_is, sides) = textures();

    bench
        .scratch
        .write(BROUGHT, held_to(16, "rust.png").as_bytes());

    let (held, held_sides) = textures();

    assert!(sides.iter().all(|side| *side == 64));
    assert!(held_sides.iter().all(|side| *side == 16));
    assert_ne!(as_it_is, held);

    bench
        .scratch
        .write(BROUGHT, held_to(16, "other.png").as_bytes());

    assert_eq!(textures().0, as_it_is);
}

#[test]
fn a_picture_in_blocks_with_no_level_that_fits_is_given_some() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let blocks = vec![0x55; 16 * 16 * 16];

    let dds = scratch.write("rocks.dds", &dds_of_one_level(64, 64, BC7, &blocks));

    let whole = library.picture(&dds, Role::Colour).expect("a picture").it;

    scratch.write(BROUGHT, held_to(16, "rocks.dds").as_bytes());

    let held = library.picture(&dds, Role::Colour).expect("a picture").it;

    assert_eq!((whole.width, whole.levels.len()), (64, 1));
    assert_eq!((held.width, held.height), (16, 16));
    assert_eq!(held.levels.len() as u32, Coding::most_levels(16, 16));
}

#[test]
fn turning_green_over_flips_a_normal_map_and_its_levels_and_leaves_other_roles_alone() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let leaning = [128_u8, 60, 232, 255];

    let png = scratch.write("bumps.png", &png_of(8, 8, &vec![leaning; 64], None));

    let as_normal = library.picture(&png, Role::Normal).expect("normal");
    let as_colour = library.picture(&png, Role::Colour).expect("colour");

    scratch.write(
        BROUGHT,
        rule_of("bumps.png", "turns_green = false").as_bytes(),
    );

    let unchanged = library.picture(&png, Role::Normal).expect("normal");

    assert_eq!((unchanged.name, unchanged.unheld), (as_normal.name, None));

    scratch.write(
        BROUGHT,
        rule_of("bumps.png", "turns_green = true").as_bytes(),
    );

    let turned = library.picture(&png, Role::Normal).expect("turned");
    let colour_again = library.picture(&png, Role::Colour).expect("colour");

    assert_ne!(turned.name, as_normal.name);
    assert_eq!(turned.unheld, Some(as_normal.name));
    assert_eq!(
        (colour_again.name, colour_again.unheld),
        (as_colour.name, None)
    );

    for level in 0..turned.it.levels.len() {
        let before = first_texel_of(as_normal.it.coding, &as_normal.it.levels[level]);
        let after = first_texel_of(turned.it.coding, &turned.it.levels[level]);

        assert!(
            before[0].abs_diff(after[0]) <= 2,
            "level {level}: {before:?} {after:?}"
        );
        assert!(
            after[1].abs_diff(255 - before[1]) <= 2,
            "level {level}: {before:?} {after:?}"
        );
    }

    let dds = scratch.write(
        "bumps.dds",
        &dds_of_one_level(8, 8, BC5, &as_normal.it.levels[0]),
    );

    scratch.write(
        BROUGHT,
        rule_of("bumps.dds", "turns_green = true").as_bytes(),
    );

    let turned_dds = library.picture(&dds, Role::Normal).expect("turned dds");

    assert_eq!(turned_dds.it.levels.len() as u32, Coding::most_levels(8, 8));

    for level in 0..turned_dds.it.levels.len() {
        let after = first_texel_of(turned_dds.it.coding, &turned_dds.it.levels[level]);

        assert!(
            after[1].abs_diff(255 - leaning[1]) <= 2,
            "level {level}: {after:?}"
        );
    }
}

#[test]
fn reading_as_numbers_or_as_colour_switches_curve_and_primaries_without_touching_other_roles() {
    const DISPLAY_P3: [u8; 4] = [12, 13, 0, 1];

    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let checkers: Vec<[u8; 4]> = (0..64)
        .map(|at| {
            if (at % 8 + at / 8) % 2 == 0 {
                [255; 4]
            } else {
                [0, 0, 0, 255]
            }
        })
        .collect();

    let png = scratch.write("swatch.png", &png_of(8, 8, &checkers, Some(DISPLAY_P3)));

    let colour = library.picture(&png, Role::Colour).expect("colour");
    let data = library.picture(&png, Role::Data).expect("data");
    let normal = library.picture(&png, Role::Normal).expect("normal");
    let finish = library
        .picture(&png, Role::RoughnessAndMetalness)
        .expect("finish");
    let occlusion = library.picture(&png, Role::Occlusion).expect("occlusion");

    scratch.write(
        BROUGHT,
        rule_of("swatch.png", "as_numbers = true").as_bytes(),
    );

    let as_numbers = library.picture(&png, Role::Colour).expect("as numbers");
    let data_still = library.picture(&png, Role::Data).expect("data");

    assert_ne!(as_numbers.name, colour.name);
    assert_eq!(as_numbers.unheld, Some(colour.name));
    assert_eq!(as_numbers.it.coding, Coding::FourChannelBlocks);
    assert_eq!(as_numbers.it.colours, ColoursIn::Bt709);
    assert!(first_texel_of(as_numbers.it.coding, &as_numbers.it.levels[1])[0].abs_diff(128) <= 2);
    assert_eq!((data_still.name, data_still.unheld), (data.name, None));

    for (role, before) in [
        (Role::Normal, normal.name),
        (Role::RoughnessAndMetalness, finish.name),
        (Role::Occlusion, occlusion.name),
    ] {
        let again = library.picture(&png, role).expect("unchanged");

        assert_eq!((again.name, again.unheld), (before, None), "{role:?}");
    }

    scratch.write(
        BROUGHT,
        rule_of("swatch.png", "as_numbers = false").as_bytes(),
    );

    let as_colour = library.picture(&png, Role::Data).expect("as colour");
    let colour_still = library.picture(&png, Role::Colour).expect("colour");

    assert_ne!(as_colour.name, data.name);
    assert_eq!(as_colour.unheld, Some(data.name));
    assert_eq!(as_colour.it.coding, Coding::FourCurvedChannelBlocks);
    assert_eq!(as_colour.it.colours, ColoursIn::DisplayP3);
    assert!(first_texel_of(as_colour.it.coding, &as_colour.it.levels[1])[0].abs_diff(188) <= 2);
    assert_eq!(
        (colour_still.name, colour_still.unheld),
        (colour.name, None)
    );

    for (role, before) in [
        (Role::Normal, normal.name),
        (Role::RoughnessAndMetalness, finish.name),
        (Role::Occlusion, occlusion.name),
    ] {
        let again = library.picture(&png, role).expect("unchanged");

        assert_eq!((again.name, again.unheld), (before, None), "{role:?}");
    }
}

#[test]
fn keeping_a_picture_unpacked_stores_its_texels_in_four_bytes_for_every_role() {
    let scratch = Scratch::made();
    let library = Library::in_folder(scratch.path("library"));
    let pixel = [40_u8, 90, 200, 255];

    let png = scratch.write("plain.png", &png_of(8, 8, &vec![pixel; 64], None));

    let packed_colour = library.picture(&png, Role::Colour).expect("colour");

    scratch.write(BROUGHT, rule_of("plain.png", "packs = true").as_bytes());

    let same = library.picture(&png, Role::Colour).expect("colour");

    assert_eq!((same.name, same.unheld), (packed_colour.name, None));

    scratch.write(BROUGHT, rule_of("plain.png", "packs = false").as_bytes());

    for (role, wanted_coding, finest, coarser) in [
        (Role::Colour, Coding::FourCurvedBytes, pixel, pixel),
        (
            Role::CutColour { below: 128 },
            Coding::FourCurvedBytes,
            pixel,
            [40, 90, 200, 128],
        ),
        (Role::Data, Coding::FourBytes, pixel, pixel),
        (
            Role::Occlusion,
            Coding::FourBytes,
            [40, 0, 0, 255],
            [40, 0, 0, 255],
        ),
        (
            Role::RoughnessAndMetalness,
            Coding::FourBytes,
            [0, 90, 200, 255],
            [0, 90, 200, 255],
        ),
    ] {
        let unpacked = library.picture(&png, role).expect("unpacked");

        assert_eq!(unpacked.it.coding, wanted_coding, "{role:?}");
        assert!(unpacked.unheld.is_some(), "{role:?}");
        assert_eq!(
            first_texel_of(unpacked.it.coding, &unpacked.it.levels[0]),
            finest,
            "{role:?}"
        );
        assert_eq!(
            first_texel_of(unpacked.it.coding, &unpacked.it.levels[1]),
            coarser,
            "{role:?}"
        );
    }

    let leaning = [128_u8, 60, 236, 255];
    let normal_png = scratch.write("normal.png", &png_of(8, 8, &vec![leaning; 64], None));

    scratch.write(
        BROUGHT,
        rule_of("normal.png", "turns_green = true\npacks = false").as_bytes(),
    );

    let normal = library.picture(&normal_png, Role::Normal).expect("normal");

    assert_eq!(normal.it.coding, Coding::FourBytes);

    for level in 0..normal.it.levels.len() {
        let texel = first_texel_of(normal.it.coding, &normal.it.levels[level]);

        assert!(texel[0].abs_diff(128) <= 1, "level {level}: {texel:?}");
        assert!(texel[1].abs_diff(195) <= 1, "level {level}: {texel:?}");
    }

    let dds = scratch.write(
        "plain.dds",
        &dds_of_one_level(8, 8, BC7, &packed_colour.it.levels[0]),
    );

    scratch.write(BROUGHT, rule_of("plain.dds", "packs = false").as_bytes());

    let unpacked_dds = library.picture(&dds, Role::Colour).expect("unpacked dds");

    assert_eq!(unpacked_dds.it.coding, Coding::FourCurvedBytes);
    assert_eq!(
        unpacked_dds.it.levels.len() as u32,
        Coding::most_levels(8, 8)
    );
}

#[test]
fn a_model_is_cooked_anew_when_a_linked_picture_gets_a_new_rule_and_not_for_its_usual_value() {
    let bench = Bench::set_up();
    let document = square(|document| {
        document["images"] = json!([
            { "uri": "colour.png" },
            { "uri": "finish.png" },
            { "uri": "normal.png" }
        ]);
        document["textures"] = json!([{ "source": 0 }, { "source": 1 }, { "source": 2 }]);
        document["materials"] = json!([{
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": 0 },
                "metallicRoughnessTexture": { "index": 1 }
            },
            "normalTexture": { "index": 2 }
        }]);
    });

    let path = bench.scratch.write("box.gltf", document.as_bytes());

    bench.scratch.write(
        "colour.png",
        &png_of(8, 8, &vec![[200, 100, 50, 255]; 64], None),
    );
    bench.scratch.write(
        "finish.png",
        &png_of(8, 8, &vec![[0, 120, 220, 255]; 64], None),
    );
    bench.scratch.write(
        "normal.png",
        &png_of(8, 8, &vec![[128, 60, 236, 255]; 64], None),
    );

    let baseline = imported(&path, &bench.library).expect("a model");

    bench.scratch.write(
        BROUGHT,
        rule_of("*", "turns_green = false\npacks = true").as_bytes(),
    );

    let unchanged = imported(&path, &bench.library).expect("same model");

    assert_eq!(unchanged.name, baseline.name);

    bench.scratch.write(
        BROUGHT,
        (rule_of("colour.png", "as_numbers = true")
            + "[[files]]\nnamed = \"finish.png\"\npacks = false\n"
            + "[[files]]\nnamed = \"normal.png\"\nturns_green = true\npacks = false\n")
            .as_bytes(),
    );

    let tailored = imported(&path, &bench.library).expect("tailored model");
    let material = &tailored.it.materials[0];

    let colour_texture = bench
        .library
        .texture(&tailored.it.textures[material.colour.texture.expect("colour") as usize])
        .expect("colour texture");
    let (finish_index, roughness_in) = match material.surface {
        Surface::MetalAndRoughness {
            texture: Some(texture),
            ..
        } => texture,
        _ => panic!("expected metal and roughness texture"),
    };
    let finish_texture = bench
        .library
        .texture(&tailored.it.textures[finish_index as usize])
        .expect("finish texture");
    let normal_texture = bench
        .library
        .texture(&tailored.it.textures[material.relief.texture.expect("normal") as usize])
        .expect("normal texture");

    assert_ne!(tailored.name, baseline.name);
    assert_eq!(colour_texture.coding, Coding::FourChannelBlocks);
    assert_eq!(finish_texture.coding, Coding::FourBytes);
    assert_eq!(roughness_in, RoughnessIn::Green);
    assert_eq!(normal_texture.coding, Coding::FourBytes);
    assert!(first_texel_of(normal_texture.coding, &normal_texture.levels[0])[1].abs_diff(195) <= 1);
}

#[test]
fn a_packed_picture_opened_again_reads_only_its_copy_in_the_library_and_a_new_pack_is_told_apart() {
    let scratch = Scratch::made();
    let maker = Library::in_folder(scratch.path("maker"));
    let theirs = Library::in_folder(scratch.path("theirs"));
    let source = scratch.write("rocks.png", &picture(32, 32));

    scratch.write(BROUGHT, held_to(16, "rocks.png").as_bytes());

    let held_16 = maker.picture(&source, Role::Colour).expect("held to 16");
    let unheld = held_16.unheld.expect("unheld name");
    let entry = maker
        .path_of_picture(&unheld)
        .strip_prefix(maker.folder())
        .expect("relative shelf path")
        .to_str()
        .expect("utf-8")
        .to_owned();
    let packed_entry = format!("{COOKED}/{entry}");

    let pack_one = scratch.path("one.laurus");

    Pack::written(
        &pack_one,
        &[
            Packing {
                name: packed_entry.clone(),
                from: maker.path_of_picture(&held_16.name),
            },
            Packing {
                name: "rocks.png".to_owned(),
                from: source.clone(),
            },
        ],
    )
    .expect("first pack");

    let first = theirs
        .levels_of_a_picture(&pack_one.join("rocks.png"), Role::Colour, Since::Level(1))
        .expect("opened first");

    assert_eq!((first.it.width, first.it.height), (16, 16));
    assert_eq!(first.it.left_out, 1);
    assert_eq!(first.unheld, Some(unheld));
    assert!(theirs.path_of_picture(&first.name).is_file());

    let mut damaged_bytes = fs::read(&pack_one).expect("pack bytes");

    damaged_bytes[64] ^= 0xff;

    let damaged = scratch.write("damaged.laurus", &damaged_bytes);

    assert!(Pack::opened(&damaged).is_ok());
    assert!(files::read(&damaged.join("rocks.png")).is_ok());
    assert!(files::read(&damaged.join(&packed_entry)).is_err());

    let again = theirs
        .levels_of_a_picture(&damaged.join("rocks.png"), Role::Colour, Since::Level(2))
        .expect("opened from library copy without reading pack picture");

    assert_eq!(again.name, first.name);
    assert_eq!((again.it.width, again.it.height), (16, 16));
    assert_eq!(again.it.left_out, 2);

    let sentinel_source = scratch.write(
        "sentinel.png",
        &png_of(8, 8, &vec![[10, 20, 30, 255]; 64], None),
    );
    let sentinel = maker
        .picture(&sentinel_source, Role::Colour)
        .expect("sentinel");

    fs::copy(
        maker.path_of_picture(&sentinel.name),
        theirs.path_of_picture(&first.name),
    )
    .expect("swap cached copy");

    let from_library = theirs
        .levels_of_a_picture(&pack_one.join("rocks.png"), Role::Colour, Since::Level(1))
        .expect("opens library copy");

    assert_eq!(from_library.name, first.name);
    assert_eq!((from_library.it.width, from_library.it.height), (8, 8));
    assert_eq!(from_library.it.left_out, 1);

    scratch.write(BROUGHT, held_to(8, "rocks.png").as_bytes());

    let held_8 = maker.picture(&source, Role::Colour).expect("held to 8");
    let pack_two = scratch.path("two.laurus");

    Pack::written(
        &pack_two,
        &[
            Packing {
                name: packed_entry,
                from: maker.path_of_picture(&held_8.name),
            },
            Packing {
                name: "rocks.png".to_owned(),
                from: source,
            },
        ],
    )
    .expect("second pack");

    let rebuilt = theirs
        .levels_of_a_picture(&pack_two.join("rocks.png"), Role::Colour, Since::Level(0))
        .expect("opened rebuilt pack");

    assert_ne!(rebuilt.name, first.name);
    assert_eq!((rebuilt.it.width, rebuilt.it.height), (8, 8));
}
