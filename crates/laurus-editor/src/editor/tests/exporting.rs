use std::{fs, path::Path, thread, time::Duration};

use laurus_platform::Key;
use tracing::Level;

use super::{A_PROJECT, Driven, SCENE};
use crate::{
    bench::Ask,
    dialog::{Answer, Dialog},
    exporting::Exporting,
};

const FRAMES_UNTIL_IT_WAS_DONE: usize = 1000;
const BETWEEN_FRAMES: Duration = Duration::from_millis(5);

fn exporting_into(into: &Path) -> Answer {
    Answer::Export {
        folder: into.to_str().expect("a path").to_owned(),
        one_file: false,
    }
}

fn a_project_with_a_game(named: &str) -> Option<Driven> {
    let driven = Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
    })?;

    fs::write(driven.folder.join("laurus-game"), "a program").expect("a program");

    Some(driven)
}

impl Driven {
    fn has_a_game(&mut self) {
        self.editor.bench.exporting = Exporting::of(Some(self.folder.join("laurus-game")));
    }

    fn waits_for_the_export(&mut self) {
        for _ in 0..FRAMES_UNTIL_IT_WAS_DONE {
            self.frame(&[]);

            if self.editor.bench.exporting.going_into().is_none() {
                return;
            }

            thread::sleep(BETWEEN_FRAMES);
        }

        panic!("the export went on for good");
    }
}

#[test]
fn a_project_is_exported_from_the_menu_into_the_folder_asked_for_and_the_outcome_is_said() {
    let Some(mut driven) = a_project_with_a_game("exports") else {
        return;
    };

    let into = driven.folder.join("out");

    driven.has_a_game();
    driven.click_on("Scene");
    driven.click_on("Export project…");

    assert!(matches!(driven.editor.dialog, Some(Dialog::Export { .. })));

    driven.editor.answered(exporting_into(&into));

    assert_eq!(
        driven.editor.bench.exporting.going_into(),
        Some(into.as_path())
    );

    driven.waits_for_the_export();

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::INFO);
    assert!(last.said.starts_with("Exported "), "{}", last.said);
    assert!(last.said.ends_with(&format!("into {}", into.display())));
    assert!(into.join("game.laurus").is_file());
    assert!(into.join("lifts").is_file());
    assert!(into.join("SHA256SUMS").is_file());
    assert!(into.join("icons/256x256.png").is_file());
}

#[test]
fn an_export_asked_with_changes_unsaved_asks_to_save_them_first() {
    let Some(mut driven) = a_project_with_a_game("exports-unsaved") else {
        return;
    };

    driven.has_a_game();
    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.editor.bench.asks.push(Ask::Export);
    driven.frame(&[]);

    assert!(matches!(
        driven.editor.dialog,
        Some(Dialog::Unsaved { then: Ask::Export })
    ));
    assert_eq!(driven.editor.bench.exporting.going_into(), None);
}

#[test]
fn an_export_without_the_game_beside_the_editor_says_so_and_goes_nowhere() {
    let Some(mut driven) = a_project_with_a_game("exports-without-a-game") else {
        return;
    };

    let into = driven.folder.join("out");

    driven.editor.bench.exporting = Exporting::of(Some(driven.folder.join("not-there")));
    driven.editor.answered(exporting_into(&into));

    let last = driven.editor.bench.messages.last().expect("a message");

    assert_eq!(last.level, Level::ERROR);
    assert!(last.said.contains("not-there"), "{}", last.said);
    assert_eq!(driven.editor.bench.exporting.going_into(), None);
    assert!(!into.exists());
}

#[test]
fn an_export_of_a_broken_project_shows_what_is_broken_and_goes_past_it_when_asked() {
    let Some(mut driven) = a_project_with_a_game("exports-broken") else {
        return;
    };

    let into = driven.folder.join("out");

    fs::write(driven.folder.join("turns.rhai"), "fn begins( {").expect("a script");
    driven.has_a_game();
    driven.editor.answered(exporting_into(&into));
    driven.waits_for_the_export();

    match &driven.editor.dialog {
        Some(Dialog::ExportRefused(refused)) => {
            assert!(
                refused
                    .found
                    .iter()
                    .any(|found| found.contains("turns.rhai")),
                "{refused:?}"
            );
        }

        other => panic!("{other:?}"),
    }

    assert!(!into.exists());

    driven.editor.dialog = None;
    driven.editor.answered(Answer::ExportAnyway {
        into: into.clone(),
        one_file: false,
    });
    driven.waits_for_the_export();

    assert!(into.join("game.laurus").is_file());
}
