use std::fs;

use laurus_asset::Plain;
use laurus_platform::Key;
use laurus_runtime::{Namer, Where};
use laurus_scene::Value;

use super::{Driven, id};
use crate::{
    bench::Ask,
    deleting::NamedBy,
    dialog::{DELETES, Dialog, SHOWS_WHO_NAMES},
    dock::Pane,
    panels::{
        files::{DELETES_IT, SAYS_WHAT_NAMES_IT},
        findings::{CHECKS_AGAIN, SHOWS_ALL},
    },
};

const YARD: &str = r#"laurus = "scene"
version = 1

[entities.box]
model.file = "models/box.glb"
gaze.at = "nobody"

[entities.speaker]
script.file = "scripts/says.rhai"
"#;
const ATTIC: &str = r#"laurus = "scene"
version = 1

[entities.crate]
model.file = "models/box.glb"
sound.file = "gone.ogg"
"#;
const SAYS: &str = "fn starts() {\n    let a = 1;\n    play(\"lost.ogg\", me.place.at, 60.0);\n}\n";

impl Driven {
    fn in_a_mill(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            for within in ["models", "scripts"] {
                fs::create_dir_all(folder.join(within)).expect("a folder");
            }

            for (file, text) in [
                (
                    "project.toml",
                    "laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"scene.toml\"\n",
                ),
                ("scene.toml", YARD),
                ("attic.toml", ATTIC),
                ("scripts/says.rhai", SAYS),
            ] {
                fs::write(folder.join(file), text).expect("a file");
            }

            for (file, plain) in [("box", Plain::Box), ("ball", Plain::Ball)] {
                let path = folder.join(format!("models/{file}.glb"));

                fs::write(path, plain.as_glb()).expect("a model");
            }
        })
    }

    fn is_asked_to_delete(&mut self, file: &str) {
        self.editor
            .bench
            .asks
            .push(Ask::Delete(vec![file.to_owned()]));
        self.frame(&[]);
        self.until("who names it", |driven| {
            matches!(
                &driven.editor.dialog,
                Some(Dialog::Delete(deleting)) if deleting.named_by != NamedBy::Awaited
            )
        });
        self.frame(&[]);
    }

    fn named_by(&self) -> Vec<String> {
        match &self.editor.dialog {
            Some(Dialog::Delete(deleting)) => match &deleting.named_by {
                NamedBy::These(namers) => namers.iter().map(Namer::to_string).collect(),
                named_by => panic!("{named_by:?}"),
            },
            dialog => panic!("{dialog:?}"),
        }
    }

    fn finds_out(&mut self) {
        self.editor.bench.asks.push(Ask::Check);
        self.frame(&[]);
        self.until("what is broken", |driven| {
            driven
                .finds("nobody, and no entity is called that")
                .is_some()
                || driven
                    .said()
                    .iter()
                    .any(|said| said.contains("no entity is called that"))
        });
    }

    fn stands_in(&self, scene: &str) -> bool {
        self.document().path().ends_with(scene)
    }

    fn in_the_trash(&self, file: &str) -> bool {
        self.folder.join("Trash/files").join(file).exists()
    }
}

#[test]
fn who_names_a_file_is_said_before_it_goes_and_it_goes_into_the_trash_once_that_is_answered() {
    let Some(mut driven) = Driven::in_a_mill("deletes-a-file") else {
        return;
    };
    let model = driven.folder.join("models/box.glb");

    driven.is_asked_to_delete("models/box.glb");

    assert_eq!(
        driven.named_by(),
        ["attic.toml:5: crate", "scene.toml:5: box"]
    );
    assert!(driven.said().contains(&"scene.toml:5: box"));

    driven.press(Key::Escape);
    driven.frame(&[]);

    assert!(driven.editor.dialog.is_none());
    assert!(model.exists());

    driven.is_asked_to_delete("models/box.glb");
    driven.click_on(DELETES);

    assert!(driven.editor.dialog.is_none());
    assert!(!model.exists());
    assert!(driven.in_the_trash("box.glb"));
}

#[test]
fn a_deleted_file_is_put_back_by_the_keys_that_undo_and_thrown_away_by_those_that_redo() {
    let Some(mut driven) = Driven::in_a_mill("deletes-and-undoes") else {
        return;
    };
    let model = driven.folder.join("models/ball.glb");

    driven.is_asked_to_delete("models/ball.glb");
    driven.click_on(DELETES);
    driven.press_with_control(Key::KeyZ);

    assert!(model.exists());
    assert!(!driven.in_the_trash("ball.glb"));

    driven.press_with_control(Key::KeyY);

    assert!(!model.exists());
    assert!(driven.in_the_trash("ball.glb"));
}

#[test]
fn who_names_a_file_is_listed_instead_of_deleting_it_and_each_goes_to_where_it_does() {
    let Some(mut driven) = Driven::in_a_mill("shows-who-names") else {
        return;
    };

    driven.is_asked_to_delete("models/box.glb");
    driven.click_on(SHOWS_WHO_NAMES);
    driven.until("who names it", |driven| {
        driven.finds("scene.toml:5: box").is_some()
    });

    assert!(driven.editor.dialog.is_none());
    assert!(driven.said().contains(&"What names models/box.glb"));

    driven.click_on("scene.toml:5: box");

    assert_eq!(driven.editor.bench.foremost, Some(id("box")));

    driven.click_on(SHOWS_ALL);
    driven.until("all that was found", |driven| {
        driven
            .said()
            .contains(&"gone.ogg is named and is not there")
    });
}

#[test]
fn what_goes_with_a_folder_or_is_named_by_it_alone_is_no_reason_to_keep_it() {
    let Some(mut driven) = Driven::in_a_mill("deletes-a-folder") else {
        return;
    };

    driven.is_asked_to_delete("models");

    assert_eq!(driven.named_by().len(), 2);

    driven.press(Key::Escape);
    driven.frame(&[]);
    driven.is_asked_to_delete("models/ball.glb");

    assert!(driven.named_by().is_empty());

    driven.click_on(DELETES);

    assert!(driven.in_the_trash("ball.glb"));
}

#[test]
fn clips_made_of_a_model_go_along_with_it() {
    let Some(mut driven) = Driven::in_a_mill("deletes-clips") else {
        return;
    };

    fs::create_dir_all(driven.folder.join("models/ball.clips")).expect("a folder");
    fs::write(
        driven.folder.join("models/ball.clips/turns.toml"),
        "laurus = \"clip\"\nversion = 1\nlasts = 1.0\n",
    )
    .expect("a clip");

    driven.is_asked_to_delete("models/ball.glb");

    assert!(driven.named_by().is_empty());

    driven.click_on(DELETES);

    assert!(driven.in_the_trash("ball.glb"));
    assert!(driven.in_the_trash("ball.clips/turns.toml"));
}

#[test]
fn what_the_open_scene_names_and_has_not_saved_is_said_too() {
    let Some(mut driven) = Driven::in_a_mill("deletes-unsaved") else {
        return;
    };

    driven.editor.choose("box").expect("the box");

    let bench = &mut driven.editor.bench;
    let hand = bench.hand();

    if let Some(document) = &mut bench.document {
        document.set(
            &[id("box")].into(),
            "model",
            "file",
            &Value::Text("models/ball.glb".to_owned()),
            Some(hand),
        );
    }

    driven.is_asked_to_delete("models/ball.glb");

    assert_eq!(driven.named_by(), ["scene.toml: box"]);
}

#[test]
fn the_scene_that_is_open_is_not_deleted_nor_what_is_outside_the_project() {
    let Some(mut driven) = Driven::in_a_mill("deletes-not") else {
        return;
    };

    for file in ["scene.toml", "nowhere.glb"] {
        driven
            .editor
            .bench
            .asks
            .push(Ask::Delete(vec![file.to_owned()]));
        driven.frame(&[]);

        assert!(driven.editor.dialog.is_none(), "{file}");
    }

    assert!(driven.folder.join("scene.toml").exists());
}

#[test]
fn delete_pressed_among_the_files_asks_of_the_file_and_leaves_the_entities_alone() {
    let Some(mut driven) = Driven::in_a_mill("deletes-by-key") else {
        return;
    };

    driven.editor.choose("box").expect("the box");
    driven.brings_up(Pane::Files);
    driven.click_on("attic.toml");
    driven.press(Key::Delete);
    driven.frame(&[]);

    assert!(matches!(
        &driven.editor.dialog,
        Some(Dialog::Delete(deleting)) if deleting.called() == "attic.toml"
    ));
    assert!(driven.document().scene().entities.contains_key(&id("box")));

    driven.press(Key::Escape);
    driven.opens_the_menu_of("attic.toml");

    assert!(driven.said().contains(&DELETES_IT));
    assert!(driven.said().contains(&SAYS_WHAT_NAMES_IT));
}

#[test]
fn what_is_broken_over_a_project_is_listed_and_a_click_goes_to_what_says_it() {
    let Some(mut driven) = Driven::in_a_mill("findings") else {
        return;
    };

    driven.finds_out();

    let said: Vec<String> = driven.said().into_iter().map(str::to_owned).collect();

    for found in [
        "gone.ogg is named and is not there",
        "lost.ogg is named and is not there",
        "gaze.at names nobody, and no entity is called that",
        "Nothing names models/ball.glb",
    ] {
        assert!(said.iter().any(|said| said == found), "{found}: {said:?}");
    }

    driven.click_on("gaze.at names nobody, and no entity is called that");

    assert_eq!(driven.editor.bench.foremost, Some(id("box")));

    driven.click_on("lost.ogg is named and is not there");

    let tab = driven.editor.bench.scripts.front().expect("a script");

    assert!(tab.path.ends_with("scripts/says.rhai"));
    assert!(tab.text[..tab.begins_at(3)].ends_with("let a = 1;\n"));

    driven.click_on("gone.ogg is named and is not there");

    let opened = driven.editor.take_what_to_open().expect("another scene");

    assert!(opened.ends_with("attic.toml"));

    driven.opens(&opened);

    assert!(driven.stands_in("attic.toml"));
    assert_eq!(driven.editor.bench.foremost, Some(id("crate")));
}

#[test]
fn findings_are_gone_through_by_arrows_each_is_said_and_enter_goes_to_it() {
    let Some(mut driven) = Driven::in_a_mill("findings-by-keys") else {
        return;
    };

    driven.finds_out();
    driven.asks_of("gaze.at names nobody", egui::accesskit::Action::Focus);

    assert_eq!(
        driven.stands_on(),
        "gaze.at names nobody, and no entity is called that, scene.toml:6, box"
    );

    driven.press(Key::ArrowDown);

    assert_eq!(
        driven.stands_on(),
        "lost.ogg is named and is not there, scripts/says.rhai:3"
    );

    driven.press(Key::Home);

    assert_eq!(
        driven.stands_on(),
        "gone.ogg is named and is not there, attic.toml:6, crate"
    );

    driven.press(Key::ArrowDown);
    driven.press(Key::Enter);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, Some(id("box")));
}

#[test]
fn findings_follow_what_is_mended() {
    let Some(mut driven) = Driven::in_a_mill("findings-follow") else {
        return;
    };

    driven.finds_out();
    fs::write(
        driven.folder.join("attic.toml"),
        ATTIC.replace("gone.ogg", ""),
    )
    .expect("a scene");
    driven.click_on(CHECKS_AGAIN);
    driven.until("it is mended", |driven| {
        !driven
            .said()
            .contains(&"gone.ogg is named and is not there")
    });

    assert!(
        driven
            .said()
            .contains(&"lost.ogg is named and is not there")
    );
}

#[test]
fn a_place_is_gone_to_only_where_it_is_there() {
    let Some(mut driven) = Driven::in_a_mill("goes-nowhere") else {
        return;
    };

    driven.editor.bench.asks.push(Ask::GoTo(Where {
        file: "scene.toml".to_owned(),
        line: Some(1),
        entity: Some(id("nobody")),
    }));
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, None);
}
