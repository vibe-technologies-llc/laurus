use std::{fs, path::Path, time::Duration};

use laurus_asset::Block;
use laurus_runtime::{Game, Gpu, Lighting, Stage, exported};
use laurus_scene::{Id, Known, Lamp, Spot};

use crate::{
    decals::{pixel_at, seen, until},
    gpu_is_skipped,
    sprites::sized_picture_into,
    staging::{Scratch, gpu},
};

const MIDDLE: [f64; 2] = [0.0, 0.0];
const TO_THE_LEFT: [f64; 2] = [-1.0, 0.0];
const TO_THE_RIGHT: [f64; 2] = [1.0, 0.0];
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60);
const SHARE_THE_LIGHT_MAY_DIFFER_BY: f64 = 0.06;
const TIMES_THE_MEAN_AHEAD_OF_A_DIFFUSER: f64 = 4.0;
const WHITE: [u8; 4] = [255; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const EVERY_WAY_ALIKE: &str = "\
IESNA:LM-63-2002
[TEST] none
TILT=NONE
1 1000 1 2 1 1 2 0 0 0
1 1 100
0 180
0
80 80
";
const CHANGES_WHAT_IT_THROWS: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 3 {
        me.spot.picture = "right.png";
        me.lamp.profile = "alike.ies";
    }
}
"#;
const PROJECT: &str = r#"
laurus = "project"
version = 1
name = "Stencils"
opens = "scene.toml"
"#;
const LED: &str = r#"
laurus = "scene"
version = 1

[entities.scripted]
lamp = { lumens = 500.0 }
spot = {}
script.file = "changes.rhai"

[entities.led]
lamp = { lumens = 500.0 }
spot.picture = "left.png"

[entities.fades]
cutscene = { plays = true, lasts = 1.0 }

[entities.to-the-right]
parent = "fades"
lane = { of = "led", sets = "spot.picture", keys = "0 \"left.png\"\n0.5 \"right.png\"" }
"#;

fn lit_by(lumens: f64, says: &str, spot: &str, roll: f64) -> String {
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
place = {{ at = [0.0, 0.0, 2.0], roll = {roll:?} }}
lamp = {{ lumens = {lumens:?}, kelvin = 6500.0 {says} }}
{spot}

[entities.looking]
name = "looking"
place.at = [0.0, 0.0, 6.0]
view = {{ field = 60.0, stops = 0.0 }}
"#
    )
}

fn diffuser() -> String {
    let angles: Vec<String> = (0..=18).map(|step| (step * 5).to_string()).collect();
    let candela: Vec<String> = (0..=18)
        .map(|step| {
            format!(
                "{:.4}",
                1000.0 * f64::from(step * 5).to_radians().cos().max(0.0)
            )
        })
        .collect();

    format!(
        "IESNA:LM-63-1995\nTILT=NONE\n1 1000 1 19 1 1 2 0 0 0\n1 1 100\n{}\n0\n{}\n",
        angles.join(" "),
        candela.join("\n")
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

fn with_a_wall() -> Scratch {
    let scratch = Scratch::with_a_scene();
    let grey = Block {
        size: [12.0, 12.0, 0.2],
        is_round: false,
        colour: [190; 3],
        top: None,
        glows: 0.0,
    };

    fs::write(scratch.path("models/grey.glb"), grey.as_glb()).expect("a model");
    fs::write(scratch.path("alike.ies"), EVERY_WAY_ALIKE).expect("a profile");
    fs::write(scratch.path("diffuser.ies"), diffuser()).expect("a profile");
    half_lit(&scratch.path("left.png"), |across| across < 32);
    half_lit(&scratch.path("right.png"), |across| across >= 32);

    scratch
}

fn half_lit(path: &Path, is_clear: impl Fn(u32) -> bool) {
    sized_picture_into(
        path,
        [64, 64],
        |across, _| {
            if is_clear(across) { WHITE } else { BLACK }
        },
    );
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

fn on_the_wall(stage: &mut Stage, gpu: &Gpu, scratch: &Scratch, at: [f64; 2]) -> f64 {
    let [_, green, _] = pixel_at(&seen(stage, gpu, scratch), at);

    linear(green)
}

#[test]
fn a_profile_spreads_the_lumens_of_a_lamp_and_changes_not_how_much_light_there_is() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_a_wall();

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        let lit = |lumens: f64, says: &str| {
            let mut stage = opened(&gpu, &scratch, &lit_by(lumens, says, "", 0.0));

            stage.lit_by(Some(lighting));
            stage.wait_for_what_is_coming();

            assert!(stage.missing().is_empty(), "{:?}", stage.missing());

            on_the_wall(&mut stage, &gpu, &scratch, MIDDLE)
        };

        let bare = lit(35.0, "");
        let alike = lit(35.0, ", profile = \"alike.ies\"");
        let diffused = lit(
            35.0 / TIMES_THE_MEAN_AHEAD_OF_A_DIFFUSER,
            ", profile = \"diffuser.ies\"",
        );

        assert!(bare > 0.02, "{bare}");

        for (found, whose) in [(alike, "alike"), (diffused, "diffused")] {
            assert!(
                (found - bare).abs() <= bare * SHARE_THE_LIGHT_MAY_DIFFER_BY,
                "{whose} {found} against {bare} by {lighting:?}"
            );
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_stencil_falls_upright_on_a_wall_and_turns_with_the_roll_of_its_lamp() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_a_wall();
    let spot = |says: &str| format!("spot = {{ inner = 58.0, outer = 60.0 {says} }}");

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        let lit = |spot: &str, roll: f64| {
            let mut stage = opened(&gpu, &scratch, &lit_by(35.0, "", spot, roll));

            stage.lit_by(Some(lighting));
            stage.wait_for_what_is_coming();

            [TO_THE_LEFT, TO_THE_RIGHT].map(|at| on_the_wall(&mut stage, &gpu, &scratch, at))
        };

        let bare = lit(&spot(""), 0.0);
        let upright = lit(&spot(", picture = \"left.png\""), 0.0);
        let over = lit(&spot(", picture = \"left.png\""), 180.0);

        for (found, wanted) in [(upright, [bare[0], 0.0]), (over, [0.0, bare[1]])] {
            for (found, wanted) in found.into_iter().zip(wanted) {
                assert!(
                    (found - wanted).abs() <= bare[0] * SHARE_THE_LIGHT_MAY_DIFFER_BY,
                    "{upright:?} and {over:?} against {bare:?} by {lighting:?}"
                );
            }
        }
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn what_a_lamp_throws_is_followed_as_it_is_written_and_a_lamp_that_lacks_it_shines_as_without() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_a_wall();

    let spot = "spot = { inner = 58.0, outer = 60.0, picture = \"stencil.png\" }";
    let scene = lit_by(35.0, ", profile = \"measured.ies\"", spot, 0.0);
    let bare = lit_by(35.0, "", "spot = { inner = 58.0, outer = 60.0 }", 0.0);

    let mut stage = opened(&gpu, &scratch, &bare);

    let without = on_the_wall(&mut stage, &gpu, &scratch, TO_THE_LEFT);

    let mut stage = opened(&gpu, &scratch, &scene);
    let both = ["measured.ies", "stencil.png"].map(str::to_owned);

    assert!(stage.missing().iter().eq(&both), "{:?}", stage.missing());
    assert_eq!(
        on_the_wall(&mut stage, &gpu, &scratch, TO_THE_LEFT),
        without
    );

    fs::write(scratch.path("measured.ies"), EVERY_WAY_ALIKE).expect("a profile");
    half_lit(&scratch.path("stencil.png"), |across| across >= 32);

    assert!(until(&mut stage, |stage| stage.missing().is_empty()));

    stage.wait_for_what_is_coming();

    let [stencilled, passed] =
        [TO_THE_LEFT, TO_THE_RIGHT].map(|at| on_the_wall(&mut stage, &gpu, &scratch, at));

    half_lit(&scratch.path("stencil.png"), |across| across < 32);

    assert!(until(&mut stage, |stage| stage.is_bringing().is_some()));

    stage.wait_for_what_is_coming();

    let written_again = on_the_wall(&mut stage, &gpu, &scratch, TO_THE_LEFT);

    fs::write(
        scratch.path("measured.ies"),
        "TILT=NONE\n1 1 1 9999999 9999999",
    )
    .expect("a file");
    fs::write(scratch.path("stencil.png"), "no picture").expect("a file");

    assert!(until(&mut stage, |stage| stage.missing().len() == 2));

    let damaged = on_the_wall(&mut stage, &gpu, &scratch, TO_THE_LEFT);

    assert!(stencilled < without * 0.05, "{stencilled} {without}");
    assert!((passed - without).abs() < without * SHARE_THE_LIGHT_MAY_DIFFER_BY);
    assert!((written_again - without).abs() < without * SHARE_THE_LIGHT_MAY_DIFFER_BY);
    assert_eq!(damaged, without);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn thrown_by(stage: &Stage, name: &str) -> [String; 2] {
    let world = &stage.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known");

    [
        world.get::<Lamp>(entity).expect("a lamp").profile.clone(),
        world.get::<Spot>(entity).expect("a spot").picture.clone(),
    ]
}

#[test]
fn a_script_and_a_lane_change_what_a_lamp_throws_and_a_save_keeps_it() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_a_wall();
    let slot = Id::new("thrown").expect("an id");

    fs::write(scratch.path("changes.rhai"), CHANGES_WHAT_IT_THROWS).expect("a script");

    let mut stage = opened(&gpu, &scratch, LED);

    let begun = ["scripted", "led"].map(|name| thrown_by(&stage, name));

    for _ in 0..90 {
        stage.advance(A_SIXTIETH);
    }

    let changed = ["scripted", "led"].map(|name| thrown_by(&stage, name));

    stage.wait_for_what_is_coming();

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());

    stage.save(&slot, None).expect("it is being saved");

    for _ in 0..5 {
        stage.advance(A_SIXTIETH);
    }

    stage.load(&slot, Game::default()).expect("it comes back");
    stage.wait_for_what_is_coming();

    let kept = ["scripted", "led"].map(|name| thrown_by(&stage, name));

    assert_eq!(begun, [["", ""], ["", "left.png"]]);
    assert_eq!(changed, [["alike.ies", "right.png"], ["", "right.png"]]);
    assert_eq!(kept, changed);
}

#[test]
fn what_lamps_throw_is_carried_in_an_export() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let scratch = with_a_wall();
    let program = scratch.path("program");
    let project = scratch.path("project");
    let into = scratch.path("export");
    let carried_over = [
        ("models/grey.glb", "models/grey.glb"),
        ("diffuser.ies", "lamps/measured.ies"),
        ("left.png", "stencils/left.png"),
    ];

    for (from, to) in carried_over {
        let to = project.join(to);

        fs::create_dir_all(to.parent().expect("a folder")).expect("a folder");
        fs::copy(scratch.path(from), to).expect("a copy");
    }

    let lumens = 35.0 / TIMES_THE_MEAN_AHEAD_OF_A_DIFFUSER;
    let says = ", profile = \"lamps/measured.ies\"";
    let spot = "spot = { inner = 58.0, outer = 60.0, picture = \"stencils/left.png\" }";

    fs::write(project.join("project.toml"), PROJECT).expect("a project");
    fs::write(project.join("scene.toml"), lit_by(lumens, says, spot, 0.0)).expect("a scene");
    fs::write(&program, "a program").expect("a program");

    exported(&project, &into, &scratch.folders(), &program).expect("an export");

    let elsewhere = Scratch::with_a_scene();
    let carried = elsewhere.path("game.laurus");

    fs::copy(into.join("game.laurus"), &carried).expect("the pack, taken elsewhere");

    let mut stage = Stage::open(
        &gpu,
        &carried.join("scene.toml"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("the packed scene");

    let [left, right] =
        [TO_THE_LEFT, TO_THE_RIGHT].map(|at| on_the_wall(&mut stage, &gpu, &elsewhere, at));

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert!(left > 0.01 && right < left * 0.05, "{left} {right}");
}
