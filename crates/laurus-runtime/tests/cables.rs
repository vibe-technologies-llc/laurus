use std::{fs, path::Path, time::Duration};

use laurus_runtime::{Capture, Filming, Folders, Game, Gpu, Lighting, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SIDE: usize = 96;

const A_WIRE_AGAINST_THE_SKY: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 50.0
sun_bearing = 180.0

[wind]
toward = 0.0
speed = 8.0

[entities.wire]
place.at = [-40.0, 30.0, -40.0]
cable = { to = "end", length = 82.0, thick = 60.0, material = "soot.toml" }

[entities.end]
place.at = [40.0, 30.0, -40.0]

[entities.eye]
name = "eye"
place = { at = [0.0, 27.0, 0.0], pitch = 0.0 }
view.field = 40.0
"#;

const A_ROPE_OVER_A_FLOOR: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 45.0
sun_bearing = 0.0

[entities.floor]
place.at = [0.0, 0.0, 0.0]
profile = { points = "-6 -0.2, 6 -0.2, 6 0, -6 0" }

[entities.floor-1]
parent = "floor"
place.at = [0.0, 0.0, -6.0]
point.rank = 1

[entities.floor-2]
parent = "floor"
place.at = [0.0, 0.0, 6.0]
point.rank = 2

[entities.rope]
place.at = [-2.0, 2.0, 0.0]
cable = { to = "end", length = 4.0, thick = 200.0, meets_solids = true }

[entities.end]
place.at = [2.0, 2.0, 0.0]

[entities.eye]
name = "eye"
place = { at = [0.0, 14.0, 0.0], pitch = -90.0 }
view.field = 30.0
"#;

const SOOT: &str = r#"
laurus = "material"
version = 1

colour = [0.01, 0.01, 0.01]
roughness = 1.0
"#;

fn scratch_of(scene: &str) -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), scene).expect("a scene");
    fs::write(scratch.path("soot.toml"), SOOT).expect("a material");

    scratch
}

fn opened(
    open: impl FnOnce(&Gpu, &Path, &Folders, Game) -> laurus_runtime::Result<Stage>,
    (scratch, gpu): (&Scratch, &Gpu),
) -> Stage {
    open(
        gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene")
}

fn brightness(stage: &mut Stage, (gpu, into): (&Gpu, &Path), frames: u32) -> Vec<f64> {
    let capture = Capture {
        view: Some("eye"),
        size: Size {
            width: SIDE as u32,
            height: SIDE as u32,
        },
        frames,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    shown(into)
        .1
        .as_chunks::<3>()
        .0
        .iter()
        .map(|pixel| pixel.iter().map(|part| f64::from(*part)).sum::<f64>() / 3.0)
        .collect()
}

fn darkest_in_each_column(pixels: &[f64]) -> Vec<f64> {
    (0..SIDE)
        .map(|column| {
            let rows = |row: usize| pixels[row * SIDE + column];

            (3..SIDE / 2 + 8)
                .map(|row| {
                    let sky = rows(row - 3).midpoint(rows(row + 3));

                    1.0 - rows(row) / sky
                })
                .fold(0.0, f64::max)
        })
        .collect()
}

#[test]
fn a_wire_thinner_than_a_pixel_is_a_line_with_no_gaps_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(A_WIRE_AGAINST_THE_SKY);
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let mut stage = opened(Stage::open, (&scratch, &gpu));

    stage.play_for(Duration::from_secs(1));

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        let darker = darkest_in_each_column(&brightness(&mut stage, (&gpu, &into), 24));
        let least = darker.iter().copied().fold(f64::INFINITY, f64::min);
        let usual = darker.iter().sum::<f64>() / darker.len() as f64;

        assert!(
            usual > 0.15 && least > usual / 3.0,
            "{lighting:?}: {darker:.2?}"
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_rope_throws_its_shadow_where_it_hangs_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(A_ROPE_OVER_A_FLOOR);
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let mut stage = opened(Stage::open, (&scratch, &gpu));

    stage.play_for(Duration::from_secs(1));

    let pixels_a_metre = SIDE as f64 / (2.0 * 14.0 * 15.0_f64.to_radians().tan());
    let row = |south: f64| (SIDE as f64 * 0.5 + south * pixels_a_metre) as usize;

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        let pixels = brightness(&mut stage, (&gpu, &into), 24);
        let across = |row: usize| {
            let columns = SIDE / 2 - 6..SIDE / 2 + 6;

            pixels[row * SIDE + columns.start..row * SIDE + columns.end]
                .iter()
                .sum::<f64>()
                / columns.len() as f64
        };
        let shadowed = (row(0.6)..row(2.2))
            .map(across)
            .fold(f64::INFINITY, f64::min);
        let lit = across(row(-1.5));

        assert!(
            shadowed < lit * 0.6,
            "{lighting:?}: {shadowed} in the shadow, {lit} out of it"
        );
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn nothing_of_a_cable_moves_while_nothing_plays() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(A_WIRE_AGAINST_THE_SKY);
    let gpu = gpu();

    let mut stage = opened(Stage::open_to_edit, (&scratch, &gpu));

    let placed = |stage: &mut Stage| {
        stage.advance(Duration::from_millis(400));

        stage
            .placings()
            .all()
            .map(|(_, placing)| (placing.whose, placing.at, placing.turned))
            .collect::<Vec<_>>()
    };
    let before = placed(&mut stage);

    assert!(!before.is_empty());

    for _ in 0..4 {
        assert_eq!(placed(&mut stage), before);
    }
}
