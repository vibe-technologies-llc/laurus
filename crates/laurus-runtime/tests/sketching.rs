use std::{fs, path::Path, time::Duration};

use laurus_runtime::{
    Bound, Capture, Error, Event, Filming, Game, Gpu, Key, NetworkConditions, Press, Role, Size,
    Stage, captured, exported, network_played_over, scene_asked_for,
};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Drawn\"\nopens = \"first.toml\"\n";
const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.eyes]
view = {}

[entities.sketcher]
place.at = [0.0, 0.0, -4.0]
script.file = "sketcher.rhai"
"#;
const DRAWS: &str = "
fn begins() {
    draw_box(me, vec(2, 2, 2), vec(1, 0, 0), 60.0);
    draw_words(me, \"here\", vec(1, 0, 0), 60.0);
    watch(\"drawn\", 4, 60.0);
}

fn each_frame(seconds) {
    draw_line(vec(-2, 0, -4), vec(2, 0, -4), vec(1, 0, 0), 0);
}
";
const A_FRAME: Duration = Duration::from_millis(16);

fn written(scratch: &Scratch, project: &str) -> std::path::PathBuf {
    let folder = scratch.path("project");

    fs::create_dir_all(&folder).expect("a project folder");
    fs::create_dir_all(scratch.path("sources")).expect("a folder of sources");
    fs::write(folder.join("project.toml"), project).expect("a project");
    fs::write(folder.join("first.toml"), SCENE).expect("a scene");
    fs::write(folder.join("sketcher.rhai"), DRAWS).expect("a script");
    fs::write(scratch.path("program"), "a program").expect("a program");

    folder
}

fn asking_for_sketches() -> Game {
    let mut game = Game::default();

    game.shows_sketches(true);

    game
}

fn red_pixels(gpu: &Gpu, stage: &mut Stage, into: &Path) -> usize {
    let capture = Capture {
        view: None,
        size: Size {
            width: 160,
            height: 120,
        },
        frames: 1,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    let (_, pixels) = shown(into);

    pixels
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|pixel| pixel[0] > 100 && pixel[1] < 90)
        .count()
}

pub fn pressed(stage: &mut Stage, key: Key) {
    for press in [Press::Pressed, Press::Released] {
        stage
            .game
            .world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::Key { key, press });
        stage.advance(A_FRAME);
    }
}

#[test]
fn a_capture_holds_what_scripts_draw_only_where_that_was_asked_for() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = written(&scratch, PROJECT).join("first.toml");
    let into = scratch.path("drawn.png");

    let mut unasked =
        Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");
    let mut asked =
        Stage::open(&gpu, &scene, &scratch.folders(), asking_for_sketches()).expect("a stage");

    assert_eq!(red_pixels(&gpu, &mut unasked, &into), 0);
    assert!(red_pixels(&gpu, &mut asked, &into) > 200);
}

#[test]
fn the_key_shows_and_hides_what_scripts_draw_in_a_game_that_is_made() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = written(&scratch, PROJECT).join("first.toml");
    let into = scratch.path("drawn.png");

    let mut stage =
        Stage::open(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");

    pressed(&mut stage, Key::F7);

    assert!(stage.are_sketches_shown());
    assert!(red_pixels(&gpu, &mut stage, &into) > 50);

    stage.start_over(Game::default()).expect("it begins again");

    assert!(stage.are_sketches_shown());

    pressed(&mut stage, Key::F7);

    assert!(!stage.are_sketches_shown());
    assert_eq!(red_pixels(&gpu, &mut stage, &into), 0);
}

#[test]
fn an_exported_game_draws_nothing_whatever_is_asked_unless_its_project_says_so() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    for (project, draws) in [
        (PROJECT.to_owned(), false),
        (format!("{PROJECT}making_aids = true\n"), true),
    ] {
        let scratch = Scratch::with_a_scene();
        let folder = written(&scratch, &project);
        let export = scratch.path("export");
        let into = scratch.path("drawn.png");

        exported(
            &folder,
            &export,
            &scratch.folders(),
            &scratch.path("program"),
        )
        .expect("an export");

        let scene = scene_asked_for(&export.join("game.laurus")).expect("the scene it opens");
        let mut stage =
            Stage::open(&gpu, &scene, &scratch.folders(), asking_for_sketches()).expect("a stage");

        assert_eq!(stage.is_being_made(), draws);
        assert_eq!(stage.are_sketches_shown(), draws);
        assert_eq!(red_pixels(&gpu, &mut stage, &into) > 200, draws);

        let is_listed = stage
            .bindings()
            .iter()
            .any(|binding| binding.action == "show-what-scripts-draw");

        assert_eq!(is_listed, draws);

        stage.shows_sketches(false);
        pressed(&mut stage, Key::F7);

        assert_eq!(stage.are_sketches_shown(), draws);
    }
}

#[test]
fn a_scene_played_in_the_editor_keeps_showing_sketches_until_it_is_told_not_to() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = written(&scratch, PROJECT).join("first.toml");
    let into = scratch.path("drawn.png");

    let mut stage =
        Stage::open_to_edit(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");

    stage.shows_sketches(true);

    assert_eq!(red_pixels(&gpu, &mut stage, &into), 0);

    stage.play(Game::default()).expect("it is played");
    stage.advance(A_FRAME);
    stage.advance(A_FRAME);

    assert!(red_pixels(&gpu, &mut stage, &into) > 200);

    stage.stop();

    assert!(stage.are_sketches_shown());
    assert_eq!(red_pixels(&gpu, &mut stage, &into), 0);
}

#[test]
fn a_bad_network_is_only_for_a_game_that_is_made_whether_it_is_asked_for_or_remembered() {
    for (project, has_aids) in [
        (PROJECT.to_owned(), false),
        (format!("{PROJECT}making_aids = true\n"), true),
    ] {
        let scratch = Scratch::with_a_scene();
        let folders = scratch.folders();
        let folder = written(&scratch, &project);
        let export = scratch.path("export");
        let asked = Some(NetworkConditions::FAR);

        fs::create_dir_all(&folders.settings).expect("a folder of settings");
        fs::write(
            folders.settings.join("preferences.toml"),
            "laurus = \"preferences\"\nversion = 1\nnetwork = \"poor\"\n",
        )
        .expect("preferences");
        exported(&folder, &export, &folders, &scratch.path("program")).expect("an export");

        let made = folder.join("first.toml");
        let played = scene_asked_for(&export.join("game.laurus")).expect("the scene it opens");
        let joins = Role::Joins {
            at: ([127, 0, 0, 1], 7337).into(),
            expects: None,
        };
        let over = |scene: &Path, asked| network_played_over(joins, scene, asked, &folders);
        let hosted = network_played_over(Role::Hosts { port: 0 }, &made, None, &folders);

        assert_eq!(hosted.ok(), Some(NetworkConditions::NONE));

        assert_eq!(over(&made, asked).ok(), asked);
        assert_eq!(over(&made, None).ok(), Some(NetworkConditions::POOR));

        if has_aids {
            assert_eq!(over(&played, asked).ok(), asked);
            assert_eq!(over(&played, None).ok(), Some(NetworkConditions::POOR));
        } else {
            assert!(matches!(
                over(&played, asked),
                Err(Error::NotBeingMade { scene }) if scene == played
            ));
            assert_eq!(over(&played, None).ok(), Some(NetworkConditions::NONE));
        }
    }
}
