use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_asset::Plain;
use laurus_runtime::{Game, Stage, Validation, without_a_window};
use laurus_scene::{Id, Known, Place};
use laurus_script::Faults;

use crate::{gpu_is_skipped, staging::Scratch};

const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.one]
model.file = "models/figure.glb"
script.file = "asks.rhai"

[entities.other]
model.file = "models/rover.glb"
motion = { clip = "waves", clips_of = "models/figure.glb" }
"#;

const ASKS: &str = r#"
fn each_frame(seconds) {
    let lasts = lasts(me, "waves");
    let known = clips(me);
    let count = if known == () { 0 } else { known.len() };

    let told = if lasts == () { -1.0 } else { lasts };

    me.place = #{ at: vec(told, count, 0) };
}
"#;

fn waves(lasts: f64) -> String {
    format!(
        "laurus = \"clip\"\nversion = 1\nlasts = {lasts}\n\n\
         [joints.\"left arm\"]\nturn = \"0 0 0 0\\n0.5 0 0 80\"\n"
    )
}

fn answered(stage: &Stage) -> Option<[f64; 3]> {
    let world = &stage.game.world;
    let one = world.resource::<Known>().entity(&Id::new("one")?)?;

    Some(world.get::<Place>(one)?.at)
}

#[test]
fn a_clip_made_of_a_model_is_one_of_its_clips_and_is_followed_as_it_is_written() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let folder = scratch.path("models/figure.clips");

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");
    fs::write(scratch.path("asks.rhai"), ASKS).expect("a script");
    fs::write(folder.join("waves.toml"), waves(2.0)).expect("a clip");
    fs::write(folder.join("broken.toml"), "this is no clip").expect("a clip");

    for plain in [Plain::Figure, Plain::Rover] {
        fs::write(
            scratch.path(&format!("models/{}.glb", plain.name())),
            plain.as_glb(),
        )
        .expect("a model");
    }

    let gpu = without_a_window(Validation::Required)
        .expect("a device")
        .compiling_once_used();
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let mut until = |wanted: &dyn Fn([f64; 3]) -> bool| {
        let began = Instant::now();

        while !answered(&stage).is_some_and(wanted) && began.elapsed() < Duration::from_secs(20) {
            sleep(Duration::from_millis(20));
            stage.advance(Duration::from_millis(20));
        }

        let faults = &stage.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");

        answered(&stage).expect("it answers")
    };

    let [lasts, count, _] = until(&|[lasts, ..]| lasts == 2.0);

    assert_eq!(lasts, 2.0);

    fs::write(folder.join("waves.toml"), waves(3.25)).expect("a clip");

    assert_eq!(until(&|[lasts, ..]| lasts == 3.25), [3.25, count, 0.0]);

    fs::write(folder.join("nods.toml"), waves(1.0)).expect("a clip");

    let more = count + 1.0;

    assert_eq!(until(&|[_, count, _]| count == more), [3.25, more, 0.0]);

    fs::remove_file(folder.join("waves.toml")).expect("it goes");

    assert_eq!(until(&|[lasts, ..]| lasts == -1.0), [-1.0, count, 0.0]);

    let refused = stage
        .clips_of("models/figure.glb")
        .and_then(|clips| clips.written().get("broken"))
        .is_some_and(Result::is_err);

    assert!(refused);
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
