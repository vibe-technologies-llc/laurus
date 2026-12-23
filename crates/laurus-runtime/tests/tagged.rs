use std::{fs, path::Path};

use laurus_asset::{Role, Texture};
use laurus_color::{ColoursIn, Transfer};
use laurus_runtime::{Game, Lighting, Stage, captured, cooked_ahead};

use crate::{
    cooking::on_the_shelves,
    gpu_is_skipped,
    sprites::{capture_of, channels_over},
    staging::{Scratch, gpu, shown},
};

const SIDE: u32 = 16;
const BRICK: [u8; 3] = [190, 70, 50];
const OF_DISPLAY_P3: [u8; 4] = [12, 13, 0, 1];
const DISPLAY_P3_OF_A_KTX2: u8 = 10;
const PLAIN_TAGGED_UNSAID_GLOWING: [[f64; 2]; 4] =
    [[-1.8, -1.2], [-0.8, -0.2], [0.2, 0.8], [1.2, 1.8]];
const THREE_PANELS: [[f64; 2]; 3] = [[-1.2, -0.8], [-0.2, 0.2], [0.8, 1.2]];
const MOST_APART: f64 = 2.5;

const SPRITES: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
sun_height = 45.0
sun_bearing = 180.0

[entities.plain]
place.at = [-1.5, 0.0, 0.0]
sprite = { picture = "plain.png", wide = 0.9, high = 0.9 }

[entities.tagged]
place.at = [-0.5, 0.0, 0.0]
sprite = { picture = "tagged.png", wide = 0.9, high = 0.9 }

[entities.unsaid]
place.at = [0.5, 0.0, 0.0]
sprite = { picture = "unsaid.png", wide = 0.9, high = 0.9 }

[entities.glowing]
place.at = [1.5, 0.0, 0.0]
sprite = { picture = "tagged.png", glow = "black.png", nits = 1.0, wide = 0.9, high = 0.9 }

[entities.white]
place.at = [-1.5, -1.2, 0.0]
sprite = { picture = "white.png", wide = 0.9, high = 0.9, tint = [0.8, 0.2, 0.4] }

[entities.white-tagged]
place.at = [-0.5, -1.2, 0.0]
sprite = { picture = "white_tagged.png", wide = 0.9, high = 0.9, tint = [0.8, 0.2, 0.4] }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

const PANELS: &str = r#"
laurus = "scene"
version = 1

[flat]
high = 4.0

[sky]
lux = 0.0

[entities.row]
panel = { stands = "middle", holds = "across", high = 270.0 }

[entities.plain]
parent = "row"
panel = { rank = 0, wide = 270.0, high = 270.0 }
picture = { file = "plain.png" }

[entities.tagged]
parent = "row"
panel = { rank = 1, wide = 270.0, high = 270.0 }
picture = { file = "tagged.png" }

[entities.unsaid]
parent = "row"
panel = { rank = 2, wide = 270.0, high = 270.0 }
picture = { file = "unsaid.png" }

[entities.looking]
name = "looking"
place = {}
view = {}
"#;

pub fn flat_picture(colour: [u8; 3], codes: Option<[u8; 4]>) -> Vec<u8> {
    let mut bytes = Vec::new();

    let mut encoder = png::Encoder::new(&mut bytes, SIDE, SIDE);

    encoder.set_color(png::ColorType::Rgb);

    let mut writer = encoder.write_header().expect("a header");

    if let Some(codes) = codes {
        writer
            .write_chunk(png::chunk::cICP, &codes)
            .expect("the codes");
    }

    writer
        .write_image_data(&colour.repeat((SIDE * SIDE) as usize))
        .expect("texels");
    drop(writer);
    bytes
}

pub fn as_a_ktx2(png: &[u8], primaries: u8) -> Vec<u8> {
    const BC7_CURVED: u32 = 146;
    const HEADER: usize = 104;
    const DESCRIPTION: usize = 44;
    const PRIMARIES_ARE_SAID_AT: usize = 13;

    let texture = Texture::from_source(png, Role::Colour).expect("a texture");
    let level = &texture.levels[0];

    let mut bytes = b"\xabKTX 20\xbb\r\n\x1a\n".to_vec();

    bytes.resize(HEADER + DESCRIPTION, 0);

    for (at, number) in [
        (12, BC7_CURVED),
        (16, 1),
        (20, texture.width),
        (24, texture.height),
        (36, 1),
        (40, 1),
        (48, HEADER as u32),
        (52, DESCRIPTION as u32),
        (80, (HEADER + DESCRIPTION) as u32),
        (88, level.len() as u32),
        (96, level.len() as u32),
    ] {
        bytes[at..at + 4].copy_from_slice(&number.to_le_bytes());
    }

    bytes[HEADER + PRIMARIES_ARE_SAID_AT] = primaries;
    bytes.extend(level);
    bytes
}

fn as_display_p3([red, green, blue]: [u8; 3]) -> [u8; 3] {
    ColoursIn::DisplayP3
        .from_bt709([red, green, blue].map(|part| Transfer::Srgb.decoded(f64::from(part) / 255.0)))
        .map(|part| (Transfer::Srgb.encoded(part) * 255.0).round() as u8)
}

fn pictures_into(folder: &Path) {
    let coded = as_display_p3(BRICK);

    for (name, bytes) in [
        ("plain.png", flat_picture(BRICK, None)),
        ("tagged.png", flat_picture(coded, Some(OF_DISPLAY_P3))),
        ("blocks.ktx2", as_a_ktx2(&flat_picture(BRICK, None), 1)),
        (
            "tagged.ktx2",
            as_a_ktx2(&flat_picture(coded, None), DISPLAY_P3_OF_A_KTX2),
        ),
        ("unsaid.png", flat_picture(coded, None)),
        ("black.png", flat_picture([0; 3], None)),
        ("white.png", flat_picture([255; 3], None)),
        (
            "white_tagged.png",
            flat_picture([255; 3], Some(OF_DISPLAY_P3)),
        ),
    ] {
        fs::write(folder.join(name), bytes).expect("a picture");
    }
}

fn farthest_apart(one: [f64; 3], other: [f64; 3]) -> f64 {
    one.into_iter()
        .zip(other)
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f64::max)
}

fn captures_of(scene: &str, lightings: &[Lighting], looks: impl Fn(Lighting, &[u8])) {
    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    pictures_into(&scratch.path(""));
    fs::write(scratch.path("scene.toml"), scene).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    for lighting in lightings {
        stage.lit_by(Some(*lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");
        looks(*lighting, &shown(&into).1);
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_sprite_of_a_tagged_picture_looks_as_one_of_the_same_colours_in_srgb_and_is_tinted_alike() {
    if gpu_is_skipped() {
        return;
    }

    captures_of(
        SPRITES,
        &[Lighting::Traced, Lighting::Rasterized],
        |lighting, pixels| {
            let [plain, tagged, unsaid, glowing] = PLAIN_TAGGED_UNSAID_GLOWING
                .map(|across| channels_over(pixels, across, [-0.2, 0.2]));
            let [white, white_tagged] = [0, 1]
                .map(|nth| PLAIN_TAGGED_UNSAID_GLOWING[nth])
                .map(|across| channels_over(pixels, across, [-1.4, -1.0]));

            for (one, other) in [(plain, tagged), (plain, glowing), (white, white_tagged)] {
                assert!(
                    farthest_apart(one, other) < MOST_APART,
                    "{lighting:?}: {one:?} {other:?}"
                );
            }

            assert!(
                farthest_apart(plain, unsaid) > 2.0 * MOST_APART,
                "{lighting:?}: {plain:?} {unsaid:?}"
            );
        },
    );
}

#[test]
fn a_panel_of_a_tagged_picture_looks_as_one_of_the_same_colours_in_srgb() {
    if gpu_is_skipped() {
        return;
    }

    captures_of(PANELS, &[Lighting::Rasterized], |_, pixels| {
        let [plain, tagged, unsaid] =
            THREE_PANELS.map(|across| channels_over(pixels, across, [-0.2, 0.2]));

        assert!(plain[0] > 100.0, "{plain:?}");
        assert!(farthest_apart(plain, tagged) < 1.5, "{plain:?} {tagged:?}");
        assert!(farthest_apart(plain, unsaid) > 5.0, "{plain:?} {unsaid:?}");
    });
}

#[test]
fn a_panel_shows_a_ktx2_as_it_shows_the_picture_it_was_made_of() {
    if gpu_is_skipped() {
        return;
    }

    let scene = PANELS
        .replace("tagged.png", "blocks.ktx2")
        .replace("unsaid.png", "tagged.ktx2");

    captures_of(&scene, &[Lighting::Rasterized], |_, pixels| {
        let [plain, blocks, tagged] =
            THREE_PANELS.map(|across| channels_over(pixels, across, [-0.2, 0.2]));

        assert!(plain[0] > 100.0, "{plain:?}");
        assert!(farthest_apart(plain, blocks) < 2.0, "{plain:?} {blocks:?}");
        assert!(farthest_apart(plain, tagged) < 2.0, "{plain:?} {tagged:?}");
    });
}

#[test]
fn a_picture_and_a_glow_of_two_spaces_are_cooked_ahead_as_they_are_worn() {
    const PROJECT: &str = "laurus = \"project\"\nversion = 1\nname = \"Bricks\"\n";

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let folders = scratch.folders();
    let gpu = gpu();
    let project = scratch.path("project");
    let into = scratch.path("shown.png");

    fs::create_dir_all(&project).expect("a project's folder");
    pictures_into(&project);
    fs::write(project.join("project.toml"), PROJECT).expect("a project");
    fs::write(project.join("scene.toml"), SPRITES).expect("a scene");

    let ahead = cooked_ahead(&project, &folders, |_| {}).expect("a project cooked");
    let shelves = on_the_shelves(&folders.library);

    let mut stage =
        Stage::open(&gpu, &project.join("scene.toml"), &folders, Game::default()).expect("a scene");

    captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

    assert_eq!([ahead.made, ahead.failed], [8, 0]);
    assert_eq!(on_the_shelves(&folders.library), shelves);
}
