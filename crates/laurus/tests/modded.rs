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

#[test]
fn a_mod_is_begun_by_the_command_and_passes_a_check_over_its_game() {
    let scratch = Scratch::made();

    scratch.holds(&[
        ("stall/project.toml", PROJECT),
        ("stall/first.toml", FIRST),
        (
            "plain/project.toml",
            &PROJECT.replace("takes_mods = true", "takes_mods = false"),
        ),
        ("plain/first.toml", FIRST),
        ("full/notes.txt", "already here"),
    ]);

    assert!(
        scratch
            .runs(&["export", "stall", "--out", "game", "--anyway"])
            .status
            .success()
    );

    let over_export = scratch.runs(&["new", "camp", "--mod-of", "game"]);
    let over_project = scratch.runs(&["new", "hearth", "--mod-of", "stall"]);

    assert!(over_export.status.success(), "{over_export:?}");
    assert!(over_project.status.success(), "{over_project:?}");
    assert!(scratch.0.join("camp/pack.toml").is_file());
    assert!(scratch.0.join("hearth/pack.toml").is_file());

    for (folder, game) in [
        ("camp", "game"),
        ("camp", "stall"),
        ("hearth", "game"),
        ("hearth", "stall"),
    ] {
        let checked = scratch.runs(&["check", folder, "--over", game]);

        assert!(
            checked.status.success(),
            "{folder} over {game}: {checked:?}"
        );
    }

    let refused_game = scratch.runs(&["new", "nope", "--mod-of", "plain"]);
    let refused_full = scratch.runs(&["new", "full", "--mod-of", "game"]);
    let refused_again = scratch.runs(&["new", "camp", "--mod-of", "game"]);

    assert!(!refused_game.status.success());
    assert!(
        String::from_utf8_lossy(&refused_game.stderr).contains("takes no mods"),
        "{refused_game:?}"
    );
    assert!(!scratch.0.join("nope").exists());
    assert!(!refused_full.status.success());
    assert!(!refused_again.status.success());
}

#[test]
fn several_mods_are_held_against_one_another_as_folders_and_packs() {
    let scratch = Scratch::made();

    scratch.holds(&[
        ("stall/project.toml", PROJECT),
        ("stall/first.toml", FIRST),
        ("bright/pack.toml", &CAMP.replace("Camp", "Bright")),
        ("bright/first.changes.toml", MOVES_THE_CHEST),
        ("dim/pack.toml", &CAMP.replace("Camp", "Dim")),
        (
            "dim/first.changes.toml",
            &MOVES_THE_CHEST.replace("2.0", "5.0"),
        ),
        (
            "dark/pack.toml",
            &format!(
                "{}cannot_be_with = [\"Bright\"]\n",
                CAMP.replace("Camp", "Dark")
            ),
        ),
        ("needs-dim/pack.toml", &format!("{CAMP}needs = [\"Dim\"]\n")),
        ("other-game/pack.toml", &CAMP.replace("Stall", "Harbour")),
        (
            "other-release/pack.toml",
            &CAMP.replace("\"1.1\"", "\"2.0\""),
        ),
    ]);

    assert!(
        scratch
            .runs(&["export", "stall", "--out", "game", "--anyway"])
            .status
            .success()
    );
    assert!(
        scratch
            .runs(&["pack", "bright", "--out", "bright.laurus"])
            .status
            .success()
    );

    let clash = scratch.runs(&["check", "bright.laurus", "dim", "--over", "game"]);
    let clash_said = String::from_utf8_lossy(&clash.stdout).into_owned();

    assert!(clash.status.success(), "{clash:?}");
    assert!(clash_said.contains("first.changes.toml"), "{clash_said}");
    assert!(
        clash_said.contains("entities.chest.place.at"),
        "{clash_said}"
    );
    assert!(clash_said.contains("Bright"), "{clash_said}");
    assert!(clash_said.contains("Dim wins"), "{clash_said}");

    let reversed = scratch.runs(&["check", "dim", "bright.laurus", "--over", "game"]);
    let reversed_said = String::from_utf8_lossy(&reversed.stdout).into_owned();

    assert!(reversed.status.success(), "{reversed:?}");
    assert!(reversed_said.contains("Bright wins"), "{reversed_said}");

    let at_odds = scratch.runs(&["check", "bright.laurus", "dark", "--over", "game"]);

    assert!(!at_odds.status.success());
    assert!(
        String::from_utf8_lossy(&at_odds.stdout).contains("cannot be with Bright"),
        "{at_odds:?}"
    );

    let missing_need = scratch.runs(&["check", "needs-dim", "--over", "game"]);

    assert!(!missing_need.status.success());
    assert!(
        String::from_utf8_lossy(&missing_need.stdout).contains("needs Dim"),
        "{missing_need:?}"
    );

    for pair in [["needs-dim", "dim"], ["dim", "needs-dim"]] {
        let met = scratch.runs(&["check", pair[0], pair[1], "--over", "game"]);

        assert!(met.status.success(), "{pair:?}: {met:?}");
    }

    let other_game = scratch.runs(&["check", "other-game", "--over", "game"]);

    assert!(!other_game.status.success());
    assert!(
        String::from_utf8_lossy(&other_game.stdout).contains("for Harbour"),
        "{other_game:?}"
    );

    let other_release = scratch.runs(&["check", "other-release", "--over", "game"]);

    assert!(!other_release.status.success());
    assert!(
        String::from_utf8_lossy(&other_release.stdout).contains("other releases"),
        "{other_release:?}"
    );
}
