use std::{fs, path::Path, time::Duration};

use laurus_asset::Plain;
use laurus_runtime::{Game, Gpu, Stage, exported};

use crate::{
    decals::{pixel_at, seen, until, with_models},
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const MIDDLE: [f64; 2] = [0.5, 0.5];
const CORNER: [f64; 2] = [-3.9, -3.9];
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const PROJECT: &str = r#"
laurus = "project"
version = 1
name = "Dusk"
opens = "scene.toml"
"#;
const TURNS_BLUE: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 3 {
        me.view.saturation = 1.2;
        me.view.gain = vec(0.1, 0.1, 1.0);
    }

    if steps == 40 {
        me.view.table = "green.cube";
    }
}
"#;

fn seen_from(view: &str) -> String {
    format!(
        r#"
laurus = "scene"
version = 1

[sky]
sun_height = 80.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"

[entities.looking]
name = "looking"
place = {{ at = [0.0, 40.0, 0.0], pitch = -90.0 }}
view = {{ field = 11.42 {view} }}
"#
    )
}

fn table_that_gives([red, green, blue]: [f32; 3]) -> String {
    let nodes: String = (0..8)
        .map(|node| {
            let bright = [node & 1, node >> 1 & 1, node >> 2 & 1]
                .into_iter()
                .max()
                .unwrap_or(0) as f32;

            format!("{} {} {}\n", red * bright, green * bright, blue * bright)
        })
        .collect();

    format!("TITLE \"plain\"\nLUT_3D_SIZE 2\n{nodes}")
}

fn writes(scratch: &Scratch, named: &str, gives: [f32; 3]) {
    fs::write(scratch.path(named), table_that_gives(gives)).expect("a table");
}

fn opened(gpu: &Gpu, scratch: &Scratch, scene: &str) -> Stage {
    fs::write(scratch.path("scene.toml"), scene).expect("a scene");

    Stage::open(
        gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage")
}

fn is_mostly(part: usize, pixel: [f64; 3]) -> bool {
    (0..3).all(|other| other == part || pixel[part] > 1.6 * pixel[other])
}

#[test]
fn a_table_is_laid_once_it_is_there_and_as_it_is_written_again_and_none_where_it_is_damaged() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();

    let mut stage = opened(&gpu, &scratch, &seen_from(", table = \"dusk.cube\""));
    let middle = |stage: &mut Stage| pixel_at(&seen(stage, &gpu, &scratch), MIDDLE);

    assert!(stage.missing().contains("dusk.cube"));

    let plain = middle(&mut stage);

    writes(&scratch, "dusk.cube", [1.0, 0.1, 0.1]);

    assert!(until(&mut stage, |stage| stage.missing().is_empty()));

    stage.wait_for_what_is_coming();

    let red = middle(&mut stage);

    writes(&scratch, "dusk.cube", [0.1, 0.1, 1.0]);

    assert!(until(&mut stage, |stage| stage.is_bringing().is_some()));
    assert!(until(&mut stage, |stage| {
        stage.is_bringing().is_none() && stage.missing().is_empty()
    }));

    let blue = middle(&mut stage);

    fs::write(scratch.path("dusk.cube"), "LUT_3D_SIZE 2\n0 0 0\n").expect("a file");

    assert!(until(&mut stage, |stage| !stage.missing().is_empty()));

    let damaged = middle(&mut stage);

    assert!(!is_mostly(0, plain) && !is_mostly(2, plain), "{plain:?}");
    assert!(is_mostly(0, red), "{red:?}");
    assert!(is_mostly(2, blue), "{blue:?}");
    assert_eq!(damaged, plain);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_script_sets_the_grade_and_the_table_of_a_view_and_a_vignette_takes_the_corners() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();

    writes(&scratch, "green.cube", [0.1, 1.0, 0.1]);
    fs::write(scratch.path("blue.rhai"), TURNS_BLUE).expect("a script");

    let scene = format!(
        "{}script.file = \"blue.rhai\"\n",
        seen_from(", vignette = 0.9, vignette_reaches = 0.8")
    );
    let mut stage = opened(&gpu, &scratch, &scene);
    let seen = |stage: &mut Stage| seen(stage, &gpu, &scratch);

    let before = seen(&mut stage);

    for _ in 0..10 {
        stage.advance(A_SIXTIETH);
    }

    let blue = seen(&mut stage);

    for _ in 0..60 {
        stage.advance(A_SIXTIETH);
    }

    stage.wait_for_what_is_coming();

    let green = seen(&mut stage);
    let sum = |pixel: [f64; 3]| pixel.into_iter().sum::<f64>();

    assert!(!is_mostly(2, pixel_at(&before, MIDDLE)));
    assert!(sum(pixel_at(&before, CORNER)) < 0.6 * sum(pixel_at(&before, MIDDLE)));
    assert!(
        is_mostly(2, pixel_at(&blue, MIDDLE)),
        "{:?}",
        pixel_at(&blue, MIDDLE)
    );
    assert!(
        is_mostly(1, pixel_at(&green, MIDDLE)),
        "{:?}",
        pixel_at(&green, MIDDLE)
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn the_table_of_a_view_is_carried_in_an_export() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();
    let program = scratch.path("program");
    let project = scratch.path("project");
    let into = scratch.path("export");

    let writes_there = |named: &str, bytes: &[u8]| {
        let path = project.join(named);

        fs::create_dir_all(path.parent().unwrap_or(Path::new(""))).expect("a folder");
        fs::write(path, bytes).expect("a file");
    };

    writes_there("project.toml", PROJECT.as_bytes());
    writes_there("models/ground.glb", &Plain::Ground.as_glb());
    writes_there(
        "scene.toml",
        seen_from(", table = \"looks/red.cube\"").as_bytes(),
    );
    writes_there(
        "looks/red.cube",
        table_that_gives([1.0, 0.1, 0.1]).as_bytes(),
    );
    fs::write(&program, "a program").expect("a program");

    exported(&project, &into, &scratch.folders(), &program).expect("an export");

    let elsewhere = with_models();
    let carried = elsewhere.path("game.laurus");

    fs::copy(into.join("game.laurus"), &carried).expect("the pack, taken elsewhere");

    let mut stage = Stage::open(
        &gpu,
        &carried.join("scene.toml"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("the packed scene");

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert!(is_mostly(
        0,
        pixel_at(&seen(&mut stage, &gpu, &elsewhere), MIDDLE)
    ));
}
