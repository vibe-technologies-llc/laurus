use std::fs;

use laurus_asset::{Pack, Packing, files};
use laurus_platform::Key;
use laurus_runtime::{MANIFEST, Opened};

use super::{A_PROJECT, Driven, SCENE};
use crate::{
    dock::Pane,
    panels::packs::{ADDS_IT, TAKES_IT_OUT},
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
