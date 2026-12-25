use std::{fs, process::Output};

use crate::scratch::{PROGRAM, Scratch};

const PROJECT: &str = "laurus = \"project\"\nversion = 2\nname = \"Gate\"\nopens = \"yard.toml\"\n";
const YARD: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.gate]\nplace.at = [0, 0, 0]\nscript.file = \"gate.rhai\"\n";
const GATE: &str = "fn told(what, about) {\n    if what == \"break\" { this_is_not_there(); }\n    me.place.bearing = 90.0;\n    save(\"open\");\n    record(\"opened\", 1);\n}\n";
const HOLDS: &str = "fn the_gate_opens() {\n    tell(find(\"gate\"), \"open\");\n    wait(0.5);\n    claim_near(find(\"gate\").place.bearing, 90.0, 0.01);\n    print(\"it is open\");\n}\n";
const FAILS: &str = "fn the_gate_shuts() {\n    wait(0.5);\n    claim_equal(find(\"gate\").place.bearing, 90);\n}\nfn the_gate_breaks() {\n    tell(find(\"gate\"), \"break\");\n    wait(0.5);\n}\n";

impl Scratch {
    fn with_a_gate() -> Self {
        let scratch = Self::made();

        fs::create_dir_all(scratch.0.join("game/tests")).expect("a folder");

        for (file, text) in [
            ("project.toml", PROJECT),
            ("yard.toml", YARD),
            ("gate.rhai", GATE),
            ("tests/opens.rhai", HOLDS),
        ] {
            fs::write(scratch.0.join("game").join(file), text).expect("a file");
        }

        scratch
    }

    fn tests(&self, args: &[&str]) -> Output {
        self.program(PROGRAM)
            .arg("test")
            .args(args)
            .env("WAYLAND_DISPLAY", "no-window")
            .env("VK_DRIVER_FILES", "/dev/null")
            .output()
            .expect("laurus")
    }
}

fn printed(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_projects_tests_are_told_a_line_a_case_and_fail_where_a_claim_does_not_hold() {
    let scratch = Scratch::with_a_gate();

    let held = scratch.tests(&["game"]);

    assert!(held.status.success(), "{held:?}");
    assert_eq!(
        printed(&held),
        [
            "holds  tests/opens.rhai  the_gate_opens  0.5 s",
            "    said it is open",
            "all 1 hold",
        ]
    );
    assert!(!scratch.0.join("data/laurus/saves").exists());
    assert!(!scratch.0.join("config").exists());

    fs::write(scratch.0.join("game/tests/shuts.rhai"), FAILS).expect("a test");

    let failed = scratch.tests(&["game"]);

    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stderr).contains("2 of 3 tests failed"));
    assert_eq!(
        printed(&failed),
        [
            "holds  tests/opens.rhai  the_gate_opens  0.5 s",
            "    said it is open",
            "fails  tests/shuts.rhai  the_gate_shuts  0.5 s",
            "    tests/shuts.rhai:3:5, 0.50 seconds in",
            "    claim_equal(find(\"gate\").place.bearing, 90);",
            "    found  0.0",
            "    wanted 90",
            "fails  tests/shuts.rhai  the_gate_breaks  0.0 s",
            "    gate.rhai:2:26, 0.02 seconds in",
            "    if what == \"break\" { this_is_not_there(); }",
            "    Function not found: this_is_not_there ()",
        ]
    );
    assert!(scratch.tests(&["game", "opens"]).status.success());
    assert!(!scratch.tests(&["game", "the_gate_breaks"]).status.success());
    assert!(!scratch.tests(&["game", "no-such-test"]).status.success());
}

#[test]
fn what_is_passed_over_is_counted_apart_and_fails_no_command() {
    let scratch = Scratch::with_a_gate();

    fs::write(
        scratch.0.join("game/tests/skips.rhai"),
        "fn skips() {\n    pass_over(\"no second card\");\n}\n",
    )
    .expect("a test");

    let held = scratch.tests(&["game"]);

    assert!(held.status.success(), "{held:?}");
    assert_eq!(
        printed(&held),
        [
            "holds  tests/opens.rhai  the_gate_opens  0.5 s",
            "    said it is open",
            "passed over  tests/skips.rhai  skips  0.0 s",
            "    no second card",
            "all 1 hold, 1 passed over",
        ]
    );
}
