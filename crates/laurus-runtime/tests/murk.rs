use std::fs;

use laurus_runtime::{Capture, Filming, Game, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const ACROSS: usize = 64;

const SOOT: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 40.0

[entities.chimney]
place = { at = [-8.0, 2.0, -20.0], scale = 2.0 }

[entities.soot]
parent = "chimney"
murk = { shape = "ball", size = [8.0, 8.0, 8.0], visibility = 4.0, colour = [0.0, 0.0, 0.0] }

[entities.eyes]
place = { at = [0.0, 2.0, 0.0], pitch = 10.0 }
view = { field = 60.0 }
"#;

#[test]
fn murk_a_scene_asks_for_stands_where_its_entity_does_and_as_large_as_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    fs::write(scratch.path("scene.toml"), SOOT).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");
    let capture = Capture {
        view: Some("eyes"),
        size: Size {
            width: ACROSS as u32,
            height: ACROSS as u32,
        },
        frames: 4,
        filming: Filming::Settled,
        hdr: false,
        upscaler: None,
        into: &into,
    };

    captured(&gpu, &mut stage, &capture).expect("a capture");

    let (_, pixels) = shown(&into);
    let at = |column: usize, row: usize| pixels[(row * ACROSS + column) * 3 + 1];

    assert!(at(10, 43) < 40, "{}", at(10, 43));
    assert!(at(54, 43) > 70, "{}", at(54, 43));
    assert!(at(10, 4) > 70, "{}", at(10, 4));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
