use std::{
    fs, thread,
    time::{Duration, Instant},
};

use egui::{Key, Modifiers};
use laurus_runtime::Opened;
use laurus_scene::{Id, Place};

use super::{CameOfIt, Unkeyed, Went};
use crate::{
    bench::{Ask, Bench},
    dock::Pane,
    graphing::tests::Scratch,
    panels::tools,
    popup::tests::{BenchIn, Screen, a_bench},
    shortcuts::shortcuts,
};

const PROJECT: &str = "laurus = \"project\"\nversion = 2\nname = \"Keys\"\n";
const SCENE: &str =
    "laurus = \"scene\"\nversion = 1\n\n[entities.post]\nplace.at = [1.0, 0.0, 0.0]\n";
const LONGEST_WAITED: Duration = Duration::from_secs(10);

fn a_tool(name: &str, key: &str, takes: &str, body: &str) -> String {
    format!(
        "fn tool() {{\n    #{{ name: \"{name}\", key: \"{key}\", takes: [{takes}] }}\n}}\n\nfn runs(given) {{\n{body}\n}}\n"
    )
}

fn with_tools(named: &str) -> (Scratch, BenchIn) {
    let scratch = Scratch::new(named);
    let document = scratch.opened(SCENE);
    let folder = scratch.folder().join("tools");

    fs::create_dir_all(&folder).expect("a folder of tools");
    fs::write(scratch.folder().join("project.toml"), PROJECT).expect("a project");

    let raises = "set_parts(\"post\", #{ place: #{ at: vec(1, 5, 0) } });\nwarns(\"raised high\");";

    for (file, text) in [
        ("a.rhai", a_tool("Raise", "Ctrl+Alt+S", "", raises)),
        ("b.rhai", a_tool("Again", "Alt+Ctrl+s", "", "")),
        ("c.rhai", a_tool("Saves", "Ctrl+S", "", "")),
        ("d.rhai", a_tool("Bare", "R", "", "")),
        ("e.rhai", a_tool("Unread", "Ctrl+Banana", "", "")),
        (
            "f.rhai",
            a_tool("Asks", "F3", "#{ name: \"by\", kind: \"number\" }", ""),
        ),
    ] {
        fs::write(folder.join(file), text).expect("a tool");
    }

    let mut bench = a_bench(named);

    bench.document = Some(document);
    bench.project = Some(Opened::at(scratch.folder()).expect("a project"));

    let began = Instant::now();

    loop {
        bench.follows_the_tools();

        if !bench.tooling.is_awaited() {
            break;
        }

        assert!(began.elapsed() < LONGEST_WAITED, "the tools were not read");

        thread::sleep(Duration::from_millis(5));
    }

    (scratch, bench)
}

fn height(bench: &Bench) -> f64 {
    let document = bench.document.as_ref().expect("a document");
    let post = Id::new("post").expect("an id");

    document.scene().entities[&post]
        .part::<Place>()
        .expect("a place")
        .at[1]
}

#[test]
fn a_key_is_the_first_tools_and_every_key_not_given_says_why() {
    let (_scratch, bench) = with_tools("tool-keys-told");

    let given: Vec<(&str, Option<&str>)> = ["Raise", "Again", "Saves", "Bare", "Unread", "Asks"]
        .map(|name| (name, bench.tooling.key_text(name)))
        .into();
    let remarks: Vec<(&str, &Unkeyed)> = bench
        .tooling
        .key_remarks()
        .iter()
        .map(|remark| {
            (
                remark.said.split(':').next().unwrap_or_default(),
                &remark.why,
            )
        })
        .collect();

    assert_eq!(
        given,
        [
            ("Raise", Some("Ctrl+Alt+S")),
            ("Again", None),
            ("Saves", None),
            ("Bare", None),
            ("Unread", None),
            ("Asks", Some("F3")),
        ]
    );
    assert_eq!(
        remarks,
        [
            (
                "tools/b.rhai",
                &Unkeyed::UsedByAnother {
                    key: "Ctrl+Alt+S".to_owned(),
                    first: "tools/a.rhai".to_owned(),
                }
            ),
            (
                "tools/c.rhai",
                &Unkeyed::UsedByTheEditor {
                    key: "Ctrl+S".to_owned()
                }
            ),
            (
                "tools/d.rhai",
                &Unkeyed::NeedsModifier {
                    key: "R".to_owned()
                }
            ),
            (
                "tools/e.rhai",
                &Unkeyed::Unread {
                    key: "Ctrl+Banana".to_owned()
                }
            ),
        ]
    );
    assert_eq!(bench.tooling.each().count(), 6);

    let messages = bench.messages.among(0..bench.messages.count());
    let told = messages
        .iter()
        .filter(|message| message.said.starts_with("A tool's key is not used"))
        .count();

    assert_eq!(told, 4);
}

#[test]
fn a_tool_is_run_by_exactly_its_key_and_shows_what_it_warned_in_the_pane() {
    let (_scratch, mut bench) = with_tools("tool-keys-pressed");
    let mut screen = Screen::new();
    let control_and_alt = Modifiers::COMMAND.plus(Modifiers::ALT);

    screen.presses(control_and_alt, Key::S, |ui| {
        shortcuts(ui, &mut bench, true);
    });

    assert_eq!(height(&bench), 0.0);

    bench.asks.clear();
    screen.presses(Modifiers::COMMAND, Key::S, |ui| {
        shortcuts(ui, &mut bench, false);
    });

    assert_eq!(height(&bench), 0.0);
    assert!(matches!(bench.asks[..], [Ask::Save]));

    bench.asks.clear();
    screen.presses(control_and_alt, Key::S, |ui| {
        shortcuts(ui, &mut bench, false);
    });

    assert_eq!(height(&bench), 5.0);
    assert!(bench.asks.is_empty());
    assert_eq!(
        bench.tooling.went("Raise"),
        Some(&CameOfIt {
            went: Went::Changed { made: 0 },
            warnings: vec!["raised high".to_owned()],
        })
    );

    screen.presses(Modifiers::NONE, Key::F3, |ui| {
        shortcuts(ui, &mut bench, false);
    });

    assert!(matches!(bench.asks[..], [Ask::Show(Pane::Tools)]));
    assert_eq!(bench.tooling.went("Asks"), None);

    bench.tooling.shows("Raise");
    screen.settles(|ui| tools::show(ui, &mut bench));

    assert!(
        screen
            .labels()
            .iter()
            .any(|said| said.contains("raised high")),
        "{:?}",
        screen.labels()
    );
}
