use std::{
    fs::{self, File},
    io::BufWriter,
};

use glam::Vec3;
use laurus_runtime::{Capture, Filming, Game, Gpu, Size, Stage, Streaming, captured, frames_told};
use png::{BitDepth, ColorType};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const ACROSS: u32 = 1024;
const ACROSS_A_TAIL: u64 = 256;
const FRAMES_AT_ONCE: u32 = 30;
const TIMES_PLAYED: usize = 40;
const SQUARES_ACROSS: u16 = 160;
const METRES_ACROSS: f32 = 4.0;
const BYTES_A_CORNER: usize = 24;
const RIPPLES: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 25.0

[entities.ripples]
model = { file = "models/ripples.gltf" }

[entities.close-by]
name = "close by"
place = { at = [0.0, 0.5, 1.0], pitch = -30.0 }
view = { field = 45.0 }

[entities.far-off]
name = "far off"
place = { at = [0.0, 300.0, 300.0], pitch = -45.0 }
view = { field = 45.0 }
"#;
const SEEN: Size = Size {
    width: 64,
    height: 64,
};
const STRIPED_SQUARE: &str = r#"{
    "asset": { "version": "2.0" },
    "buffers": [{ "uri": "striped.bin", "byteLength": 92 }],
    "bufferViews": [
        { "buffer": 0, "byteLength": 48 },
        { "buffer": 0, "byteOffset": 48, "byteLength": 32 },
        { "buffer": 0, "byteOffset": 80, "byteLength": 12 }
    ],
    "accessors": [
        {
            "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
            "min": [0, 0, 0], "max": [1, 1, 0]
        },
        { "bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC2" },
        { "bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR" }
    ],
    "images": [{ "uri": "striped.png" }],
    "textures": [{ "source": 0 }],
    "materials": [{
        "pbrMetallicRoughness": { "baseColorFactor": [0, 0, 0, 1] },
        "emissiveFactor": [1, 1, 1],
        "emissiveTexture": { "index": 0 }
    }],
    "meshes": [{
        "primitives": [{
            "attributes": { "POSITION": 0, "TEXCOORD_0": 1 }, "indices": 2, "material": 0
        }]
    }],
    "nodes": [{ "mesh": 0 }],
    "scenes": [{ "nodes": [0] }],
    "scene": 0
}"#;
const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.square]
model = { file = "models/striped.gltf", nits = 100.0 }

[entities.close-by]
name = "close by"
place = { at = [0.5, 0.5, 0.05] }
view = { field = 45.0 }
"#;

fn with_a_striped_square() -> Scratch {
    let scratch = Scratch::with_a_scene();
    let corners: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let along: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];

    let bytes: Vec<u8> = corners
        .as_flattened()
        .iter()
        .chain(along.as_flattened())
        .flat_map(|part| part.to_le_bytes())
        .chain(indices.iter().flat_map(|index| index.to_le_bytes()))
        .collect();
    let stripes: Vec<u8> = (0..ACROSS * ACROSS)
        .flat_map(|texel| {
            [if (texel % ACROSS / 2).is_multiple_of(2) {
                255
            } else {
                0
            }; 3]
        })
        .collect();
    let file = File::create(scratch.path("models/striped.png")).expect("a picture");
    let mut picture = png::Encoder::new(BufWriter::new(file), ACROSS, ACROSS);

    picture.set_color(ColorType::Rgb);
    picture.set_depth(BitDepth::Eight);
    picture
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&stripes))
        .expect("a picture");
    fs::write(scratch.path("models/striped.bin"), bytes).expect("a buffer");
    fs::write(scratch.path("models/striped.gltf"), STRIPED_SQUARE).expect("a model");
    fs::write(scratch.path("striped.toml"), SCENE).expect("a scene");

    scratch
}

fn height_at(x: f32, z: f32) -> f32 {
    0.08 * (x * 3.0).sin() * (z * 2.0).cos() + 0.004 * (x * 40.0).sin() * (z * 37.0).sin()
}

fn with_ripples() -> Scratch {
    let scratch = Scratch::with_a_scene();
    let step = METRES_ACROSS / f32::from(SQUARES_ACROSS);
    let row = SQUARES_ACROSS + 1;

    let corners: Vec<[f32; 6]> = (0..row)
        .flat_map(|across| (0..row).map(move |along| [along, across]))
        .map(|at| at.map(|at| f32::from(at).mul_add(step, -METRES_ACROSS / 2.0)))
        .map(|[x, z]| {
            let sloped = |[aside, ahead]: [f32; 2]| {
                (height_at(x - aside, z - ahead) - height_at(x + aside, z + ahead)) / (2.0 * step)
            };
            let normal = Vec3::new(sloped([step, 0.0]), 1.0, sloped([0.0, step])).normalize();

            [x, height_at(x, z), z, normal.x, normal.y, normal.z]
        })
        .collect();
    let indices: Vec<u16> = (0..SQUARES_ACROSS)
        .flat_map(|across| (0..SQUARES_ACROSS).map(move |along| across * row + along))
        .flat_map(|corner| {
            let beyond = corner + row;

            [corner, beyond, corner + 1, corner + 1, beyond, beyond + 1]
        })
        .collect();

    let bytes: Vec<u8> = corners
        .as_flattened()
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .chain(indices.iter().flat_map(|index| index.to_le_bytes()))
        .collect();
    let of_the_corners = corners.len() * BYTES_A_CORNER;
    let half = METRES_ACROSS / 2.0;

    let model = format!(
        r#"{{
    "asset": {{ "version": "2.0" }},
    "buffers": [{{ "uri": "ripples.bin", "byteLength": {all} }}],
    "bufferViews": [
        {{ "buffer": 0, "byteLength": {of_the_corners}, "byteStride": {BYTES_A_CORNER} }},
        {{ "buffer": 0, "byteOffset": {of_the_corners}, "byteLength": {of_the_indices} }}
    ],
    "accessors": [
        {{
            "bufferView": 0, "componentType": 5126, "count": {count}, "type": "VEC3",
            "min": [-{half}, -1, -{half}], "max": [{half}, 1, {half}]
        }},
        {{
            "bufferView": 0, "byteOffset": 12, "componentType": 5126, "count": {count},
            "type": "VEC3"
        }},
        {{ "bufferView": 1, "componentType": 5123, "count": {indexed}, "type": "SCALAR" }}
    ],
    "meshes": [{{
        "primitives": [{{ "attributes": {{ "POSITION": 0, "NORMAL": 1 }}, "indices": 2 }}]
    }}],
    "nodes": [{{ "mesh": 0 }}],
    "scenes": [{{ "nodes": [0] }}],
    "scene": 0
}}"#,
        all = bytes.len(),
        of_the_indices = bytes.len() - of_the_corners,
        count = corners.len(),
        indexed = indices.len(),
    );

    fs::write(scratch.path("models/ripples.bin"), bytes).expect("a buffer");
    fs::write(scratch.path("models/ripples.gltf"), model).expect("a model");
    fs::write(scratch.path("ripples.toml"), RIPPLES).expect("a scene");

    scratch
}

fn staged(gpu: &Gpu, scratch: &Scratch, scene: &str) -> Stage {
    let mut stage = Stage::open(
        gpu,
        &scratch.path(scene),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a staged scene");

    stage.wait_for_what_is_coming();
    stage
}

fn is_a_tail(streaming: Streaming) -> bool {
    streaming.textures.count == 1 && streaming.textures.held < 2 * ACROSS_A_TAIL * ACROSS_A_TAIL
}

fn plays(gpu: &Gpu, stage: &mut Stage, from: &str) {
    let view = stage.view(Some(from)).expect("a view");

    frames_told(gpu, stage, view, SEEN, FRAMES_AT_ONCE).expect("frames that ran");
}

fn pictured(gpu: &Gpu, stage: &mut Stage, scratch: &Scratch) -> Vec<u8> {
    let into = scratch.path("striped-shown.png");
    let capture = Capture {
        view: Some("close by"),
        size: SEEN,
        frames: 4,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    shown(&into).1
}

#[test]
fn a_model_shows_at_once_by_the_coarsest_of_its_textures_and_sharpens_as_it_is_played() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = with_a_striped_square();
    let gpu = gpu();

    let mut stage = staged(&gpu, &scratch, "striped.toml");

    assert!(is_a_tail(stage.streaming()), "{:?}", stage.streaming());

    for _ in 0..TIMES_PLAYED {
        if !is_a_tail(stage.streaming()) {
            break;
        }

        plays(&gpu, &mut stage, "close by");
    }

    let sharp = stage.streaming();

    assert!(
        sharp.textures.held > 4 * ACROSS_A_TAIL * ACROSS_A_TAIL,
        "{sharp:?}"
    );
    assert_eq!(sharp.textures.held, sharp.textures.wanted);
}

#[test]
fn a_capture_waits_for_every_level_it_wants_and_is_the_same_whatever_was_played_before() {
    const FAR_APART: u8 = 128;

    if gpu_is_skipped() {
        return;
    }

    let scratch = with_a_striped_square();
    let gpu = gpu();

    let mut fresh = staged(&gpu, &scratch, "striped.toml");

    let at_once = pictured(&gpu, &mut fresh, &scratch);

    let mut played = staged(&gpu, &scratch, "striped.toml");

    for _ in 0..TIMES_PLAYED / 10 {
        plays(&gpu, &mut played, "close by");
    }

    let after_playing = pictured(&gpu, &mut played, &scratch);
    let (darkest, brightest) = (
        at_once.iter().min().expect("a pixel"),
        at_once.iter().max().expect("a pixel"),
    );

    assert!(!is_a_tail(fresh.streaming()));
    assert!(brightest - darkest > FAR_APART, "{darkest} {brightest}");
    assert!(at_once == after_playing);
}

fn is_as_wanted(stage: &Stage) -> bool {
    let Streaming { shapes, coming, .. } = stage.streaming();

    coming == 0 && shapes.held == shapes.wanted
}

#[test]
fn a_model_of_many_triangles_shows_at_once_by_its_coarsest_and_grows_finer_as_one_is_near() {
    const TIMES_FINER: u64 = 8;

    if gpu_is_skipped() {
        return;
    }

    let scratch = with_ripples();
    let gpu = gpu();

    let mut stage = staged(&gpu, &scratch, "ripples.toml");

    let begun = stage.streaming().shapes;

    plays(&gpu, &mut stage, "far off");
    plays(&gpu, &mut stage, "far off");

    let far_off = stage.streaming().shapes;

    for _ in 0..TIMES_PLAYED {
        plays(&gpu, &mut stage, "close by");

        if stage.streaming().shapes.held > begun.held && is_as_wanted(&stage) {
            break;
        }
    }

    let near = stage.streaming().shapes;

    assert_eq!(begun.count, 1);
    assert_eq!(far_off.held, begun.held);
    assert_eq!(near.held, near.wanted);
    assert!(near.held > begun.held * TIMES_FINER, "{begun:?} {near:?}");
}

#[test]
fn a_capture_of_a_model_in_pages_is_the_same_whatever_was_played_before() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = with_ripples();
    let gpu = gpu();

    let captured_after = |played: &[&str]| {
        let mut stage = staged(&gpu, &scratch, "ripples.toml");

        for from in played {
            for _ in 0..TIMES_PLAYED / 10 {
                plays(&gpu, &mut stage, from);
            }
        }

        let shown = pictured(&gpu, &mut stage, &scratch);

        (stage.streaming().shapes, shown)
    };
    let at_once = captured_after(&[]);
    let after_playing = captured_after(&["close by", "far off"]);

    assert_eq!(at_once.0, after_playing.0);
    assert!(at_once.1 == after_playing.1);
}

#[test]
fn a_model_whose_finest_page_is_damaged_is_shown_by_the_rest() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = with_ripples();
    let gpu = gpu();

    drop(staged(&gpu, &scratch, "ripples.toml"));

    let stored = fs::read_dir(scratch.path("library/models"))
        .expect("a library")
        .map(|entry| entry.expect("a file").path())
        .max_by_key(|path| fs::metadata(path).expect("a file").len())
        .expect("a stored model");
    let mut bytes = fs::read(&stored).expect("a stored model");

    let last = bytes.len() - 1;

    bytes[last] ^= 0x10;
    fs::write(&stored, bytes).expect("a damaged model");

    let mut stage = staged(&gpu, &scratch, "ripples.toml");

    let begun = stage.streaming().shapes;

    for _ in 0..TIMES_PLAYED / 4 {
        plays(&gpu, &mut stage, "close by");
    }

    let shapes = stage.streaming().shapes;

    assert_eq!(begun.count, 1);
    assert!(shapes.held > begun.held, "{begun:?} {shapes:?}");
    assert!(is_as_wanted(&stage));
}
