use std::{fs, path::Path, thread, time::Duration};

use egui::{Id, accesskit::Action, text_edit::TextEditState};
use laurus_platform::Key;

use super::{
    Driven,
    aloud::{labels, without_a_name},
};
use crate::{
    dock::Pane,
    panels::tests::{
        COUNTS_WHAT_IS_REACHED, PLAYS_WHAT_IS_SAVED, RUNS_ALL, RUNS_THE_CHOSEN, STOPS,
    },
};

const PROJECT: &str = r#"
laurus = "project"
version = 2
name = "Tested"
opens = "scene.toml"
flight = false
"#;
const FALLS: &str = "fn holds_it() { wait(0.1); }

fn falls_short() {
    wait(0.1);
    claim_equal(1 + 1, 3);
}
";
const WAITS: &str = "fn waits() { wait(600.0); }\n";
const LONGEST: Duration = Duration::from_secs(120);
const BETWEEN_FRAMES: Duration = Duration::from_millis(20);
const HERE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenes/parkour");

fn copies(from: &Path, into: &Path) {
    fs::create_dir_all(into).expect("a folder");

    for entry in fs::read_dir(from).expect("a folder") {
        let entry = entry.expect("an entry");
        let into = into.join(entry.file_name());

        if entry.file_type().expect("a kind").is_dir() {
            copies(&entry.path(), &into);
        } else {
            fs::copy(entry.path(), into).expect("a file");
        }
    }
}

impl Driven {
    fn with_tests(named: &str, test: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::create_dir_all(folder.join("tests")).expect("a folder");
            fs::write(folder.join("scene.toml"), super::SCENE).expect("a scene");
            fs::write(folder.join("project.toml"), PROJECT).expect("a project");
            fs::write(folder.join("tests/a.rhai"), test).expect("a test");
        })?;

        driven.brings_up(Pane::Tests);
        driven.waits_for_the_tests();

        Some(driven)
    }

    fn waits_for_the_tests(&mut self) {
        for _ in 0..LONGEST.as_millis() / BETWEEN_FRAMES.as_millis() {
            self.frame(&[]);

            if !self.editor.bench.testing.is_awaited() {
                self.frame(&[]);

                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("the tests never ended");
    }

    fn line_of_the_caret(&self) -> usize {
        let tab = self.editor.bench.scripts.front().expect("a script");
        let id = Id::unique("script").with(tab.serial);

        let letters = TextEditState::load(&self.editor.face.context, id)
            .and_then(|state| state.cursor.char_range())
            .expect("a caret")
            .primary
            .index
            .0;

        tab.text
            .chars()
            .take(letters)
            .filter(|letter| *letter == '\n')
            .count()
            + 1
    }

    fn is_told(&self, text: &str) -> bool {
        self.said().iter().any(|said| said.starts_with(text))
    }
}

#[test]
fn a_case_that_falls_says_why_and_a_click_opens_it_at_its_line() {
    let Some(mut driven) = Driven::with_tests("tests-fall", FALLS) else {
        return;
    };

    for said in ["tests/a.rhai", "holds_it", "falls_short", "not run"] {
        assert!(driven.is_told(said), "{said}: {:?}", driven.said());
    }

    driven.click_on(RUNS_ALL);
    driven.waits_for_the_tests();

    for said in [
        "holds 0.",
        "fails 0.",
        "found  2",
        "wanted 3",
        "1 of 2 hold",
    ] {
        assert!(driven.is_told(said), "{said}: {:?}", driven.said());
    }

    driven.click_on("found  2");
    driven.frame(&[]);
    driven.frame(&[]);

    let tab = driven.editor.bench.scripts.front().expect("a script");

    assert!(tab.path.ends_with("tests/a.rhai"));
    assert_eq!(driven.line_of_the_caret(), 5);
}

const DOES: &str = "fn begins() {\n    me.name = \"begun\";\n}\n\nfn never_called() {\n    me.name = \"unheard\";\n}\n";
const DOING: &str =
    "laurus = \"scene\"\nversion = 1\n\n[entities.one]\nscript.file = \"does.rhai\"\n";
const PASSES: &str = "fn passes() { wait(0.1); }\n";

#[test]
fn what_the_cases_did_not_reach_is_told_by_file_and_marked_until_the_script_is_changed() {
    let Some(mut driven) = Driven::with("tests-reach", |folder| {
        fs::create_dir_all(folder.join("tests")).expect("a folder");
        fs::write(folder.join("scene.toml"), DOING).expect("a scene");
        fs::write(folder.join("project.toml"), PROJECT).expect("a project");
        fs::write(folder.join("does.rhai"), DOES).expect("a script");
        fs::write(folder.join("tests/a.rhai"), PASSES).expect("a test");
    }) else {
        return;
    };

    driven.brings_up(Pane::Tests);
    driven.waits_for_the_tests();
    driven.click_on(COUNTS_WHAT_IS_REACHED);
    driven.click_on(RUNS_ALL);
    driven.waits_for_the_tests();

    for said in ["Scripts", "does.rhai", "50% reached"] {
        assert!(driven.is_told(said), "{said}: {:?}", driven.said());
    }

    driven.editor.opens_a_script("does.rhai").expect("a script");

    let bench = &driven.editor.bench;
    let tab = bench.scripts.front().expect("a script");

    let unreached = bench.testing.unreached(&tab.path, &tab.text);
    let once_changed = bench.testing.unreached(&tab.path, "fn begins() {}\n");

    assert_eq!(unreached.into_iter().collect::<Vec<_>>(), [6]);
    assert!(once_changed.is_empty());
}

#[test]
fn the_tests_are_run_and_opened_by_keys_and_all_in_the_pane_has_a_name() {
    let Some(mut driven) = Driven::with_tests("tests-by-keys", FALLS) else {
        return;
    };

    driven.asks_of("falls_short, not run", Action::Focus);

    assert_eq!(driven.stands_on(), "falls_short, not run, of tests/a.rhai");

    driven.asks_of(RUNS_THE_CHOSEN, Action::Click);
    driven.waits_for_the_tests();

    driven.asks_of("falls_short, fails", Action::Focus);

    assert!(driven.stands_on().starts_with("falls_short, fails"));
    assert!(driven.is_told("0 of 2 hold") || driven.is_told("fails"));

    driven.press(Key::ArrowUp);

    assert_eq!(driven.stands_on(), "holds_it, not run, of tests/a.rhai");

    driven.press(Key::Enter);
    driven.frame(&[]);

    driven.frame(&[]);

    assert_eq!(driven.line_of_the_caret(), 1);

    driven.brings_up(Pane::Tests);

    let told = driven.reads();

    assert!(without_a_name(&told).is_empty(), "{:?}", labels(&told));

    driven.stops_only_at_what_has_a_name("Tests");
}

#[test]
fn a_run_is_stopped_and_what_is_not_saved_is_said() {
    let Some(mut driven) = Driven::with_tests("tests-stop", WAITS) else {
        return;
    };

    assert!(!driven.is_told(PLAYS_WHAT_IS_SAVED));

    driven
        .editor
        .opens_a_script("tests/a.rhai")
        .expect("a test");
    driven
        .editor
        .bench
        .scripts
        .front_mut()
        .expect("a test")
        .text
        .push(' ');
    driven.brings_up(Pane::Tests);

    assert!(driven.is_told(PLAYS_WHAT_IS_SAVED), "{:?}", driven.said());

    driven.click_on(RUNS_ALL);

    assert!(driven.editor.bench.testing.is_running());

    driven.click_on(STOPS);

    assert!(!driven.editor.bench.testing.is_running());
    assert!(driven.is_told("not run"));
}

#[test]
fn the_tests_of_the_parkour_sample_are_listed_and_one_of_them_holds_in_the_pane() {
    let Some(mut driven) = Driven::with("tests-parkour", |folder| {
        copies(Path::new(HERE), &folder.join("parkour"));
        fs::write(folder.join("scene.toml"), super::SCENE).expect("a scene");
    }) else {
        return;
    };
    let course = driven.folder.join("parkour/course.toml");

    driven.opens(&course);
    driven.brings_up(Pane::Tests);
    driven.waits_for_the_tests();

    for said in [
        "tests/course.rhai",
        "the_clock_sets_off_at_the_gate",
        "the_first_gap_is_leapt",
        "0 of ",
    ] {
        assert!(driven.is_told(said), "{said}: {:?}", driven.said());
    }

    assert!(!driven.is_told("tests/helps"));

    driven.click_on("the_first_gap_is_leapt");
    driven.click_on(RUNS_THE_CHOSEN);
    driven.waits_for_the_tests();

    assert!(driven.is_told("holds "), "{:?}", driven.said());
    assert!(driven.is_told("1 of "), "{:?}", driven.said());
}

#[test]
fn a_test_is_offered_and_told_the_verbs_of_tests_and_a_game_script_is_not() {
    let Some(mut driven) = Driven::with_tests("tests-verbs", FALLS) else {
        return;
    };

    driven
        .editor
        .opens_a_script("tests/a.rhai")
        .expect("a test");
    driven.frame(&[]);

    let scripts = &driven.editor.bench.scripts;
    let of = |path: Option<&Path>| {
        scripts
            .scripting_for(path)
            .expect("scripting")
            .verbs_named("claim_near")
            .next()
            .is_some()
    };
    let test = scripts.front().map(|tab| tab.path.clone());

    assert!(of(test.as_deref()));
    assert!(!of(Some(&driven.folder.join("gate.rhai"))));
}
