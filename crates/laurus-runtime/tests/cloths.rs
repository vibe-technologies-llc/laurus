use std::{fs, path::Path, time::Duration};

use laurus_asset::Plain;
use laurus_runtime::{Capture, Filming, Game, Lighting, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SIDE: usize = 96;
const METRES_HIGH: f64 = 6.0;
const PIXELS_A_METRE: f64 = SIDE as f64 / METRES_HIGH;

const A_FLAG_BLOWN_SOUTH_AND_LIT_FROM_THE_WEST: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 45.0
sun_bearing = 270.0

[wind]
toward = 180.0
speed = 9.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"

[entities.flag]
place.at = [0.0, 2.0, 0.0]
model.file = "models/flag.glb"
cloth = {}

[entities.hoist]
parent = "flag"
pin = { at = [0.0, -0.5, 0.0], size = [0.02, 1.1, 0.1] }

[entities.looking]
name = "looking"
place = { at = [0.0, 14.0, 0.0], pitch = -90.0 }
view.field = 24.2
"#;

fn brightness_over(pixels: &[u8], east: [f64; 2], south: [f64; 2]) -> f64 {
    let pixel = |metres: f64| (SIDE as f64 * 0.5 + metres * PIXELS_A_METRE) as usize;
    let [columns, rows] = [east, south].map(|[from, to]| pixel(from)..pixel(to));

    let count = (columns.len() * rows.len()) as f64;

    pixels
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(at, _)| columns.contains(&(at % SIDE)) && rows.contains(&(at / SIDE)))
        .map(|(_, pixel)| pixel.iter().map(|part| f64::from(*part)).sum::<f64>() / count)
        .sum()
}

fn capture_of(into: &Path) -> Capture<'_> {
    Capture {
        view: Some("looking"),
        size: Size {
            width: SIDE as u32,
            height: SIDE as u32,
        },
        frames: 16,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    }
}

#[test]
fn a_flag_throws_the_shadow_of_how_it_flies_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    for plain in [Plain::Ground, Plain::Flag] {
        let file = scratch.path(&format!("models/{}.glb", plain.name()));

        fs::write(file, plain.as_glb()).expect("a model");
    }

    fs::write(
        scratch.path("scene.toml"),
        A_FLAG_BLOWN_SOUTH_AND_LIT_FROM_THE_WEST,
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_secs(3));

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

        let (_, pixels) = shown(&into);
        let where_it_flies = brightness_over(&pixels, [1.2, 1.7], [0.3, 0.9]);
        let where_it_does_not = brightness_over(&pixels, [1.2, 1.7], [-0.9, -0.3]);

        assert!(
            where_it_flies < where_it_does_not * 0.75,
            "{lighting:?}: {where_it_flies} in the shadow, {where_it_does_not} out of it"
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
