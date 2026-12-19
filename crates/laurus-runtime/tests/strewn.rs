use std::{fs, ops::Range, time::Duration};

use laurus_asset::Heights;
use laurus_runtime::{Capture, Filming, Game, Plant, Size, Stage, captured, plant_into};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SAMPLES: u32 = 65;
const WIDE: usize = 128;
const LOOKED_AT: Size = Size {
    width: WIDE as u32,
    height: 96,
};
const PLENTY: usize = 1000;
const HARDLY_ANY: usize = 40;
const LESS_RED: u8 = 90;

const SLOPE: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[wind]
speed = 6.0

[entities.slope]
terrain = { heights = "slope.png", across = 64.0, rises = 10.0 }

[entities.red]
parent = "slope"
ground = { tint = [0.5, 0.05, 0.05] }

[entities.grasses]
parent = "slope"
strewn = { model = "grass.glb", a_square_metre = 6.0, sways = 1.0, lowest = 5.0 }

[entities.gone]
parent = "slope"
strewn = { model = "gone.glb" }

[entities.above]
name = "above"
place = { at = [0.0, 45.0, 0.0], pitch = -90.0 }
view = { field = 50.0 }
"#;

#[test]
fn what_is_strewn_over_a_terrain_grows_where_it_is_let_and_what_is_not_there_is_said() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, |x, _| x as f32 / (SAMPLES - 1) as f32);

    fs::write(scratch.path("slope.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), SLOPE).expect("a scene");
    plant_into(&scratch.path("grass.glb"), Plant::Grass, 1).expect("a plant");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_millis(100));

    let capture = Capture {
        view: Some("above"),
        size: LOOKED_AT,
        frames: 8,
        filming: Filming::Settled,
        hdr: false,
        into: &into,
    };

    captured(&gpu, &mut stage, &capture).expect("a capture");

    let (_, pixels) = shown(&into);
    let grown_in = |columns: Range<usize>| {
        pixels
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .filter(|(at, [red, green, _])| {
                columns.contains(&(at % WIDE)) && red.saturating_sub(*green) < LESS_RED
            })
            .count()
    };
    let [low, high] = [0..WIDE / 4, WIDE * 3 / 4..WIDE].map(grown_in);

    assert!(high > PLENTY, "{high}");
    assert!(low < HARDLY_ANY, "{low}");
    assert!(stage.missing().iter().eq(["gone.glb"]));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
