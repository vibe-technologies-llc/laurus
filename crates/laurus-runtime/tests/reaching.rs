use std::{collections::BTreeSet, fs};

use laurus_runtime::{Game, Opened, ReachedByTests, ReachedFile, Rehearsal, TestsChosen};

use crate::staging::Scratch;

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Reached\"\nopens = \"yard.toml\"\n";

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.one]
script.file = "scripts/does.rhai"
"#;

const DOES: &str = r#"use "scripts/helps.rhai";

fn begins() {
    let high = 3;
    if high > 5 {
        me.name = "never";
    } else {
        me.name = helped();
    }
}

fn never_called() {
    me.name = "unheard";
}
"#;

const HELPS: &str = "fn helped() {\n    \"helped\"\n}\n\nfn unhelpful() {\n    1\n}\n";
const UNLOADED: &str = "fn begins() {\n    print(1);\n}\n";
const CASE: &str = "fn it_begins() {\n    wait(0.1);\n    claim(true);\n}\n";

fn played(counting: bool) -> Option<ReachedByTests> {
    let project = Scratch::with_a_scene();

    for (file, text) in [
        ("project.toml", PROJECT),
        ("yard.toml", YARD),
        ("scripts/does.rhai", DOES),
        ("scripts/helps.rhai", HELPS),
        ("scripts/unloaded.rhai", UNLOADED),
        ("tests/case.rhai", CASE),
    ] {
        let path = project.path(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    let opened = Opened::at(&project.path("")).expect("a project");
    let mut rehearsal =
        Rehearsal::of(opened, &project.folders(), || Ok(Game::default())).expect("a rehearsal");

    if counting {
        rehearsal = rehearsal.counting_what_is_reached();
    }

    let all = rehearsal
        .plays_chosen(&TestsChosen::All, &laurus_runtime::Stops::default(), |_| {})
        .expect("cases");

    assert!(all.iter().all(|case| case.came.fell().is_none()), "{all:?}");

    rehearsal.reached()
}

fn of<'a>(reached: &'a ReachedByTests, file: &str) -> &'a ReachedFile {
    reached
        .files
        .iter()
        .find(|known| known.file == file)
        .expect("the file is told of")
}

fn lines(all: &[usize]) -> BTreeSet<usize> {
    all.iter().copied().collect()
}

#[test]
fn what_no_case_ran_is_told_by_line_and_by_file() {
    let reached = played(true).expect("it was counted");

    let does = of(&reached, "scripts/does.rhai");
    let helps = of(&reached, "scripts/helps.rhai");
    let unloaded = of(&reached, "scripts/unloaded.rhai");

    assert_eq!(does.may_run, lines(&[4, 5, 6, 8, 13]));
    assert_eq!(does.not_reached().collect::<Vec<_>>(), [6, 13]);
    assert_eq!(helps.not_reached().collect::<Vec<_>>(), [6]);
    assert!(does.is_loaded && helps.is_loaded && !unloaded.is_loaded);
    assert!(unloaded.reached.is_empty());
    assert_eq!(unloaded.may_run, lines(&[2]));
    assert!(
        reached
            .files
            .iter()
            .all(|file| !file.file.starts_with("tests/"))
    );

    let said = reached.to_string();

    assert!(said.contains("scripts/does.rhai  not 6, 13"), "{said}");
    assert!(
        said.contains("scripts/unloaded.rhai  no case loaded it"),
        "{said}"
    );
}

#[test]
fn nothing_is_counted_unless_it_is_asked_for() {
    assert!(played(false).is_none());
}
