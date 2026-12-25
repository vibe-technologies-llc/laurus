use std::{fs, process::Output};

use crate::{
    scratch::{PROGRAM, Scratch},
    serving::{first_said_as_it_serves, first_said_as_it_serves_with},
};

const PROJECT: &str = "laurus = \"project\"\nversion = 2\nname = \"Stall\"\nopens = \"first.toml\"\nrelease = \"1.2\"\ntakes_mods = true\n";
const FIRST: &str =
    "laurus = \"scene\"\nversion = 1\n\n[entities.chest]\nplace.at = [1.0, 0.0, 0.0]\n";
const CAMP: &str = "laurus = \"pack\"\nversion = 1\nname = \"Camp\"\nrelease = \"1.0\"\n\n[mod]\ngame = \"Stall\"\nfrom_release = \"1.1\"\n";
const MOVES_THE_CHEST: &str =
    "laurus = \"changes\"\nversion = 1\n\n[entities.chest]\nplace.at = [2.0, 0.0, 0.0]\n";
const MOVES_NOTHING: &str =
    "laurus = \"changes\"\nversion = 1\n\n[entities.barrel]\nplace.at = [2.0, 0.0, 0.0]\n";

impl Scratch {
    fn runs(&self, args: &[&str]) -> Output {
        self.program(PROGRAM).args(args).output().expect("laurus")
    }

    fn holds(&self, files: &[(&str, &str)]) {
        for (file, text) in files {
            let path = self.0.join(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }
    }
}

#[test]
fn a_mod_is_made_of_a_folder_and_checked_over_the_game_it_is_for() {
    let scratch = Scratch::made();

    scratch.holds(&[
        ("stall/project.toml", PROJECT),
        ("stall/first.toml", FIRST),
        ("camp/pack.toml", CAMP),
        ("camp/first.changes.toml", MOVES_THE_CHEST),
    ]);

    let exported = scratch.runs(&["export", "stall", "--out", "game", "--anyway"]);
    let packed = scratch.runs(&["pack", "camp", "--out", "game/added/camp.laurus"]);

    assert!(exported.status.success(), "{exported:?}");
    assert!(packed.status.success(), "{packed:?}");
    assert!(scratch.0.join("game/added/camp.laurus").is_file());

    for game in ["game", "game/game.laurus", "stall"] {
        let checked = scratch.runs(&["check", "camp", "--over", game]);

        assert!(checked.status.success(), "{game}: {checked:?}");
    }

    scratch.holds(&[("camp/first.changes.toml", MOVES_NOTHING)]);

    let checked = scratch.runs(&["check", "camp", "--over", "game"]);
    let said = String::from_utf8_lossy(&checked.stdout).into_owned();

    assert!(!checked.status.success());
    assert!(said.contains("entities.barrel"), "{said}");

    scratch.holds(&[("camp/first.changes.toml", "laurus = \"changes\"")]);

    assert!(!scratch.runs(&["pack", "camp"]).status.success());

    scratch.holds(&[
        ("camp/first.changes.toml", MOVES_THE_CHEST),
        ("camp/pack.toml", &CAMP.replace("\"1.1\"", "\"soon\"")),
    ]);

    assert!(!scratch.runs(&["pack", "camp"]).status.success());
}

#[test]
fn an_exported_game_that_does_not_open_with_a_mod_opens_without_it_the_next_time() {
    let scratch = Scratch::made();
    let kept = "config/laurus/games/Stall/mods.toml";

    scratch.holds(&[
        ("stall/project.toml", PROJECT),
        ("stall/first.toml", FIRST),
        ("camp/pack.toml", CAMP),
        ("camp/first.toml", "laurus = \"scene\"\nversion = 1\n[entities"),
        (
            kept,
            "laurus = \"mods\"\nversion = 1\n\n[[mods]]\nname = \"Camp\"\nrelease = \"1.0\"\nis_on = true\n",
        ),
    ]);

    for args in [
        &["export", "stall", "--out", "game", "--anyway"][..],
        &["pack", "camp", "--out", "game/added/camp.laurus"],
    ] {
        assert!(scratch.runs(args).status.success(), "{args:?}");
    }

    let fails = first_said_as_it_serves(&scratch, "game/game.laurus");
    let after_it_failed = fs::read_to_string(scratch.0.join(kept)).expect("what is chosen");
    let opens = first_said_as_it_serves(&scratch, "game/game.laurus");
    let after_it_opened = fs::read_to_string(scratch.0.join(kept)).expect("what is chosen");

    assert_eq!(fails, "");
    assert!(after_it_failed.contains("is_trying = true"));
    assert!(opens.starts_with("serving "), "{opens}");
    assert!(after_it_opened.contains("has_failed = true"));
    assert!(!after_it_opened.contains("is_trying"));
}

#[test]
fn a_mod_is_tried_for_one_run_and_what_a_person_chose_stays_as_it_is() {
    let scratch = Scratch::made();
    let kept = "config/laurus/games/Stall/mods.toml";

    scratch.holds(&[
        ("stall/project.toml", PROJECT),
        ("stall/first.toml", FIRST),
        ("camp/pack.toml", CAMP),
        ("camp/first.changes.toml", MOVES_THE_CHEST),
        ("elsewhere/pack.toml", &CAMP.replace("Stall", "Harbour")),
        ("elsewhere/first.changes.toml", MOVES_THE_CHEST),
    ]);

    for args in [
        &["export", "stall", "--out", "game", "--anyway"][..],
        &["pack", "camp", "--out", "camp.laurus"],
        &["pack", "elsewhere", "--out", "elsewhere.laurus"],
    ] {
        assert!(scratch.runs(args).status.success(), "{args:?}");
    }

    let tried =
        first_said_as_it_serves_with(&scratch, &["game/game.laurus", "--mod", "camp.laurus"]);
    let refused = scratch.runs(&["serve", "game/game.laurus", "--mod", "elsewhere.laurus"]);
    let of_nothing = scratch.runs(&["serve", "game/game.laurus", "--mod", "missing.laurus"]);

    assert!(tried.starts_with("serving "), "{tried}");
    assert!(!refused.status.success());
    assert!(!of_nothing.status.success());
    assert!(!scratch.0.join(kept).exists());
    assert!(!scratch.0.join("game/added").join("camp.laurus").exists());
}
