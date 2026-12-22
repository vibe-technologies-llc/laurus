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

const A_WALL_STRUCK_FROM_THE_EAST_AND_LIT_FROM_THE_WEST: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 45.0
sun_bearing = 270.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"

[entities.wall]
place = { at = [0.0, 1.2, 0.0], bearing = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = { struck_over = 100.0, pieces = 56, reaches = 0.4, holds_below = 0.4, goes_after = 1.0 }
script.file = "strikes.rhai"

[entities.looking]
name = "looking"
place = { at = [0.0, 14.0, 0.0], pitch = -90.0 }
view.field = 24.2
"#;

const STRIKES: &str = r#"
fn begins() {
    strike(me, vec(0.0, 2.0, 0.0), vec(-800.0, 0.0, 0.0));
}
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
fn light_falls_through_the_hole_broken_in_a_wall_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    for plain in [Plain::Ground, Plain::Wall] {
        let file = scratch.path(&format!("models/{}.glb", plain.name()));

        fs::write(file, plain.as_glb()).expect("a model");
    }

    fs::write(
        scratch.path("scene.toml"),
        A_WALL_STRUCK_FROM_THE_EAST_AND_LIT_FROM_THE_WEST,
    )
    .expect("a scene");
    fs::write(scratch.path("strikes.rhai"), STRIKES).expect("a script");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_secs(4));

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        captured(&gpu, &mut stage, &capture_of(&into)).expect("a capture");

        let (_, pixels) = shown(&into);
        let through_the_hole = brightness_over(&pixels, [1.6, 2.1], [-0.3, 0.3]);
        let behind_what_stands = brightness_over(&pixels, [1.0, 1.6], [1.2, 1.8]);

        assert!(
            behind_what_stands < through_the_hole * 0.75,
            "{lighting:?}: {behind_what_stands} in the shadow, {through_the_hole} through the hole"
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
