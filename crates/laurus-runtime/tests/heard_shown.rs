use std::{fs, path::PathBuf};

use laurus_runtime::{Event, Game, Key, Press, Stage};

use crate::{
    gpu_is_skipped,
    sketching::pressed,
    staging::{Scratch, gpu},
};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Heard\"\nopens = \"first.toml\"\n";
const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.eyes]
view = {}

[entities.hums]
place.at = [0.0, 0.0, -4.0]
sound = {}
"#;

fn written(scratch: &Scratch) -> PathBuf {
    let folder = scratch.path("project");

    fs::create_dir_all(&folder).expect("a project folder");
    fs::write(folder.join("project.toml"), PROJECT).expect("a project");
    fs::write(folder.join("first.toml"), SCENE).expect("a scene");

    folder.join("first.toml")
}

fn pressed_with_shift(stage: &mut Stage) {
    let holds = |stage: &mut Stage, press| {
        stage
            .game
            .world
            .resource_mut::<laurus_runtime::Bound>()
            .0
            .hear(&Event::Key {
                key: Key::ShiftLeft,
                press,
            });
    };

    holds(stage, Press::Pressed);
    pressed(stage, Key::F7);
    holds(stage, Press::Released);
}

#[test]
fn the_key_shows_and_hides_what_is_heard_and_the_next_scene_keeps_it_shown() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = written(&scratch);

    let mut stage =
        Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");

    pressed_with_shift(&mut stage);

    assert!(stage.game.are_sounds_shown());
    assert!(!stage.are_sketches_shown());

    stage.start_over(Game::default()).expect("it begins again");

    assert!(stage.game.are_sounds_shown());

    pressed_with_shift(&mut stage);

    assert!(!stage.game.are_sounds_shown());
}
