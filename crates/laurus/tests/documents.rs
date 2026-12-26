use std::{fs, process::Output};

use serde_json::Value;

use crate::scratch::{PROGRAM, Scratch};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Stall\"\nopens = \"first.toml\"\n";
const FIRST: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.chest]\nplace.at = [1.0, 0.0, 0.0]\nmodel.file = \"missing.glb\"\n";
const BARE: &str = "laurus = \"scene\"\nversion = 1\n";
const CAMP: &str = "laurus = \"pack\"\nversion = 1\nname = \"Camp\"\nrelease = \"1.0\"\n\n[mod]\ngame = \"Stall\"\n";
const MOVES_NOTHING: &str =
    "laurus = \"changes\"\nversion = 1\n\n[entities.barrel]\nplace.at = [2.0, 0.0, 0.0]\n";
const HEAD: &str = "laurus = \"words\"\nversion = 1\n";
const CASES: &str = "fn holds() {\n    print(\"here\");\n}\nfn fails() {\n    wait(0.5);\n    claim_equal(1, 2);\n}\n";

impl Scratch {
    fn a_stall(&self, files: &[(&str, &str)]) {
        for (file, text) in [("stall/project.toml", PROJECT), ("stall/first.toml", FIRST)]
            .iter()
            .chain(files)
        {
            let path = self.0.join(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }
    }

    fn asks(&self, args: &[&str]) -> Output {
        self.program(PROGRAM)
            .args(args)
            .env("WAYLAND_DISPLAY", "no-window")
            .env("VK_DRIVER_FILES", "/dev/null")
            .output()
            .expect("laurus")
    }
}

fn document(output: &Output) -> Value {
    let printed = String::from_utf8_lossy(&output.stdout);

    assert!(printed.starts_with("{\n  \"version\": 1,"), "{printed}");

    serde_json::from_str(&printed).expect("one document and nothing else")
}

fn prose(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn listed<'a>(document: &'a Value, list: &str) -> &'a [Value] {
    document[list].as_array().expect("a list")
}

fn text<'a>(value: &'a Value, field: &str) -> &'a str {
    value[field].as_str().expect("a word")
}

fn written(scratch: &Scratch, file: &str) -> Value {
    let text = fs::read_to_string(scratch.0.join(file)).expect("a document");

    serde_json::from_str(&text).expect("JSON")
}

#[test]
fn the_version_is_said_and_the_command_ends_well() {
    let scratch = Scratch::made();

    let said = scratch.asks(&["--version"]);

    assert!(said.status.success(), "{said:?}");
    assert_eq!(
        prose(&said),
        format!("laurus {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn a_check_lists_as_json_what_it_lists_in_prose_and_ends_as_it_would() {
    let scratch = Scratch::made();

    scratch.a_stall(&[("stall/spare.rhai", "fn nothing() {}")]);

    let plain = scratch.asks(&["check", "stall"]);
    let json = scratch.asks(&["check", "stall", "--json"]);
    let both = scratch.asks(&["check", "stall", "--json", "found.json"]);
    let document = document(&json);

    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(json.status.code(), Some(1));
    assert_eq!(both.status.code(), Some(1));
    assert_eq!(prose(&both), prose(&plain));
    assert_eq!(written(&scratch, "found.json"), document);
    assert_eq!(document["broken"], 1);

    let findings = listed(&document, "findings");
    let said: Vec<String> = findings
        .iter()
        .map(|finding| {
            let line = finding["line"]
                .as_u64()
                .map_or_else(String::new, |line| format!(":{line}"));
            let entity = finding["entity"]
                .as_str()
                .map_or_else(String::new, |entity| format!("{entity}: "));

            format!(
                "{}{line}: {entity}{}",
                text(finding, "file"),
                text(finding, "said")
            )
        })
        .collect();

    assert_eq!(said, prose(&plain).lines().collect::<Vec<_>>());
    assert_eq!(document["of"], said.len());

    let missing = findings
        .iter()
        .find(|finding| finding["kind"] == "no_such_file")
        .expect("the missing model");

    assert_eq!(missing["fails"], true);
    assert_eq!(missing["file"], "first.toml");
    assert_eq!(missing["missing"], "missing.glb");
    assert_eq!(missing["entity"], "chest");
    assert!(missing["line"].is_u64(), "{missing}");
    assert!(
        findings
            .iter()
            .any(|finding| finding["kind"] == "nothing_names_it" && finding["fails"] == false)
    );
}

#[test]
fn a_mod_checked_over_its_game_is_said_as_json() {
    let scratch = Scratch::made();

    scratch.a_stall(&[
        ("camp/pack.toml", CAMP),
        ("camp/first.changes.toml", MOVES_NOTHING),
    ]);

    let plain = scratch.asks(&["check", "camp", "--over", "stall"]);
    let json = scratch.asks(&["check", "camp", "--over", "stall", "--json"]);
    let document = document(&json);
    let findings = listed(&document, "findings");

    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(json.status.code(), Some(1));
    assert_eq!(document["broken"], findings.len());
    assert_eq!(
        findings
            .iter()
            .map(|finding| text(finding, "said"))
            .collect::<Vec<_>>(),
        prose(&plain).lines().collect::<Vec<_>>()
    );
    assert_eq!(findings[0]["kind"], "met");
    assert_eq!(findings[0]["met"], "not_there");
    assert_eq!(findings[0]["file"], "first.changes.toml");
    assert_eq!(findings[0]["fails"], true);
}

#[test]
fn several_mods_checked_over_a_game_are_said_as_json_for_each_kind() {
    let scratch = Scratch::made();
    let release_project = "laurus = \"project\"\nversion = 2\nname = \"Stall\"\nopens = \"first.toml\"\nrelease = \"1.2\"\ntakes_mods = true\n";
    let bright_changes =
        "laurus = \"changes\"\nversion = 1\n\n[entities.chest]\nplace.at = [2.0, 0.0, 0.0]\n";
    let dim_changes =
        "laurus = \"changes\"\nversion = 1\n\n[entities.chest]\nplace.at = [5.0, 0.0, 0.0]\n";

    scratch.a_stall(&[
        ("stall/project.toml", release_project),
        ("bright/pack.toml", &CAMP.replace("Camp", "Bright")),
        ("bright/first.changes.toml", bright_changes),
        ("dim/pack.toml", &CAMP.replace("Camp", "Dim")),
        ("dim/first.changes.toml", dim_changes),
        (
            "dark/pack.toml",
            &format!(
                "{}cannot_be_with = [\"Bright\"]\n",
                CAMP.replace("Camp", "Dark")
            ),
        ),
        (
            "needs-dim/pack.toml",
            &format!("{}needs = [\"Dim\"]\n", CAMP),
        ),
        ("other-game/pack.toml", &CAMP.replace("Stall", "Harbour")),
        (
            "other-release/pack.toml",
            &format!("{}from_release = \"2.0\"\nto_release = \"3.0\"\n", CAMP),
        ),
        ("broken/pack.toml", "laurus = \"pack\"\n[mod"),
    ]);

    assert!(
        scratch
            .asks(&["pack", "bright", "--out", "bright.laurus"])
            .status
            .success()
    );

    let clash = scratch.asks(&["check", "bright.laurus", "dim", "--over", "stall", "--json"]);
    let clash_doc = document(&clash);
    let clash_findings = listed(&clash_doc, "findings");

    assert!(clash.status.success(), "{clash:?}");
    assert_eq!(clash_doc["broken"], 0);
    assert_eq!(clash_doc["of"], 2);
    assert_eq!(clash_findings.len(), 1);
    assert_eq!(clash_findings[0]["kind"], "met");
    assert_eq!(clash_findings[0]["met"], "by_both");
    assert_eq!(clash_findings[0]["fails"], false);
    assert_eq!(clash_findings[0]["file"], "first.changes.toml");
    assert_eq!(clash_findings[0]["at"], "entities.chest.place.at");
    assert_eq!(clash_findings[0]["earlier"], "Bright");
    assert_eq!(clash_findings[0]["mod"], "Dim");
    assert!(text(&clash_findings[0], "said").contains("Dim wins"));

    let odds = scratch.asks(&[
        "check",
        "bright.laurus",
        "dark",
        "--over",
        "stall",
        "--json",
    ]);
    let odds_doc = document(&odds);
    let odds_findings = listed(&odds_doc, "findings");

    assert_eq!(odds.status.code(), Some(1));
    assert_eq!(odds_doc["broken"], 1);
    assert_eq!(odds_findings[0]["kind"], "cannot_be_with");
    assert_eq!(odds_findings[0]["fails"], true);
    assert_eq!(odds_findings[0]["mod"], "Dark");
    assert_eq!(odds_findings[0]["other"], "Bright");

    let lacks = scratch.asks(&["check", "needs-dim", "--over", "stall", "--json"]);
    let lacks_doc = document(&lacks);
    let lacks_findings = listed(&lacks_doc, "findings");

    assert_eq!(lacks.status.code(), Some(1));
    assert_eq!(lacks_doc["broken"], 1);
    assert_eq!(lacks_findings[0]["kind"], "lacks");
    assert_eq!(lacks_findings[0]["fails"], true);
    assert_eq!(lacks_findings[0]["mod"], "Camp");
    assert_eq!(lacks_findings[0]["needs"], "Dim");

    let met = scratch.asks(&["check", "needs-dim", "dim", "--over", "stall", "--json"]);
    let met_doc = document(&met);

    assert!(met.status.success(), "{met:?}");
    assert_eq!(met_doc["broken"], 0);
    assert!(listed(&met_doc, "findings").is_empty());

    let other_game = scratch.asks(&["check", "other-game", "--over", "stall", "--json"]);
    let other_game_doc = document(&other_game);
    let other_game_findings = listed(&other_game_doc, "findings");

    assert_eq!(other_game.status.code(), Some(1));
    assert_eq!(other_game_doc["broken"], 1);
    assert_eq!(other_game_findings[0]["kind"], "for_another_game");
    assert_eq!(other_game_findings[0]["fails"], true);
    assert_eq!(other_game_findings[0]["game"], "Harbour");
    assert_eq!(other_game_findings[0]["mod"], "Camp");

    let other_release = scratch.asks(&["check", "other-release", "--over", "stall", "--json"]);
    let other_release_doc = document(&other_release);
    let other_release_findings = listed(&other_release_doc, "findings");

    assert_eq!(other_release.status.code(), Some(1));
    assert_eq!(other_release_doc["broken"], 1);
    assert_eq!(other_release_findings[0]["kind"], "for_other_releases");
    assert_eq!(other_release_findings[0]["fails"], true);
    assert_eq!(other_release_findings[0]["lowest"], "2.0");
    assert_eq!(other_release_findings[0]["highest"], "3.0");
    assert_eq!(other_release_findings[0]["mod"], "Camp");

    let unread = scratch.asks(&["check", "broken", "--over", "stall", "--json"]);
    let unread_doc = document(&unread);
    let unread_findings = listed(&unread_doc, "findings");

    assert_eq!(unread.status.code(), Some(1));
    assert_eq!(unread_doc["broken"], 1);
    assert_eq!(unread_findings[0]["kind"], "unreadable");
    assert_eq!(unread_findings[0]["fails"], true);
    assert_eq!(unread_findings[0]["mod"], "broken");
}

#[test]
fn a_projects_tests_are_said_as_json_with_what_fell() {
    let scratch = Scratch::made();

    scratch.a_stall(&[
        ("stall/first.toml", BARE),
        ("stall/tests/cases.rhai", CASES),
    ]);

    let plain = scratch.asks(&["test", "stall"]);
    let json = scratch.asks(&["test", "stall", "--json"]);
    let both = scratch.asks(&["test", "stall", "--json", "tests.json"]);
    let document = document(&json);
    let tests = listed(&document, "tests");

    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(json.status.code(), Some(1));
    assert_eq!(prose(&both), prose(&plain));
    assert_eq!(written(&scratch, "tests.json"), document);
    assert_eq!(document["failed"], 1);
    assert_eq!(document["passed_over"], 0);
    assert_eq!(document["of"], 2);
    assert!(tests[0].get("passed_over").is_none());

    let heads: Vec<String> = prose(&plain)
        .lines()
        .filter(|line| !line.starts_with(' '))
        .map(str::to_owned)
        .collect();
    let said: Vec<String> = tests
        .iter()
        .map(|one| {
            let holds = if one["holds"] == true {
                "holds"
            } else {
                "fails"
            };

            format!(
                "{holds}  {}  {}  {:.1} s",
                text(one, "file"),
                text(one, "case"),
                one["seconds"].as_f64().expect("seconds")
            )
        })
        .collect();

    assert_eq!(said, heads);
    assert_eq!(tests[0]["printed"][0], "here");
    assert!(tests[0].get("fell").is_none());

    let fell = &tests[1]["fell"];

    assert_eq!(fell["kind"], "missed");
    assert_eq!(fell["claimed"], "another");
    assert_eq!(fell["found"], "1");
    assert_eq!(fell["wanted"], "2");
    assert_eq!(fell["file"], "tests/cases.rhai");
    assert_eq!(fell["line"], 6);
    assert!(
        fell["seconds"]
            .as_f64()
            .is_some_and(|seconds| (seconds - 0.5).abs() < 0.02)
    );
    assert!(prose(&plain).contains(text(fell, "said").lines().last().expect("a line")));
}

#[test]
fn a_cook_is_said_as_json_with_what_it_made_and_what_failed() {
    let scratch = Scratch::made();

    assert!(scratch.asks(&["new", "orchard"]).status.success());

    fs::write(scratch.0.join("orchard/models/broken.glb"), "no model").expect("a broken model");

    let beside = Scratch::made();

    assert!(beside.asks(&["new", "orchard"]).status.success());

    fs::write(beside.0.join("orchard/models/broken.glb"), "no model").expect("a broken model");

    let in_prose = beside.asks(&["cook", "orchard"]);
    let json = scratch.asks(&["cook", "orchard", "--json"]);
    let first = document(&json);
    let made = listed(&first, "files");
    let failures = listed(&first, "failures");

    assert_eq!(json.status.code(), Some(1));
    assert_eq!(first["made"], made.len());
    assert!(!made.is_empty());
    assert!(made.iter().all(|file| file["seconds"].is_f64()));
    assert_eq!(first["failed"], 1);
    assert_eq!(failures[0]["file"], "models/broken.glb");
    assert!(!listed(&failures[0], "causes").is_empty());
    assert!(String::from_utf8_lossy(&json.stderr).contains(text(&failures[0], "said")));
    assert!(listed(&first, "missing").is_empty());

    let mut said_made: Vec<String> = prose(&in_prose)
        .lines()
        .filter_map(|line| Some(line.split_once(" s  ")?.1.to_owned()))
        .collect();

    said_made.sort();

    assert_eq!(
        said_made,
        made.iter().map(|one| text(one, "file")).collect::<Vec<_>>()
    );
    assert!(String::from_utf8_lossy(&in_prose.stderr).contains(text(&failures[0], "said")));

    let plain = scratch.asks(&["cook", "orchard"]);
    let both = scratch.asks(&["cook", "orchard", "--json", "cooked.json"]);
    let again = written(&scratch, "cooked.json");

    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(both.status.code(), Some(1));
    assert!(
        prose(&plain).starts_with("0 made and "),
        "{}",
        prose(&plain)
    );
    assert!(prose(&both).starts_with("0 made and "), "{}", prose(&both));
    assert_eq!(again["there_before"], made.len());
    assert!(listed(&again, "files").is_empty());
}

#[test]
fn tables_of_words_are_said_as_json_a_finding_a_thing_that_is_lacking() {
    let scratch = Scratch::made();

    scratch.a_stall(&[
        (
            "stall/words/en.toml",
            &format!("{HEAD}leave = \"Leave\"\nhello = \"Hello, {{who}}!\"\n"),
        ),
        (
            "stall/words/pl.toml",
            &format!("{HEAD}hello = \"Witaj!\"\n"),
        ),
        (
            "stall/asks.rhai",
            "fn begins() { words_of(\"leave\"); words_of(\"hello\"); }\n",
        ),
    ]);

    let plain = scratch.asks(&["words", "stall"]);
    let json = scratch.asks(&["words", "stall", "--json"]);
    let both = scratch.asks(&["words", "stall", "--json", "words.json"]);
    let document = document(&json);
    let findings = listed(&document, "findings");

    assert_eq!(plain.status.code(), Some(1));
    assert_eq!(json.status.code(), Some(1));
    assert_eq!(prose(&both), prose(&plain));
    assert_eq!(written(&scratch, "words.json"), document);
    assert_eq!(document["lacking"], 2);
    assert_eq!(
        findings
            .iter()
            .map(|finding| format!("{}: {}", text(finding, "table"), text(finding, "said")))
            .collect::<Vec<_>>(),
        prose(&plain).lines().collect::<Vec<_>>()
    );
    assert_eq!(findings[0]["kind"], "leaves_out");
    assert_eq!(findings[0]["language"], "pl");
    assert_eq!(findings[0]["key"], "hello");
    assert_eq!(findings[0]["name"], "who");
    assert_eq!(findings[1]["kind"], "missing");
    assert_eq!(findings[1]["instead"], "en");
    assert!(listed(&document, "unasked").is_empty());
    assert!(listed(&document, "unlettered").is_empty());
}

#[test]
fn a_key_nothing_asks_for_and_a_letter_no_font_has_are_said_as_json_and_fail_nothing() {
    let scratch = Scratch::made();

    scratch.a_stall(&[
        (
            "stall/words/en.toml",
            &format!("{HEAD}leave = \"Leave\"\nodd = \"字\"\n"),
        ),
        ("stall/asks.rhai", "fn begins() { words_of(\"odd\"); }\n"),
    ]);

    let json = scratch.asks(&["words", "stall", "--json"]);
    let document = document(&json);
    let unasked = listed(&document, "unasked");
    let unlettered = listed(&document, "unlettered");

    assert_eq!(json.status.code(), Some(0));
    assert_eq!(document["lacking"], 0);
    assert!(listed(&document, "findings").is_empty());
    assert_eq!(unasked.len(), 1);
    assert_eq!(unasked[0]["kind"], "unasked");
    assert_eq!(unasked[0]["fails"], false);
    assert_eq!(unasked[0]["table"], "words/en.toml");
    assert_eq!(unasked[0]["key"], "leave");
    assert_eq!(unasked[0]["said"], "nothing asks for `leave`");
    assert_eq!(unlettered.len(), 1);
    assert_eq!(unlettered[0]["kind"], "unlettered");
    assert_eq!(unlettered[0]["fails"], false);
    assert_eq!(unlettered[0]["language"], "en");
    assert_eq!(unlettered[0]["script"], "Han");
    assert_eq!(unlettered[0]["letters"], serde_json::json!(["字"]));
    assert_eq!(unlettered[0]["more"], 0);
    assert_eq!(unlettered[0]["key"], "odd");
}
