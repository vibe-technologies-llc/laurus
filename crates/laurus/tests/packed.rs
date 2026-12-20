use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use crate::hosted::Compositor;

const PROGRAM: &str = env!("CARGO_BIN_EXE_laurus");
const TIME_ALLOWED: Duration = Duration::from_secs(60);

struct Scratch(PathBuf);

impl Scratch {
    fn made() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);

        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "game-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn program(&self, path: impl AsRef<Path>) -> Command {
        let mut command = Command::new(path.as_ref());

        command
            .current_dir(&self.0)
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("PIPEWIRE_REMOTE", self.0.join("no-sound"))
            .env_remove("WAYLAND_SOCKET");

        command
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

#[test]
fn the_exported_program_presents_its_game_without_the_project_or_library() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let Some(compositor) = Compositor::hosted("1") else {
        return;
    };
    let address = compositor.connection().peer_addr().expect("the display");
    let scratch = Scratch::made();

    for args in [
        &["new", "orchard"][..],
        &["export", "orchard", "--out", "packed"],
    ] {
        assert!(
            scratch
                .program(PROGRAM)
                .args(args)
                .status()
                .expect("laurus")
                .success()
        );
    }

    fs::remove_dir_all(scratch.0.join("orchard")).expect("remove the source");
    fs::remove_dir_all(scratch.0.join("data")).expect("remove the library");

    let mut game = scratch
        .program(scratch.0.join("packed/orchard"))
        .env(
            "WAYLAND_DISPLAY",
            address.as_pathname().expect("the socket path"),
        )
        .args(["--frames", "5"])
        .spawn()
        .expect("the exported program");
    let began = Instant::now();

    loop {
        if let Some(status) = game.try_wait().expect("the game status") {
            assert!(status.success(), "{status}");

            break;
        }

        if began.elapsed() > TIME_ALLOWED {
            game.kill().ok();
            game.wait().ok();
            panic!("the exported game did not present five frames in time");
        }

        thread::sleep(Duration::from_millis(20));
    }

    let library = scratch.0.join("data/laurus/library");

    assert!(!library.join("models").exists());
    assert!(!library.join("textures").exists());
}

#[test]
fn bindings_include_actions_asked_for_by_the_scene_without_touching_saves() {
    let scratch = Scratch::made();

    for (name, text) in [
        (
            "project.toml",
            r#"laurus = "project"
version = 1
name = "Orchard"
opens = "start.toml"
[bindings.scripted]
pick = ["KeyP"]
"#,
        ),
        (
            "start.toml",
            r#"laurus = "scene"
version = 1
[entities.tree]
script = { file = "tree.rhai", key = "KeyJ" }
"#,
        ),
        (
            "tree.rhai",
            r#"use "keys.rhai";
let key = "KeyK";
fn begins() {
    remove_save("project");
    choose(key);
}
"#,
        ),
        ("keys.rhai", r#"fn choose(key) { asks("shake", key); }"#),
    ] {
        fs::write(scratch.0.join(name), text).expect("a source");
    }

    let bindings = scratch
        .program(PROGRAM)
        .arg("bindings")
        .output()
        .expect("laurus");

    assert!(bindings.status.success(), "{bindings:?}");

    let text = String::from_utf8(bindings.stdout).expect("bindings");

    assert!(text.contains(r#"pick = ["KeyP"]"#), "{text}");
    assert!(text.contains(r#"shake = ["KeyJ"]"#), "{text}");
    assert!(scratch.0.join("project.toml").is_file());
}

#[test]
fn a_project_is_cooked_once_and_what_fails_ends_the_command_with_an_error() {
    let scratch = Scratch::made();
    let said = |args: &[&str]| {
        let output = scratch
            .program(PROGRAM)
            .args(args)
            .output()
            .expect("laurus");

        (
            output.status.success(),
            String::from_utf8(output.stdout).expect("words"),
            String::from_utf8(output.stderr).expect("words"),
        )
    };

    assert!(said(&["new", "orchard"]).0);

    let (cooked, first, _) = said(&["cook", "orchard"]);
    let (cooked_again, second, _) = said(&["cook", "orchard"]);

    assert!(cooked && cooked_again);
    assert!(first.contains("made and 0 there before"), "{first}");
    assert!(second.starts_with("0 made and "), "{second}");

    fs::write(scratch.0.join("orchard/models/broken.glb"), "no model").expect("a broken model");

    let (cooked, third, wrong) = said(&["cook", "orchard"]);

    assert!(!cooked);
    assert!(third.starts_with("0 made and "), "{third}");
    assert!(
        wrong.contains("models/broken.glb could not be cooked"),
        "{wrong}"
    );

    let library = scratch.0.join("data/laurus/library/models");
    let models = || fs::read_dir(&library).expect("a shelf").count();
    let before = models();

    let (swept, kept, _) = said(&["sweep", "--remove", "--days", "1"]);

    assert!(swept && kept.contains("0 files removed"), "{kept}");
    assert_eq!(models(), before);
}
