use std::{fs, ops::Range, time::Duration};

use laurus_asset::Heights;
use laurus_runtime::{Capture, Filming, Game, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SAMPLES: u32 = 65;
const WIDE: usize = 128;
const HIGH: usize = 96;
const LOOKED_AT: Size = Size {
    width: WIDE as u32,
    height: HIGH as u32,
};

const SHORE: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[wind]
speed = 3.0

[entities.slope]
terrain = { heights = "slope.png", across = 64.0, rises = 16.0 }

[entities.red]
parent = "slope"
ground = { tint = [0.6, 0.3, 0.2] }

[entities.lake]
place = { at = [0.0, 8.0, 0.0] }
water = { wide = 64.0, long = 64.0, clear = 2.0 }

[entities.above]
name = "above"
place = { at = [0.0, 50.0, 0.0], pitch = -90.0 }
view = { field = 50.0 }

[entities.beneath]
name = "beneath"
place = { at = [-28.0, 4.0, 0.0], bearing = 270.0, pitch = -40.0 }
view = { field = 50.0 }
"#;

#[test]
fn water_stands_over_the_ground_below_it_and_closes_over_an_eye_within_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, |x, _| x as f32 / (SAMPLES - 1) as f32);

    fs::write(scratch.path("slope.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), SHORE).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let mut redder_than_blue_in = |view: &str, columns: Range<usize>| {
        let capture = Capture {
            view: Some(view),
            size: LOOKED_AT,
            frames: 16,
            filming: Filming::Settled,
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");

        let (_, pixels) = shown(&into);
        let of = |part: usize| {
            pixels
                .as_chunks::<3>()
                .0
                .iter()
                .enumerate()
                .filter(|(at, _)| columns.contains(&(at % WIDE)))
                .map(|(_, pixel)| f64::from(pixel[part]))
                .sum::<f64>()
        };

        of(0) / of(2)
    };

    let dry = redder_than_blue_in("above", WIDE * 3 / 4..WIDE - 8);
    let sunk = redder_than_blue_in("above", 8..WIDE / 4);
    let within = redder_than_blue_in("beneath", 0..WIDE);

    assert!(dry > 1.2, "{dry}");
    assert!(sunk < dry * 0.6, "{sunk} and {dry}");
    assert!(within < dry * 0.6, "{within}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const POND: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.slope]
terrain = { heights = "slope.png", across = 64.0, rises = 0.5 }

[entities.pond]
place = { at = [0.0, 3.0, 0.0] }
water = { wide = 64.0, long = 64.0 }

[entities.lifts]
parent = "pond"
place.at = [0.0, -1.5, 0.0]
solid.size = [64.0, 3.0, 64.0]
fluid = {}

[entities.drops]
place.at = [0.0, 5.0, 0.0]
solid.size = [1.2, 0.8, 1.2]
body.kilograms = 600.0

[entities.beside]
name = "beside"
place = { at = [0.0, 5.0, 8.0], pitch = -20.0 }
view = { field = 50.0 }
"#;

#[test]
fn what_falls_into_still_water_rings_it_and_the_water_is_drawn_as_before_once_it_lies_still() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0);

    fs::write(scratch.path("slope.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), POND).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let mut seen_after = |seconds: f64| {
        stage.play_for(Duration::from_secs_f64(seconds));

        let capture = Capture {
            view: Some("beside"),
            size: LOOKED_AT,
            frames: 32,
            filming: Filming::Settled,
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");
        shown(&into).1
    };

    let [before, rung, still] = [0.1, 1.6, 40.0].map(&mut seen_after);
    let apart = |one: &[u8], other: &[u8]| {
        one.iter()
            .zip(other)
            .map(|(one, other)| f64::from(one.abs_diff(*other)))
            .sum::<f64>()
            / one.len() as f64
    };

    let rings = apart(&before, &rung);
    let left = apart(&before, &still);

    assert!(rings > 0.3, "{rings}");
    assert!(left < 0.2 * rings, "{left} of {rings}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const TWO_ROOMS: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.slope]
terrain = { heights = "slope.png", across = 64.0, rises = 1.0 }
solid.shape = "mesh"

[entities.red]
parent = "slope"
ground = { tint = [0.6, 0.3, 0.2] }

[entities.wet]
place.at = [-6.0, 1.0, 0.0]
basin = { size = [10.0, 4.0, 10.0], holds = 200.0, clear = 1.0 }

[entities.dry]
place.at = [6.0, 1.0, 0.0]
basin = { size = [10.0, 4.0, 10.0], clear = 1.0 }

[entities.above]
name = "above"
place = { at = [0.0, 14.0, 0.0], pitch = -90.0 }
view = { field = 50.0 }

[entities.within]
name = "within"
place = { at = [-9.0, 1.0, 0.0], bearing = 90.0, pitch = -20.0 }
view = { field = 50.0 }
"#;

fn a_cave_below_the_sea(keeps_out: bool) -> String {
    format!(
        r#"
laurus = "scene"
version = 1

[sky]
sun_height = -30.0

[entities.slope]
terrain = {{ heights = "slope.png", across = 64.0, rises = 1.0 }}

[entities.red]
parent = "slope"
ground = {{ tint = [0.6, 0.3, 0.2] }}

[entities.sea]
place.at = [0.0, 6.0, 0.0]
water = {{ wide = 64.0, long = 64.0, clear = 1.0 }}

[entities.cave]
place.at = [0.0, 1.0, 0.0]
basin = {{ size = [16.0, 4.0, 16.0], keeps_out = {keeps_out} }}

[entities.lamp]
place.at = [0.0, 2.0, 0.0]
lamp.lumens = 4000.0

[entities.within]
name = "within"
place = {{ at = [-5.0, 1.8, 0.0], bearing = 90.0, pitch = -25.0 }}
view = {{ field = 50.0 }}
"#
    )
}

fn redder_than_blue_in(scene: &str, view: &str, columns: &Range<usize>) -> f64 {
    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0);

    fs::write(scratch.path("slope.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), scene).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let capture = Capture {
        view: Some(view),
        size: LOOKED_AT,
        frames: 32,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    captured(&gpu, &mut stage, &capture).expect("a capture");

    let (_, pixels) = shown(&into);
    let of = |part: usize| {
        pixels
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .filter(|(at, _)| columns.contains(&(at % WIDE)))
            .map(|(_, pixel)| f64::from(pixel[part]))
            .sum::<f64>()
    };

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);

    of(0) / of(2)
}

#[test]
fn a_room_shows_the_water_it_holds_and_an_eye_in_it_is_under_water_before_a_step_is_taken() {
    if gpu_is_skipped() {
        return;
    }

    let wet = redder_than_blue_in(TWO_ROOMS, "above", &(20..50));
    let dry = redder_than_blue_in(TWO_ROOMS, "above", &(78..108));
    let within = redder_than_blue_in(TWO_ROOMS, "within", &(0..WIDE));

    assert!(dry > 1.2, "{dry}");
    assert!(wet < dry * 0.6, "{wet} and {dry}");
    assert!(within < dry * 0.6, "{within} and {dry}");
}

#[test]
fn an_eye_in_a_cave_that_keeps_the_sea_out_is_in_the_air() {
    if gpu_is_skipped() {
        return;
    }

    let [dry, wet] = [true, false].map(|keeps_out| {
        redder_than_blue_in(&a_cave_below_the_sea(keeps_out), "within", &(0..WIDE))
    });

    assert!(dry > 1.2, "{dry}");
    assert!(wet < dry * 0.6, "{wet} and {dry}");
}
