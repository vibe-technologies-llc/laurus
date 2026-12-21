use std::{fs, time::Instant};

use laurus_runtime::{Game, Step};

use crate::{
    gpu_is_skipped,
    hosted::Compositor,
    presenting::{SETTLES_WITHIN, session_in},
    staging::Scratch,
};

const PROJECT: &str = r#"laurus = "project"
version = 1

name = "Waits"
opens = "scene.toml"
waiting = "waiting.toml"
"#;

const PANEL: &str = r#"laurus = "scene"
version = 1

[entities.opening]
panel = { stands = "bottom", wide = 600.0, within = 20.0, gap = 12.0, apart = 60.0 }

[entities.said]
parent = "opening"
panel = { rank = 1 }
words.says = "Opening"

[entities.how-far]
parent = "opening"
panel = { rank = 2, high = 16.0 }
bar = {}
follows.variable = "opened"
"#;

const FRAMES_PLAYED: usize = 5;
const MODELS_MORE: usize = 8;

struct Opened {
    shown: Vec<f32>,
    after: Vec<Option<f32>>,
}

fn opened_with(panel: &str) -> Option<Opened> {
    if gpu_is_skipped() {
        return None;
    }

    let compositor = Compositor::hosted("1")?;
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("project.toml"), PROJECT).expect("a project");
    fs::write(scratch.path("waiting.toml"), panel).expect("a panel");

    let model = fs::read_to_string(scratch.path("models/square.gltf")).expect("a model");
    let mut scene = fs::read_to_string(scratch.path("scene.toml")).expect("a scene");

    for more in 0..MODELS_MORE {
        fs::write(scratch.path(&format!("models/square-{more}.gltf")), &model).expect("a model");
        scene.push_str(&format!(
            "\n[entities.square-{more}]\nmodel.file = \"models/square-{more}.gltf\"\n"
        ));
    }

    fs::write(scratch.path("scene.toml"), scene).expect("a scene");

    let mut session = session_in(&compositor);

    session
        .play(&scratch.path("scene.toml"), None, scratch.folders(), || {
            Ok(Game::default())
        })
        .expect("a thread to open a scene on");

    let began = Instant::now();
    let mut shown = Vec::new();

    while !session.is_playing() {
        assert!(began.elapsed() < SETTLES_WITHIN, "shown {shown:?}");

        assert_ne!(session.frame().expect("a frame"), Step::Closed);

        shown.extend(session.opened_as_far_as());
    }

    let after = (0..FRAMES_PLAYED)
        .map(|_| {
            assert_ne!(session.frame().expect("a frame"), Step::Closed);

            session.opened_as_far_as()
        })
        .collect();

    assert_eq!(
        session.complaints().heard,
        0,
        "{:?}",
        session.complaints().kept
    );

    Some(Opened { shown, after })
}

#[test]
fn a_game_shows_its_own_panel_while_its_scene_opens_and_how_far_it_has_come() {
    let Some(Opened { shown, after }) = opened_with(PANEL) else {
        return;
    };

    assert!(!shown.is_empty());
    assert!(shown.is_sorted(), "{shown:?}");
    assert!(
        shown.iter().all(|share| (0.0..1.0).contains(share)),
        "{shown:?}"
    );
    assert!(after.iter().all(Option::is_none), "{after:?}");
}

#[test]
fn a_panel_that_makes_no_sense_leaves_the_engines_own_picture_and_the_scene_opens() {
    let Some(Opened { shown, after }) =
        opened_with("laurus = \"scene\"\nversion = 1\n[entities.opening\n")
    else {
        return;
    };

    assert!(shown.is_empty(), "{shown:?}");
    assert!(after.iter().all(Option::is_none), "{after:?}");
}
