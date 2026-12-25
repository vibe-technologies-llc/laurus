use std::{fs, path::Path, time::Duration};

use laurus_asset::{Pack, files};
use laurus_runtime::{Finding, Folders, Game, MANIFEST, Opened, Scenario, Uses, pack_made};
use laurus_scene::{Id, Known, Place};

use crate::staging::{Scratch, exported_past_what_is_broken};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 1\nname = \"Shop\"\nopens = \"scenes/first.toml\"\n";
const SCENE: &str = r#"laurus = "scene"
version = 1

[entities.found]
place = {}
script.file = "reads.rhai"

[entities.refused]
place = {}
"#;
const SAID_OF_THE_PACK: &str = "laurus = \"pack\"\nversion = 1\n\nname = \"Goods\"\nlicence = \"CC0-1.0\"\n\n[files.\"far.toml\"]\n";
const READS: &str = r#"fn begins() {
    let near = table_of("near.toml").n;
    let mid = table_of("mid.toml").n;
    let far = table_of("packs/goods/far.toml").n;

    me.place.at = vec(near, mid, far);

    let refused = 0;

    try { table_of("../project/mid.toml"); } catch { refused += 1; }
    try { table_of("/etc/hostname"); } catch { refused += 1; }
    try { table_of("gone.toml"); } catch { refused += 1; }

    let other = find("refused");

    other.place.at = vec(refused, 0, 0);
}
"#;

fn a_project(scratch: &Scratch, script: &str) -> Folders {
    let project = scratch.path("project");
    let folders = scratch.folders();

    for folder in ["project/scenes", "goods"] {
        fs::create_dir_all(scratch.path(folder)).expect("a folder");
    }

    for (file, text) in [
        ("project/project.toml", PROJECT),
        ("project/scenes/first.toml", SCENE),
        ("project/scenes/reads.rhai", script),
        ("project/scenes/near.toml", "n = 1\n"),
        ("project/near.toml", "n = 2\n"),
        ("project/mid.toml", "n = 3\n"),
        ("goods/far.toml", "n = 4\n"),
        ("goods/pack.toml", ""),
        ("program", "a program"),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    fs::write(scratch.path("goods").join(MANIFEST), SAID_OF_THE_PACK).expect("a manifest");

    let made = pack_made(&scratch.path("goods"), Some("goods"), None, &folders).expect("a pack");
    let mut opened = Opened::at(&project).expect("a project");

    let name = opened.brings_in_a_pack(&made.path).expect("the pack, kept");

    opened.uses_packs(vec![name]).expect("the pack, used");

    folders
}

fn stands_at(played: &Scenario, id: &str) -> [f64; 3] {
    let world = &played.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("there");

    world.get::<Place>(entity).expect("a place").at
}

fn played(scene: &Path, folders: &Folders) -> Scenario {
    let mut played = Scenario::open(scene, folders, Game::default()).expect("a session");

    played.advance(Duration::from_millis(17), &[]);
    played.what_went_wrong().expect("nothing went wrong");

    played
}

#[test]
fn a_table_is_found_beside_the_scene_then_in_the_project_then_in_a_pack_and_never_outside() {
    let scratch = Scratch::with_a_scene();
    let folders = a_project(&scratch, READS);

    let played = played(&scratch.path("project/scenes/first.toml"), &folders);

    assert_eq!(stands_at(&played, "found"), [1.0, 3.0, 4.0]);
    assert_eq!(stands_at(&played, "refused"), [3.0, 0.0, 0.0]);
}

#[test]
fn a_table_a_script_names_is_packed_and_read_from_the_pack_and_a_missing_one_is_said() {
    let scratch = Scratch::with_a_scene();
    let folders = a_project(&scratch, READS);
    let into = scratch.path("export");

    let made = exported_past_what_is_broken(
        &scratch.path("project"),
        &into,
        &folders,
        &scratch.path("program"),
    )
    .expect("an export");
    let game = into.join("game.laurus");
    let names: Vec<String> = Pack::opened(&game)
        .expect("the game")
        .names()
        .map(str::to_owned)
        .collect();

    for name in ["scenes/near.toml", "mid.toml", "packs/goods/far.toml"] {
        assert!(names.iter().any(|held| held == name), "{name}: {names:?}");
    }

    assert!(made.missing.contains("gone.toml"), "{:?}", made.missing);
    assert!(files::is_file(&game.join("mid.toml")));

    fs::remove_dir_all(scratch.path("project")).expect("the project, gone");

    let played = played(&game.join("scenes/first.toml"), &folders);

    assert_eq!(stands_at(&played, "found"), [1.0, 3.0, 4.0]);
}

#[test]
fn check_tells_a_table_a_script_reads_that_is_missing_or_cannot_be_taken_and_no_other() {
    let scratch = Scratch::with_a_scene();
    let script = "fn begins() {\n    table_of(\"fine.toml\");\n    table_of(\"broken.toml\");\n    table_of(\"dated.toml\");\n    table_of(\"gone.toml\");\n}\n";

    a_project(&scratch, script);

    for (file, text) in [
        ("fine.toml", "a = 1\n"),
        ("broken.toml", "a = = 1\n"),
        ("dated.toml", "when = 2025-01-01\n"),
    ] {
        fs::write(scratch.path("project/scenes").join(file), text).expect("a table");
    }

    let folders = scratch.folders();
    let uses = Uses::of(&scratch.path("project"), &folders).expect("looked through");

    let of_the_scenes: Vec<(String, String)> = uses
        .found
        .iter()
        .filter(|found| !matches!(found.is, Finding::NothingNamesIt))
        .map(|found| (found.at.file.clone(), found.is.to_string()))
        .collect();

    assert_eq!(of_the_scenes.len(), 3, "{of_the_scenes:#?}");
    assert!(
        of_the_scenes
            .iter()
            .any(|(file, said)| file == "scenes/broken.toml" && said.contains("not TOML")),
        "{of_the_scenes:#?}"
    );
    assert!(
        of_the_scenes
            .iter()
            .any(|(file, said)| file == "scenes/dated.toml" && said.contains("date")),
        "{of_the_scenes:#?}"
    );
    assert!(
        of_the_scenes
            .iter()
            .any(|(file, said)| file == "scenes/reads.rhai" && said.contains("gone.toml")),
        "{of_the_scenes:#?}"
    );
    assert!(
        uses.who_names(&["scenes/fine.toml"])
            .iter()
            .any(|namer| namer.at.file == "scenes/reads.rhai")
    );
}
