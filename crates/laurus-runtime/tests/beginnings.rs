use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use laurus_runtime::{Came, Game, Opened, Rehearsal, Rehearsed, Result, Scenario, Template, Uses};
use laurus_script::Faults;
use toml::{Table, Value};

use crate::{beginnings::spins::Spinning, staging::Scratch};

#[path = "../beginnings/plugin/program/src/spins.rs"]
mod spins;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FRAMES_PLAYED: usize = 3 * 60;
const WITH_TESTS: [Template; 3] = [Template::Flat, Template::Several, Template::Plugin];

fn with_no_plugin() -> Result<Game> {
    Ok(Game::default())
}

fn with_the_plugin() -> Result<Game> {
    Game::with(&[&Spinning])
}

fn made_for(template: Template) -> fn() -> Result<Game> {
    match template {
        Template::Plugin => with_the_plugin,
        Template::Empty | Template::Walk | Template::Flat | Template::Several => with_no_plugin,
    }
}

fn begun(scratch: &Scratch, template: Template) -> Opened {
    Opened::begun(&scratch.path(template.name()), "Begun", template).expect("a project")
}

fn rehearsed(scratch: &Scratch, opened: Opened, makes: fn() -> Result<Game>) -> Vec<Rehearsed> {
    Rehearsal::of(opened, &scratch.folders(), makes)
        .expect("a rehearsal")
        .plays(None, |_| {})
        .expect("the tests are played")
}

fn not_held(rehearsed: &[Rehearsed]) -> Vec<&Rehearsed> {
    rehearsed
        .iter()
        .filter(|one| !matches!(one.came, Came::Held))
        .collect()
}

#[test]
fn a_beginning_with_tests_is_made_by_its_name_and_a_check_of_it_finds_nothing() {
    let scratch = Scratch::with_a_scene();

    for template in WITH_TESTS {
        let named = Template::named(template.name()).expect("a name that is known");
        let opened = begun(&scratch, named);

        let uses = Uses::of(&opened.folder, &scratch.folders()).expect("a check");

        assert!(uses.found.is_empty(), "{template:?}: {:?}", uses.found);
    }
}

#[test]
fn every_beginning_plays_for_some_seconds_with_no_window_and_no_script_faults() {
    let scratch = Scratch::with_a_scene();

    for template in Template::ALL {
        let opened = begun(&scratch, template);
        let scene = opened.first_scene().expect("a scene");
        let game = made_for(template)().expect("a game");

        let mut scenario = Scenario::open(&scene, &scratch.folders(), game).expect("it plays");

        for _ in 0..FRAMES_PLAYED {
            scenario.advance(A_SIXTIETH, &[]);
        }

        let faults = &scenario.game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{template:?}: {faults:?}");
    }
}

#[test]
fn the_tests_a_beginning_is_made_with_hold() {
    let scratch = Scratch::with_a_scene();

    for template in WITH_TESTS {
        let opened = begun(&scratch, template);

        let played = rehearsed(&scratch, opened, made_for(template));

        assert!(!played.is_empty(), "{template:?}");
        assert!(not_held(&played).is_empty(), "{template:?}: {played:#?}");
    }
}

#[test]
fn the_tests_of_the_plugin_beginning_are_passed_over_by_a_laurus_without_its_plugin() {
    let scratch = Scratch::with_a_scene();
    let opened = begun(&scratch, Template::Plugin);

    let played = rehearsed(&scratch, opened, with_no_plugin);

    assert!(!played.is_empty());
    assert!(
        played
            .iter()
            .all(|one| matches!(one.came, Came::PassedOver(_))),
        "{played:#?}"
    );
}

#[test]
fn the_systems_of_the_plugin_beginning_have_one_order_among_the_engines() {
    let mut game = with_the_plugin().expect("a game");

    assert!(game.has_one_order().is_ok());
}

fn manifest(path: &Path) -> Table {
    fs::read_to_string(path)
        .expect("a manifest")
        .parse()
        .expect("TOML")
}

fn the_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_package_of_the_plugin_beginning_is_built_as_the_engine_is() {
    let engine = manifest(&the_workspace().join("Cargo.toml"));
    let scratch = Scratch::with_a_scene();
    let opened = begun(&scratch, Template::Plugin);

    let package = manifest(&opened.folder.join("program/Cargo.toml"));
    let logged = |version: &Value| version.get("version").cloned();

    assert_eq!(package["profile"]["release"], engine["profile"]["release"]);
    assert_eq!(
        logged(&package["dependencies"]["tracing-subscriber"]),
        logged(&engine["workspace"]["dependencies"]["tracing-subscriber"])
    );
}

#[test]
#[ignore = "it builds the engine anew for the package"]
fn the_program_of_the_plugin_beginning_is_built_and_plays_its_tests() {
    let scratch = Scratch::with_a_scene();
    let opened = begun(&scratch, Template::Plugin);
    let program = opened.folder.join("program");
    let built_in = Path::new(env!("CARGO_TARGET_TMPDIR")).join("the-plugin-beginning");

    symlink(the_workspace(), program.join("engine")).expect("the engine is linked");
    fs::copy(
        the_workspace().join("Cargo.lock"),
        program.join("Cargo.lock"),
    )
    .expect("the versions are taken");

    let status = Command::new(env!("CARGO"))
        .args(["run", "--offline", "--", "test", ".."])
        .current_dir(&program)
        .env("CARGO_TARGET_DIR", built_in)
        .status()
        .expect("cargo runs");

    assert!(status.success());
}
