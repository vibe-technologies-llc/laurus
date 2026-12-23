use std::{fs, time::Duration};

use laurus_asset::Block;
use laurus_runtime::{Game, Gpu, Lighting, Stage};
use laurus_scene::{Id, Known, Lamp};

use crate::{
    decals::{pixel_at, seen},
    gpu_is_skipped,
    staging::{Scratch, gpu},
};

const MIDDLE: [f64; 2] = [0.0, 0.0];
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const SHARE_THE_LUMINANCE_MAY_DIFFER_BY: f64 = 0.08;
const SHARE_THE_COLOUR_MAY_DIFFER_BY: f64 = 0.12;
const LUMINANCE_OF_BT709: [f64; 3] = [0.2126, 0.7152, 0.0722];
const WHITE: [f64; 3] = [1.0; 3];
const COOL: [f64; 3] = [0.5, 0.7, 1.0];
const ROSE: [f64; 3] = [1.0, 0.55, 0.65];
const BLACK: [f64; 3] = [0.0; 3];
const TURNS_RED: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 3 {
        me.lamp.tint = vec(1.0, 0.25, 0.25);
    }
}
"#;
const LED: &str = r#"
laurus = "scene"
version = 1

[entities.scripted]
lamp = { lumens = 500.0 }
script.file = "red.rhai"

[entities.led]
lamp = { lumens = 500.0 }

[entities.fades]
cutscene = { plays = true, lasts = 1.0 }

[entities.to-blue]
parent = "fades"
lane = { of = "led", sets = "lamp.tint", keys = "0 1 1 1\n0.5 0.25 0.25 1" }
"#;

fn lit_by_a_lamp(tint: [f64; 3]) -> String {
    let [red, green, blue] = tint;

    format!(
        r#"
laurus = "scene"
version = 1

[sky]
sun_height = -40.0

[entities.wall]
place.at = [0.0, 0.0, -0.1]
model.file = "models/grey.glb"

[entities.light]
place.at = [0.0, 0.0, 2.0]
lamp = {{ lumens = 35.0, kelvin = 6500.0, tint = [{red:?}, {green:?}, {blue:?}] }}

[entities.looking]
name = "looking"
place.at = [0.0, 0.0, 6.0]
view = {{ field = 22.0, stops = 0.0 }}
"#
    )
}

fn linear(signal: f64) -> f64 {
    let signal = signal / 255.0;

    if signal <= 0.040_45 {
        signal / 12.92
    } else {
        ((signal + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance_of(light: [f64; 3]) -> f64 {
    (0..3)
        .map(|part| light[part] * LUMINANCE_OF_BT709[part])
        .sum()
}

fn on_the_wall(gpu: &Gpu, lighting: Lighting, tint: [f64; 3]) -> [f64; 3] {
    let scratch = Scratch::with_a_scene();
    let grey = Block {
        size: [8.0, 8.0, 0.2],
        is_round: false,
        colour: [190; 3],
        top: None,
        glows: 0.0,
    };

    fs::write(scratch.path("models/grey.glb"), grey.as_glb()).expect("a model");
    fs::write(scratch.path("scene.toml"), lit_by_a_lamp(tint)).expect("a scene");

    let mut stage = Stage::open(
        gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    stage.lit_by(Some(lighting));
    stage.wait_for_what_is_coming();

    pixel_at(&seen(&mut stage, gpu, &scratch), MIDDLE).map(linear)
}

#[test]
fn a_tinted_lamp_lights_a_wall_as_brightly_as_an_untinted_one_and_in_its_colour() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        let white = on_the_wall(&gpu, lighting, WHITE);
        let black = on_the_wall(&gpu, lighting, BLACK);

        assert!(luminance_of(white) > 0.02, "{lighting:?} {white:?}");
        assert_eq!(black, [0.0; 3], "{lighting:?}");

        for tint in [COOL, ROSE] {
            let tinted = on_the_wall(&gpu, lighting, tint);
            let expected = luminance_of(white);
            let gelled = [0, 1, 2].map(|part| white[part] * tint[part]);

            let brought_back = expected / luminance_of(gelled);

            assert!(
                (luminance_of(tinted) - expected).abs()
                    <= expected * SHARE_THE_LUMINANCE_MAY_DIFFER_BY,
                "{lighting:?} {tint:?}: {tinted:?} against {white:?}"
            );

            for part in 0..3 {
                let wanted = gelled[part] * brought_back;

                assert!(
                    (tinted[part] - wanted).abs() <= wanted * SHARE_THE_COLOUR_MAY_DIFFER_BY,
                    "{lighting:?} {tint:?}: {tinted:?} against {gelled:?} by {brought_back}"
                );
            }
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn tint_of(stage: &Stage, name: &str) -> [f32; 3] {
    let world = &stage.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known");

    world.get::<Lamp>(entity).expect("a lamp").tint
}

fn goes_on(stage: &mut Stage, frames: usize) {
    for _ in 0..frames {
        stage.advance(A_SIXTIETH);
    }
}

#[test]
fn a_script_and_a_lane_tint_a_lamp_and_a_save_keeps_what_they_left() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = Scratch::with_a_scene();
    let slot = Id::new("tinted").expect("an id");

    fs::write(scratch.path("red.rhai"), TURNS_RED).expect("a script");
    fs::write(scratch.path("scene.toml"), LED).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    stage.wait_for_what_is_coming();

    let begun = [tint_of(&stage, "scripted"), tint_of(&stage, "led")];

    goes_on(&mut stage, 90);

    let turned = [tint_of(&stage, "scripted"), tint_of(&stage, "led")];

    stage.save(&slot, None).expect("it is being saved");
    goes_on(&mut stage, 5);
    stage.load(&slot, Game::default()).expect("it comes back");
    stage.wait_for_what_is_coming();

    let kept = [tint_of(&stage, "scripted"), tint_of(&stage, "led")];

    assert_eq!(begun, [[1.0; 3]; 2]);
    assert_eq!(turned, [[1.0, 0.25, 0.25], [0.25, 0.25, 1.0]]);
    assert_eq!(kept, turned);
}
