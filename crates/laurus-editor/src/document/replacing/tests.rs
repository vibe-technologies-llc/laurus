use std::{env, fs, path::PathBuf, process};

use laurus_runtime::{Folders, Game, NamedAs, PrefabFiles};
use laurus_scene::{Id, Lamp};

use crate::{document::Document, filing::Shelves};

const YARD: &str = r#"
[sky]
picture = "noon.hdr"

[entities.tall]
model = { file = "chair.glb", wears = "red.toml\nseat: red.toml" }

[entities.short]
model.file = "chair.glb"
lane = { sets = "sky.picture", keys = "0 \"noon.hdr\"\n5 \"dusk.hdr\"" }

[entities.stall]
from = "stall.toml"

[entities."stall/leg"]
model.file = "chair.glb"

[entities.light]
from = "torch.toml"
"#;

const STALL: &str = r#"
[entities.top]
model.file = "chair.glb"

[entities.leg]
model.file = "bench.glb"
"#;

const TORCH: &str = "
[entities.flame]
lamp.lumens = 300.0
";

const LANTERN: &str = "
[entities.flame]
lamp.lumens = 900.0
";

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

impl Folder {
    fn new(named: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-replacing-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        for file in [
            "chair.glb",
            "stool.glb",
            "bench.glb",
            "red.toml",
            "blue.toml",
            "noon.hdr",
            "dusk.hdr",
            "night.hdr",
        ] {
            fs::write(folder.join(file), b"here").expect("a file");
        }

        for (file, text) in [
            ("yard.toml", YARD),
            ("stall.toml", STALL),
            ("torch.toml", TORCH),
            ("lantern.toml", LANTERN),
        ] {
            let text = format!("laurus = \"scene\"\nversion = 1\n{text}");

            fs::write(folder.join(file), text).expect("a scene");
        }

        Self(folder)
    }

    fn opened(&self) -> (Document, Shelves) {
        let path = self.0.join("yard.toml");
        let folders = Folders {
            sources: self.0.clone(),
            library: self.0.clone(),
            settings: self.0.clone(),
            saves: self.0.clone(),
            upscalers: self.0.clone(),
            packs: self.0.join("packs"),
        };
        let registry = Game::default().registry().clone();

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        let document = Document::of(&path, scene, prefabs, registry);
        let shelves = Shelves::of(&document, &self.0);

        (document, shelves)
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn said(document: &Document, of: &str, part: &str, field: &str) -> String {
    document.scene().entities[&id(of)].parts[part][field]
        .as_str()
        .expect("a text")
        .to_owned()
}

#[test]
fn a_model_is_replaced_wherever_the_scene_names_it_and_the_count_is_told_beforehand() {
    let folder = Folder::new("model");
    let (mut document, shelves) = folder.opened();
    let before = document.scene().clone();

    let would = document
        .would_replace(&shelves, "chair.glb")
        .expect("it is counted");

    assert_eq!((would.fields, would.entities, would.prefabs), (3, 3, 1));
    assert_eq!(*document.scene(), before);

    let replaced = document
        .replaces_file(&shelves, "chair.glb", "stool.glb")
        .expect("it is replaced");

    assert_eq!(replaced, would);

    for named in ["tall", "short", "stall/leg"] {
        assert_eq!(said(&document, named, "model", "file"), "stool.glb");
    }

    assert_eq!(said(&document, "stall/top", "model", "file"), "chair.glb");
    assert_eq!(document.how_many_deeds(), 1);

    document.undo();

    assert_eq!(*document.scene(), before);
}

#[test]
fn a_material_is_replaced_in_every_slot_that_wears_it() {
    let folder = Folder::new("material");
    let (mut document, shelves) = folder.opened();

    let replaced = document
        .replaces_file(&shelves, "red.toml", "blue.toml")
        .expect("it is replaced");

    assert_eq!((replaced.fields, replaced.entities), (1, 1));
    assert_eq!(
        said(&document, "tall", "model", "wears"),
        "blue.toml\nseat: blue.toml"
    );
}

#[test]
fn what_the_scene_itself_and_the_keys_of_a_lane_name_is_replaced_too() {
    let folder = Folder::new("sky");
    let (mut document, shelves) = folder.opened();

    let named = document.files_named().expect("they are listed");
    let replaced = document
        .replaces_file(&shelves, "noon.hdr", "night.hdr")
        .expect("it is replaced");

    assert_eq!(named.get("noon.hdr"), Some(&Some(NamedAs::Sky)));
    assert_eq!(named.get("dusk.hdr"), Some(&None));
    assert_eq!(named.get("torch.toml"), Some(&None));
    assert!(!named.contains_key("bench.glb"));
    assert_eq!((replaced.fields, replaced.entities), (2, 1));
    assert_eq!(
        document.scene().whole["sky"]["picture"].as_str(),
        Some("night.hdr")
    );
    assert_eq!(
        said(&document, "short", "lane", "keys"),
        "0 \"night.hdr\"\n5 \"dusk.hdr\"\n"
    );
}

#[test]
fn a_prefab_takes_the_place_of_another_with_all_it_gives() {
    let folder = Folder::new("prefab");
    let (mut document, shelves) = folder.opened();
    let lumens = |document: &Document| {
        let lamp: Lamp = document.scene().entities[&id("light/flame")]
            .part()
            .expect("a lamp");

        lamp.lumens
    };

    let replaced = document
        .replaces_file(&shelves, "torch.toml", "lantern.toml")
        .expect("it is replaced");

    assert_eq!((replaced.fields, replaced.entities), (1, 1));
    assert_eq!(
        document.scene().entities[&id("light")].from.as_deref(),
        Some("lantern.toml")
    );
    assert_eq!(lumens(&document), 900.0);

    document.undo();

    assert_eq!(lumens(&document), 300.0);
}

#[test]
fn nothing_is_changed_where_nothing_names_the_file_or_it_takes_its_own_place() {
    let folder = Folder::new("nothing");
    let (mut document, shelves) = folder.opened();

    let unnamed = document
        .replaces_file(&shelves, "stool.glb", "bench.glb")
        .expect("it is looked for");
    let itself = document
        .replaces_file(&shelves, "chair.glb", "./chair.glb")
        .expect("it is looked for");

    assert_eq!((unnamed.fields, unnamed.prefabs), (0, 0));
    assert_eq!(itself.fields, 0);
    assert_eq!(document.how_many_deeds(), 0);
}
