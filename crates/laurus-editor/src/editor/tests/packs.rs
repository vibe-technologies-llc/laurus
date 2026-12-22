use std::{fs, os::unix::fs::symlink};

use laurus_asset::{Pack, Packing, Plain, files};
use laurus_platform::Key;
use laurus_runtime::{MANIFEST, Opened, pack_made};

use super::{A_PROJECT, Driven, SCENE};
use crate::{
    dock::Pane,
    panels::{
        packs::{ADDS_IT, IS_BEING_COPIED, TAKES_IT_OUT},
        scripts::COPIES_A_SCRIPT,
    },
};

const SAID_OF_THE_PACK: &str = "laurus = \"pack\"
version = 1

name = \"Forest floor\"
release = \"1.0.0\"
licence = \"CC0-1.0\"
";

impl Driven {
    fn packs_used(&self) -> Vec<String> {
        Opened::at(&self.folder).expect("a project").project.packs
    }
}

#[test]
fn a_pack_is_added_to_the_project_and_taken_out_again_as_deeds_that_are_undone() {
    let Some(mut driven) = Driven::with("packs", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
        fs::write(folder.join("wind.ogg"), "a sound of the wind").expect("a sound");
    }) else {
        return;
    };

    let library = driven.folder.join("library of packs");
    let wind = driven.folder.join("packs/forest/sounds/wind.ogg");

    Pack::written_with(
        &library.join("forest.laurus"),
        &[Packing {
            name: "sounds/wind.ogg".to_owned(),
            from: driven.folder.join("wind.ogg"),
        }],
        &[(MANIFEST, SAID_OF_THE_PACK.as_bytes())],
    )
    .expect("a pack");

    driven.editor.bench.folders.packs = library;
    driven.editor.brings_up(Some(Pane::Packs));
    driven.frame(&[]);
    driven.frame(&[]);
    driven.click_on("Forest floor");

    assert!(
        driven.said().contains(&"Holds 1 sound"),
        "{:?}",
        driven.said()
    );

    driven.click_on(ADDS_IT);
    driven.frame(&[]);

    assert_eq!(driven.packs_used(), ["forest"]);
    assert!(driven.folder.join("packs/forest.laurus").is_file());
    assert!(files::is_file(&wind));
    assert_eq!(driven.document().can_undo(), Some("add a pack"));

    driven.press_with_control(Key::KeyZ);

    assert!(driven.packs_used().is_empty());
    assert!(!files::is_file(&wind));
    assert!(driven.folder.join("packs/forest.laurus").is_file());

    driven.press_with_control(Key::KeyY);

    assert_eq!(driven.packs_used(), ["forest"]);
    assert!(files::is_file(&wind));

    driven.frame(&[]);
    driven.click_on("Forest floor");
    driven.click_on(TAKES_IT_OUT);
    driven.frame(&[]);

    assert!(driven.packs_used().is_empty());
    assert!(!files::is_file(&wind));
    assert_eq!(driven.document().can_undo(), Some("take out a pack"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.packs_used(), ["forest"]);
    assert!(files::is_file(&wind));
}

#[test]
fn a_pack_that_must_be_copied_is_added_once_its_copy_is_there_and_no_frame_waits_for_it() {
    let Some(mut driven) = Driven::with("packs-copied", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
        fs::write(folder.join("wind.ogg"), "a sound of the wind").expect("a sound");
    }) else {
        return;
    };

    let library = driven.folder.join("library of packs");
    let itself = driven.folder.join("elsewhere/forest.laurus");
    let pack = library.join("forest.laurus");

    Pack::written_with(
        &itself,
        &[Packing {
            name: "sounds/wind.ogg".to_owned(),
            from: driven.folder.join("wind.ogg"),
        }],
        &[(MANIFEST, SAID_OF_THE_PACK.as_bytes())],
    )
    .expect("a pack");
    fs::create_dir_all(&library).expect("a folder");
    symlink(&itself, &pack).expect("a link");

    driven.editor.bench.folders.packs = library;
    driven.editor.brings_up(Some(Pane::Packs));
    driven.frame(&[]);
    driven.frame(&[]);
    driven.click_on("Forest floor");

    driven.editor.bench.adds_a_pack(&pack);
    driven.editor.bench.adds_a_pack(&pack);

    assert!(driven.editor.bench.bringing.brings_the_pack(&pack));
    assert!(driven.packs_used().is_empty());
    assert_eq!(driven.document().can_undo(), None);

    driven.frame(&[]);

    assert!(driven.said().contains(&IS_BEING_COPIED));

    driven.until("the pack is used", |driven| !driven.packs_used().is_empty());

    driven.frame(&[]);

    assert_eq!(driven.packs_used(), ["forest"]);
    assert!(!driven.editor.bench.bringing.brings_the_pack(&pack));
    assert!(!driven.said().contains(&IS_BEING_COPIED));
    assert!(files::is_file(
        &driven.folder.join("packs/forest/sounds/wind.ogg")
    ));
    assert_eq!(driven.document().can_undo(), Some("add a pack"));

    driven.press_with_control(Key::KeyZ);

    assert!(driven.packs_used().is_empty());
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_pack_without_a_picture_of_its_own_shows_some_of_the_models_it_holds() {
    let Some(mut driven) = Driven::with("packs-shown", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
    }) else {
        return;
    };

    let holds = driven.folder.join("to pack");
    let models = ["a", "b", "c", "d", "e", "f", "g", "h"];

    fs::create_dir_all(holds.join("models")).expect("a folder");

    for (name, plain) in models.into_iter().zip([Plain::Ball, Plain::Box].repeat(4)) {
        fs::write(holds.join(format!("models/{name}.glb")), plain.as_glb()).expect("a model");
    }

    let library = driven.folder.join("library of packs");

    driven.editor.bench.folders.packs.clone_from(&library);

    let folders = driven.editor.bench.folders.clone();
    let made = pack_made(&holds, Some("Plain things"), None, &folders).expect("a pack");

    driven.editor.brings_up(Some(Pane::Packs));
    driven.frame(&[]);
    driven.frame(&[]);
    driven.click_on("Plain things");

    let shows = |driven: &Driven, model: &str| {
        let path = made.path.join("models").join(model);

        driven.editor.panels.files.holds_a_picture_of(&path)
    };

    driven.until("four of the models are shown", |driven| {
        ["a.glb", "c.glb", "e.glb", "g.glb"]
            .iter()
            .all(|model| shows(driven, model))
    });

    assert!(!shows(&driven, "b.glb"));
}

#[test]
fn a_script_of_a_pack_is_read_and_never_written_and_a_copy_in_the_project_is_edited() {
    const STEPS: &str = "fn strides(by) { this.place.at.x += by; }\n";
    const OF_THE_PACK: &str = "packs/forest/scripts/steps.rhai";

    let Some(mut driven) = Driven::with("packs-scripts", |folder| {
        let said = A_PROJECT.replace("opens =", "packs = [\"forest\"]\nopens =");

        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), said).expect("a project");
        fs::create_dir_all(folder.join("packs")).expect("a folder");
        Pack::written_with(
            &folder.join("packs/forest.laurus"),
            &[],
            &[
                (MANIFEST, SAID_OF_THE_PACK.as_bytes()),
                ("scripts/steps.rhai", STEPS.as_bytes()),
            ],
        )
        .expect("a pack");
    }) else {
        return;
    };

    let copy = driven.folder.join("scripts/steps.rhai");
    let pack = fs::read(driven.folder.join("packs/forest.laurus")).expect("a pack");

    driven.editor.opens_a_script(OF_THE_PACK).expect("a script");
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.finds("Read only, of forest").is_some());

    driven.click(driven.finds(STEPS).expect("the script shown"));
    driven.types("let more = 1;");
    driven.press(Key::Enter);
    driven.press(Key::Tab);
    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);

    let front = driven.editor.bench.scripts.front().expect("a tab");

    assert_eq!(front.text, STEPS);
    assert!(!front.is_unsaved());
    assert!(!driven.folder.join("packs/forest").exists());
    assert_eq!(
        fs::read(driven.folder.join("packs/forest.laurus")).expect("a pack"),
        pack
    );

    driven.click_on(COPIES_A_SCRIPT);
    driven.frame(&[]);

    let front = driven.editor.bench.scripts.front().expect("a tab");

    assert_eq!(front.path, copy);
    assert!(driven.finds(COPIES_A_SCRIPT).is_none());

    driven.click(driven.finds(STEPS).expect("the copy shown"));
    driven.types("let more = 1;");
    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);

    let written = fs::read_to_string(&copy).expect("a copy");

    assert!(written.contains("let more = 1;"), "{written}");

    driven.editor.opens_a_script(OF_THE_PACK).expect("a script");
    driven.frame(&[]);
    driven.click_on(COPIES_A_SCRIPT);

    let front = driven.editor.bench.scripts.front().expect("a tab");

    assert_eq!(front.path, driven.folder.join("scripts/steps-2.rhai"));
    assert_eq!(front.text, STEPS);
}
