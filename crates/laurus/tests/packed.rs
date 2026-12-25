use std::{
    env, fs, thread,
    time::{Duration, Instant},
};

use crate::{
    hosted::Compositor,
    scratch::{PROGRAM, Scratch},
};

const TIME_ALLOWED: Duration = Duration::from_secs(60);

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
        &["export", "orchard", "--out", "packed", "--anyway"],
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

#[test]
fn an_export_says_how_much_of_it_is_new_against_the_last_one() {
    let scratch = Scratch::made();
    let run = |args: &[&str]| {
        let output = scratch
            .program(PROGRAM)
            .args(args)
            .output()
            .expect("laurus");

        assert!(output.status.success(), "{output:?}");

        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let export = ["export", "orchard", "--out", "packed", "--anyway"];
    let said_of_the_last = |said: &str| {
        said.lines()
            .find(|line| line.contains("last export"))
            .map(str::to_owned)
    };

    run(&["new", "orchard"]);

    assert_eq!(said_of_the_last(&run(&export)), None);

    let again = said_of_the_last(&run(&export)).expect("a line");

    assert!(
        again.starts_with("0 bytes of game.laurus are new since the last export, in 0 of its "),
        "{again}"
    );

    let anew = said_of_the_last(&run(&[
        "export",
        "orchard",
        "--out",
        "packed",
        "--from-scratch",
        "--anyway",
    ]))
    .expect("a line");

    assert!(anew.ends_with(" MiB blocks"), "{anew}");

    fs::write(scratch.0.join("packed/game.laurus"), "junk").expect("a broken pack");

    assert_eq!(
        said_of_the_last(&run(&export)).as_deref(),
        Some("the last export's game.laurus could not be read, and this one is laid out anew")
    );
}

#[test]
fn a_game_built_by_dev_exports_only_anyway_and_nothing_is_written_until_then() {
    let scratch = Scratch::made();
    let run = |args: &[&str]| {
        scratch
            .program(PROGRAM)
            .args(args)
            .output()
            .expect("laurus")
    };

    assert!(run(&["new", "orchard"]).status.success());

    let refused = run(&["export", "orchard", "--out", "packed"]);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();

    assert!(!refused.status.success());
    assert!(said.contains("dev profile"), "{said}");
    assert!(!scratch.0.join("packed").exists());

    fs::write(scratch.0.join("orchard/turns.rhai"), "fn begins( {").expect("a script");

    let refused = run(&["export", "orchard", "--out", "packed"]);
    let told = String::from_utf8_lossy(&refused.stdout).into_owned();

    assert!(!refused.status.success());
    assert!(told.contains("turns.rhai"), "{told}");
    assert!(!scratch.0.join("packed").exists());

    assert!(
        run(&["export", "orchard", "--out", "packed", "--anyway"])
            .status
            .success()
    );
    assert!(scratch.0.join("packed/licences.txt").is_file());
}
