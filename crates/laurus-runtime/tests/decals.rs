use std::{
    fs,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use glam::DVec3;
use laurus_asset::Plain;
use laurus_runtime::{
    Aspect, Capture, Filming, Game, Gpu, Lighting, Reveal, Size, Stage, captured,
};
use laurus_scene::{Id, Known, Place};

use crate::{
    gpu_is_skipped,
    sprites::sized_picture_into,
    staging::{Scratch, gpu, shown},
};

const SIDE: usize = 128;
const METRES_ACROSS: f64 = 8.0;
const PIXELS_A_METRE: f64 = SIDE as f64 / METRES_ACROSS;
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const COMES_WITHIN: Duration = Duration::from_secs(30);

const FROM_ABOVE: &str = r#"
[entities.looking]
name = "looking"
place = { at = [0.0, 40.0, 0.0], pitch = -90.0 }
view.field = 11.42
"#;

const PAINTED: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 80.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"

[entities.paint]
place = { at = [2.0, 0.0, -1.0], pitch = -90.0 }
decal = { picture = "paint.png", size = [2.0, 1.0, 0.4] }
"#;

const MARKED: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 80.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"

[entities.crate]
place.at = [-2.0, 0.5, 0.0]
model.file = "models/crate.glb"
solid = {}
body.moves = "led"
script.file = "marked.rhai"
"#;

const LEAVES_ONE_AND_GOES: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 2 {
        leave_mark(me, vec(-2.0, 1.0, 0.0), vec(0.0, 1.0, 0.0), #{
            tint: vec(1.0, 0.0, 0.0),
            size: vec(3.0, 0.5, 3.0),
        });
    }

    if steps == 20 {
        me.place.at.x = 2.0;
        me.place.bearing = 90.0;
    }
}
"#;

const VISITED: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 80.0

[entities.ground]
place.at = [0.0, -0.25, 0.0]
model.file = "models/ground.glb"

[entities.yard]
from = "yard.toml"
place = {}
region.reach = 100.0
"#;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.paint]
place = { at = [2.0, 0.0, -1.0], pitch = -90.0 }
decal = { tint = [1.0, 0.0, 0.0], size = [2.0, 1.0, 0.4] }
"#;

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

pub fn with_models() -> Scratch {
    let scratch = Scratch::with_a_scene();

    for plain in [Plain::Ground, Plain::Crate] {
        fs::write(
            scratch.path(&format!("models/{}.glb", plain.name())),
            plain.as_glb(),
        )
        .expect("a model");
    }

    scratch
}

pub fn opened(gpu: &Gpu, scratch: &Scratch, scene: &str) -> Stage {
    fs::write(scratch.path("scene.toml"), format!("{scene}{FROM_ABOVE}")).expect("a scene");

    Stage::open(
        gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage")
}

pub fn seen(stage: &mut Stage, gpu: &Gpu, scratch: &Scratch) -> Vec<u8> {
    let into = scratch.path("shown.png");

    captured(gpu, stage, &capture_of(&into)).expect("a capture");

    shown(&into).1
}

pub fn pixel_at(pixels: &[u8], [east, south]: [f64; 2]) -> [f64; 3] {
    let pixel = |metres: f64| (SIDE as f64 * 0.5 + metres * PIXELS_A_METRE) as usize;
    let first = (pixel(south) * SIDE + pixel(east)) * 3;

    [0, 1, 2].map(|part| f64::from(pixels[first + part]))
}

pub fn is_red_at(pixels: &[u8], at: [f64; 2]) -> bool {
    let [red, green, blue] = pixel_at(pixels, at);

    red > 1.6 * green && red > 1.6 * blue
}

pub fn until(stage: &mut Stage, holds: impl Fn(&Stage) -> bool) -> bool {
    let began = Instant::now();

    while !holds(stage) && began.elapsed() < COMES_WITHIN {
        sleep(Duration::from_millis(2));
        stage.advance(A_SIXTIETH);
    }

    holds(stage)
}

fn painted_into(path: &Path, left: [u8; 4], right: [u8; 4]) {
    sized_picture_into(
        path,
        [32, 16],
        |across, _| {
            if across < 16 { left } else { right }
        },
    );
}

#[test]
fn a_decal_is_seen_where_a_scene_lays_it_once_its_picture_is_there_and_as_that_is_written_again() {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const NOTHING: [u8; 4] = [255, 0, 0, 0];
    const LEFT: [f64; 2] = [1.5, -1.0];
    const RIGHT: [f64; 2] = [2.5, -1.0];
    const BESIDE: [f64; 2] = [1.5, -1.8];

    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();
    let picture = scratch.path("paint.png");

    let mut stage = opened(&gpu, &scratch, PAINTED);

    stage.wait_for_what_is_coming();

    assert!(
        stage.missing().contains("paint.png"),
        "{:?}",
        stage.missing()
    );
    assert!(!is_red_at(&seen(&mut stage, &gpu, &scratch), LEFT));

    painted_into(&picture, RED, NOTHING);

    assert!(until(&mut stage, |stage| stage.missing().is_empty()));

    stage.wait_for_what_is_coming();

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        let pixels = seen(&mut stage, &gpu, &scratch);

        assert!(is_red_at(&pixels, LEFT), "{lighting:?}");
        assert!(!is_red_at(&pixels, RIGHT), "{lighting:?}");
        assert!(!is_red_at(&pixels, BESIDE), "{lighting:?}");
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn how_rough_and_metal_a_decal_is_is_read_from_the_green_and_the_blue_of_its_picture() {
    const SMOOTH_METAL_BESIDE_ROUGH_PAINT: [[u8; 4]; 2] = [[0, 51, 255, 255], [255, 204, 0, 255]];
    const LEFT: [f64; 2] = [1.5, -1.0];
    const RIGHT: [f64; 2] = [2.5, -1.0];

    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();
    let [left, right] = SMOOTH_METAL_BESIDE_ROUGH_PAINT;

    painted_into(&scratch.path("finish.png"), left, right);

    let mut stage = opened(
        &gpu,
        &scratch,
        &PAINTED.replace(
            r#"picture = "paint.png""#,
            r#"finish = "finish.png", metal = 1.0"#,
        ),
    );

    stage.wait_for_what_is_coming();

    let [roughness, mirrored] = [Aspect::Roughness, Aspect::MirroredColour].map(|aspect| {
        stage.reveals(Some(Reveal::of(aspect)));

        let pixels = seen(&mut stage, &gpu, &scratch);

        [LEFT, RIGHT].map(|at| pixel_at(&pixels, at)[0])
    });

    assert!((roughness[0] - 51.0).abs() < 4.0, "{roughness:?}");
    assert!((roughness[1] - 204.0).abs() < 4.0, "{roughness:?}");
    assert!(mirrored[0] > 200.0, "{mirrored:?}");
    assert!(mirrored[1] < 80.0, "{mirrored:?}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_mark_is_seen_on_what_it_was_left_on_where_that_went_and_never_on_what_is_beneath() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();

    fs::write(scratch.path("marked.rhai"), LEAVES_ONE_AND_GOES).expect("a script");

    let mut stage = opened(&gpu, &scratch, MARKED);

    stage.wait_for_what_is_coming();

    for _ in 0..10 {
        stage.advance(A_SIXTIETH);
    }

    stage.wait_for_what_is_coming();

    let left = seen(&mut stage, &gpu, &scratch);

    assert!(is_red_at(&left, [-2.0, 0.0]));
    assert!(is_red_at(&left, [-1.6, 0.0]));
    assert!(!is_red_at(&left, [-2.0, 0.4]));
    assert!(!is_red_at(&left, [-1.0, 0.0]));

    for _ in 0..30 {
        stage.advance(A_SIXTIETH);
    }

    let gone = seen(&mut stage, &gpu, &scratch);

    assert!(is_red_at(&gone, [2.0, 0.0]));
    assert!(is_red_at(&gone, [2.0, 0.4]));
    assert!(!is_red_at(&gone, [2.4, 0.0]));
    assert!(!is_red_at(&gone, [2.0, 1.0]));
    assert!(!is_red_at(&gone, [-2.0, 0.0]));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn is_here(stage: &Stage, name: &str) -> bool {
    Id::new(name).is_some_and(|id| stage.game.world.resource::<Known>().entity(&id).is_some())
}

fn stands(stage: &mut Stage, name: &str, at: DVec3) {
    let id = Id::new(name).expect("an id");
    let entity = stage
        .game
        .world
        .resource::<Known>()
        .entity(&id)
        .expect("it is known");

    stage
        .game
        .world
        .get_mut::<Place>(entity)
        .expect("a place")
        .at = at.to_array();
}

#[test]
fn a_decal_comes_and_goes_with_the_region_it_lies_in() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_models();

    fs::write(scratch.path("yard.toml"), YARD).expect("a region");

    let mut stage = opened(&gpu, &scratch, VISITED);

    assert!(until(&mut stage, |stage| is_here(stage, "yard/paint")));

    stage.wait_for_what_is_coming();

    assert!(is_red_at(&seen(&mut stage, &gpu, &scratch), [2.0, -1.0]));

    stands(&mut stage, "yard", DVec3::new(900.0, 0.0, 0.0));

    assert!(until(&mut stage, |stage| !is_here(stage, "yard/paint")));
    assert!(!is_red_at(&seen(&mut stage, &gpu, &scratch), [2.0, -1.0]));

    stands(&mut stage, "yard", DVec3::ZERO);

    assert!(until(&mut stage, |stage| is_here(stage, "yard/paint")));

    stage.wait_for_what_is_coming();

    assert!(is_red_at(&seen(&mut stage, &gpu, &scratch), [2.0, -1.0]));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
