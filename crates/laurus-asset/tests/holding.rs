use laurus_asset::{BROUGHT, Cells, Library, ReadAs, Role, Since, imported};
use laurus_core::Coding;
use serde_json::json;

use crate::{
    Scratch,
    importing::{Bench, square},
};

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

fn dds_of_one_level(width: u32, height: u32, blocks: &[u8]) -> Vec<u8> {
    let mut bytes = b"DDS ".to_vec();

    bytes.resize(148, 0);

    for (at, number) in [
        (12, height),
        (16, width),
        (28, 1),
        (84, u32::from_le_bytes(*b"DX10")),
        (128, BC7),
        (132, 3),
        (140, 1),
    ] {
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    bytes.extend_from_slice(blocks);

    bytes
}

fn held_to(most: u32, named: &str) -> String {
    format!(
        "laurus = \"brought\"\nversion = 1\n[[files]]\nnamed = \"{named}\"\nmost_across = {most}\n"
    )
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

    let dds = scratch.write("rocks.dds", &dds_of_one_level(64, 64, &blocks));

    let whole = library.picture(&dds, Role::Colour).expect("a picture").it;

    scratch.write(BROUGHT, held_to(16, "rocks.dds").as_bytes());

    let held = library.picture(&dds, Role::Colour).expect("a picture").it;

    assert_eq!((whole.width, whole.levels.len()), (64, 1));
    assert_eq!((held.width, held.height), (16, 16));
    assert_eq!(held.levels.len() as u32, Coding::most_levels(16, 16));
}
