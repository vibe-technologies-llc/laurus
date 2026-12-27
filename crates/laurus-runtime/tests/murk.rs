use std::fs;

use laurus_runtime::{Capture, Filming, Game, Gpu, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

pub(crate) const ACROSS: usize = 64;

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

const UNDER_AN_OVERCAST: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 40.0

[clouds]
covers = 1.0
level = 900.0
thick = 500.0

[entities.eyes]
place = { at = [0.0, 2.0, 0.0], pitch = 40.0 }
view = { field = 60.0 }
"#;

pub(crate) fn pictured(gpu: &Gpu, scene: &str) -> Vec<u8> {
    let scratch = Scratch::with_a_scene();
    let into = scratch.path("shown.png");

    fs::write(scratch.path("scene.toml"), scene).expect("a scene");

    let mut stage = Stage::open(
        gpu,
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
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    captured(gpu, &mut stage, &capture).expect("a capture");

    shown(&into).1
}

#[test]
fn murk_a_scene_asks_for_stands_where_its_entity_does_and_as_large_as_it() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let pixels = pictured(&gpu, SOOT);
    let at = |column: usize, row: usize| pixels[(row * ACROSS + column) * 3 + 1];

    assert!(at(10, 43) < 40, "{}", at(10, 43));
    assert!(at(54, 43) > 70, "{}", at(54, 43));
    assert!(at(10, 4) > 70, "{}", at(10, 4));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn clouds_a_scene_asks_for_hide_its_sky() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let blue_over_red = |scene: &str| {
        let pixels = pictured(&gpu, scene);
        let [red, blue] = [0, 2].map(|part| {
            pixels
                .iter()
                .skip(part)
                .step_by(3)
                .map(|shown| f32::from(*shown))
                .sum::<f32>()
        });

        blue / red
    };
    let overcast = blue_over_red(UNDER_AN_OVERCAST);
    let open = blue_over_red(&UNDER_AN_OVERCAST.replace("covers = 1.0", "covers = 0.0"));

    assert!(overcast < 1.1, "{overcast}");
    assert!(open > 1.3, "{open}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
