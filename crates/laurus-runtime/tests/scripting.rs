use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

use laurus_runtime::{Game, Kept, Stage, Validation, Wish, without_a_window};
use laurus_scene::{Id, Known, Place};

use crate::{gpu_is_skipped, staging::Scratch};

const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.cart]
script = { file = "scripts/cart.rhai", speed = 3.0 }

[entities.ghost]
script.file = "scripts/nowhere.rhai"

[entities.thief]
script.file = "../scene.toml"
"#;

const GOES: &str =
    "let speed = 1.0; fn each_frame(seconds) { me.place = #{ at: vec(speed, 0, 0) }; }";

fn cart(stage: &Stage) -> Option<f64> {
    let world = &stage.game.world;
    let cart = world.resource::<Known>().entity(&Id::new("cart")?)?;

    Some(world.get::<Place>(cart)?.at[0])
}

#[test]
fn a_script_beside_its_scene_is_run_and_taken_up_again_when_it_is_written_to() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let script = scratch.path("scripts/cart.rhai");

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");
    fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");
    fs::write(&script, GOES).expect("a script");

    let gpu = without_a_window(Validation::of_this_build()).expect("a device");
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    assert_eq!(cart(&stage), Some(3.0));

    let mut until = |wanted: f64| {
        let began = Instant::now();

        while cart(&stage) != Some(wanted) && began.elapsed() < Duration::from_secs(10) {
            sleep(Duration::from_millis(20));
            stage.advance(Duration::from_millis(20));
        }

        cart(&stage)
    };

    fs::write(&script, "this is no script").expect("a script");
    sleep(Duration::from_millis(700));
    fs::write(&script, GOES.replace("vec(speed", "vec(speed * 2.0")).expect("a script");

    assert_eq!(until(6.0), Some(6.0));
}

const FIRST: &str = r#"
laurus = "scene"
version = 1

[entities.cart]
script.file = "scripts/first.rhai"
"#;

const FIRST_GOES: &str = r#"
fn each_frame(seconds) {
    me.place = #{ at: vec(seconds_since_the_start(), 0, 0) };

    if seconds_since_the_start() > 0.5 {
        keep("crowns", 3);
        start_over();
    }
}
"#;

#[test]
fn a_scene_started_over_is_as_it_began_and_so_is_what_was_kept() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::create_dir_all(scratch.path("scripts")).expect("a folder");
    fs::write(scratch.path("scene.toml"), FIRST).expect("a scene");
    fs::write(scratch.path("scripts/first.rhai"), FIRST_GOES).expect("a script");

    let gpu = without_a_window(Validation::of_this_build()).expect("a device");
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_millis(600));

    let gone = cart(&stage).expect("a cart");

    assert!(gone > 0.5, "{gone}");
    assert_eq!(stage.take_wish(), Some(Wish::StartOver));

    stage.start_over(Game::default()).expect("it starts over");

    assert_eq!(cart(&stage), Some(0.0));
    assert_eq!(*stage.game.world.resource::<Kept>(), Kept::default());
    assert_eq!(stage.take_wish(), None);
}
