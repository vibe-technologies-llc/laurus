use std::{
    fs::{self, File},
    io::BufWriter,
};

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

fn staged(gpu: &Gpu, scratch: &Scratch) -> Stage {
    let mut stage = Stage::open(
        gpu,
        &scratch.path("striped.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a staged scene");

    stage.wait_for_what_is_coming();
    stage
}

fn is_a_tail(streaming: Streaming) -> bool {
    streaming.textures == 1 && streaming.held < 2 * ACROSS_A_TAIL * ACROSS_A_TAIL
}

fn plays(gpu: &Gpu, stage: &mut Stage) {
    let view = stage.view(Some("close by")).expect("a view");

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

    let mut stage = staged(&gpu, &scratch);

    assert!(is_a_tail(stage.streaming()), "{:?}", stage.streaming());

    for _ in 0..TIMES_PLAYED {
        if !is_a_tail(stage.streaming()) {
            break;
        }

        plays(&gpu, &mut stage);
    }

    let sharp = stage.streaming();

    assert!(sharp.held > 4 * ACROSS_A_TAIL * ACROSS_A_TAIL, "{sharp:?}");
    assert_eq!(sharp.held, sharp.wanted);
}

#[test]
fn a_capture_waits_for_every_level_it_wants_and_is_the_same_whatever_was_played_before() {
    const FAR_APART: u8 = 128;

    if gpu_is_skipped() {
        return;
    }

    let scratch = with_a_striped_square();
    let gpu = gpu();

    let mut fresh = staged(&gpu, &scratch);

    let at_once = pictured(&gpu, &mut fresh, &scratch);

    let mut played = staged(&gpu, &scratch);

    for _ in 0..TIMES_PLAYED / 10 {
        plays(&gpu, &mut played);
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
