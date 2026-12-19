use std::{collections::BTreeSet, fs, path::PathBuf, process, sync::Arc};

use glam::DVec3;
use laurus_asset::Heights;
use laurus_runtime::{Folders, PrefabFiles};
use laurus_scene::{Id, Lamp, Place, Registry, Scene, Sky, Value, Written};

use super::{Document, Hand, called_after};

struct Scratch(PathBuf);

impl Scratch {
    fn new(named: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("laurus-editor-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    fn opened(&self, text: &str) -> Document {
        let path = self.0.join("scene.toml");

        fs::write(&path, text).expect("a scene");

        self.again()
    }

    fn again(&self) -> Document {
        let path = self.0.join("scene.toml");
        let folders = Folders {
            sources: self.0.clone(),
            library: self.0.clone(),
            settings: self.0.clone(),
            saves: self.0.clone(),
            upscaler: self.0.clone(),
        };
        let registry = Registry::default();

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        Document::of(&path, scene, prefabs, registry)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn ids(of: &[&str]) -> BTreeSet<Id> {
    of.iter().copied().map(id).collect()
}

fn at(x: f64) -> Place {
    Place {
        at: [x, 0.0, 0.0],
        ..Place::default()
    }
}

const STREET: &str = "laurus = \"scene\"\nversion = 1\n\
     [entities.post]\nplace.at = [1.0, 0.0, 0.0]\nplace.bearing = 90.0\n\
     [entities.lamp]\nparent = \"post\"\nplace.at = [0.0, 2.0, 0.0]\nlamp.lumens = 100.0\n";

#[test]
fn what_was_done_is_undone_and_done_again_and_says_what_the_world_must_follow() {
    let scratch = Scratch::new("undo");
    let mut document = scratch.opened(STREET);

    let opened = document.scene().clone();

    document.set(&ids(&["lamp"]), "lamp", "lumens", &Value::Number(5.0), None);

    let changed = document.take_what_changed().expect("a change");
    let after = document.scene().clone();

    assert_eq!(changed.entities, ids(&["lamp"]));
    assert!(!changed.whole && document.is_unsaved());
    assert_eq!(
        after.entities[&id("lamp")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(5.0)
    );

    document.delete(&ids(&["post"]));

    assert!(document.scene().entities.is_empty());

    document.undo();

    assert_eq!(document.scene(), &after);

    document.undo();

    assert_eq!(document.scene(), &opened);
    assert!(!document.is_unsaved());
    assert_eq!(
        document.take_what_changed().map(|changed| changed.entities),
        Some(ids(&["lamp", "post"]))
    );

    document.redo();
    document.redo();

    assert!(document.scene().entities.is_empty());

    document.undo();
    document.add("wall", Written::default());

    assert_eq!(document.can_redo(), None);
}

#[test]
fn what_one_hand_does_is_one_deed() {
    let scratch = Scratch::new("hand");
    let mut document = scratch.opened(STREET);

    let opened = document.scene().clone();
    let lamp = ids(&["lamp"]);

    for lumens in 1..50 {
        document.set(
            &lamp,
            "lamp",
            "lumens",
            &Value::Number(f64::from(lumens)),
            Some(Hand(7)),
        );
    }

    document.lets_go();
    document.set(&lamp, "lamp", "lumens", &Value::Number(0.0), Some(Hand(7)));
    document.undo();

    assert_eq!(
        document.scene().entities[&id("lamp")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(49.0)
    );

    document.undo();

    assert_eq!(document.scene(), &opened);
    assert_eq!(document.can_undo(), None);
}

#[test]
fn a_value_that_makes_no_sense_changes_nothing() {
    let scratch = Scratch::new("refused");
    let mut document = scratch.opened(STREET);

    document.set(
        &ids(&["lamp"]),
        "lamp",
        "lumens",
        &Value::Number(-5.0),
        None,
    );
    document.set(&ids(&["lamp"]), "lamp", "lumens", &Value::Flag(true), None);
    document.set(&ids(&["post"]), "lamp", "lumens", &Value::Number(5.0), None);

    assert_eq!(document.can_undo(), None);

    document.edit("sky", None, |editing| {
        editing.whole().insert(
            "sky".to_owned(),
            laurus_scene::Part::written(&Sky::default()),
        );
    });
    document.set(&BTreeSet::new(), "sky", "lux", &Value::Number(7.0), None);

    assert_eq!(document.scene().part::<Sky>().map(|sky| sky.lux), Some(7.0));
    assert!(
        document
            .take_what_changed()
            .is_some_and(|changed| changed.whole)
    );
}

#[test]
fn what_is_hung_elsewhere_stays_where_it_stood() {
    let scratch = Scratch::new("hang");
    let mut document = scratch.opened(STREET);

    let stood = document.standing(&id("lamp"));

    document.hang(&ids(&["post"]), Some(&id("lamp")));

    assert_eq!(document.can_undo(), None);

    document.hang(&ids(&["lamp"]), None);

    assert_eq!(document.scene().entities[&id("lamp")].parent, None);
    assert!(document.standing(&id("lamp")).at.distance(stood.at) < 1e-5);
    assert!(
        document
            .standing(&id("lamp"))
            .turned
            .abs_diff_eq(stood.turned, 1e-5)
    );

    document.hang(&ids(&["lamp"]), Some(&id("post")));

    assert!(
        document
            .standing(&id("lamp"))
            .at
            .distance(DVec3::new(1.0, 2.0, 0.0))
            < 1e-5
    );
}

#[test]
fn prefabs_are_placed_copied_and_written_back_as_what_changes_in_them() {
    let scratch = Scratch::new("prefab");

    fs::write(scratch.0.join("Old Lantern.toml"), STREET).expect("a prefab");

    let mut document = scratch.opened("laurus = \"scene\"\nversion = 1\n");

    let placed = document
        .place("Old Lantern.toml", &at(3.0))
        .expect("a prefab")
        .expect("an id");

    assert_eq!(placed, id("old-lantern"));

    document.set(
        &ids(&["old-lantern/lamp"]),
        "lamp",
        "lumens",
        &Value::Number(9.0),
        None,
    );

    let copies = document.duplicate(&ids(&["old-lantern", "old-lantern/lamp"]));

    assert_eq!(copies, ids(&["old-lantern-2"]));

    document.delete(&ids(&["old-lantern-2/post"]));
    document.save().expect("it is saved");

    assert!(!document.is_unsaved());

    let text = fs::read_to_string(document.path()).expect("the scene");
    let again = scratch.again();

    assert!(!text.contains("lumens = 100"), "{text}");
    assert!(text.contains("gone = true"), "{text}");
    assert_eq!(
        again.scene().entities.keys().collect::<Vec<_>>(),
        document.scene().entities.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        again.scene().entities[&id("old-lantern/lamp")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(9.0)
    );
}

#[test]
fn what_is_remembered_is_bounded_and_what_was_forgotten_is_still_unsaved() {
    let scratch = Scratch::new("bounded");
    let mut document = scratch.opened("laurus = \"scene\"\nversion = 1\n");

    for _ in 0..1100 {
        document.add("wall", Written::default());
    }

    while document.can_undo().is_some() {
        document.undo();
    }

    assert_eq!(document.scene().entities.len(), 100);
    assert!(document.is_unsaved());
    assert_ne!(document.scene(), &Scene::default());
}

#[test]
fn what_is_remembered_of_pictures_is_bounded_in_bytes_and_what_is_left_goes_back_exactly() {
    const STROKES: u16 = 40;

    let scratch = Scratch::new("bounded-pictures");
    let path = scratch.0.join("hills.png");
    let mut document = scratch.opened(STREET);

    let first = Arc::new(Heights::made(2049, 2049, |_, _| 0.0));

    document
        .takes_in_a_picture("hills.png", &path, || Ok(Arc::clone(&first)))
        .expect("a picture");

    let drawn: Vec<_> = (1..=STROKES)
        .map(|stroke| Arc::new(first.filled_like(f32::from(stroke) / f32::from(STROKES))))
        .collect();

    for heights in &drawn {
        document.edit("raise", None, |editing| editing.draw("hills.png", heights));
    }

    let mut undone = 0;

    while document.can_undo().is_some() {
        document.undo();
        undone += 1;
    }

    let left = usize::from(STROKES) - 1 - undone;

    assert!((2..30).contains(&undone), "{undone}");
    assert!(
        document
            .picture("hills.png")
            .is_some_and(|picture| Arc::ptr_eq(picture, &drawn[left]))
    );
    assert!(document.is_unsaved());
}

#[test]
fn a_file_gives_its_name_to_what_is_made_of_it() {
    assert_eq!(called_after("models/Old Lantern_02.glb"), "old-lantern-02");
    assert_eq!(called_after("—.glb"), "entity");
}

#[test]
fn what_is_copied_is_text_that_another_scene_takes_in_under_names_of_its_own() {
    let from = Scratch::new("copied-from");
    let into = Scratch::new("copied-into");

    let shelf = "laurus = \"scene\"\nversion = 1\n\n[entities.board]\nname = \"Board\"\n";

    for scratch in [&from, &into] {
        fs::write(scratch.0.join("shelf.toml"), shelf).expect("a prefab");
    }

    let mut document = from.opened(
        r#"laurus = "scene"
version = 1

[entities.room]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0 }

[entities.table]
parent = "room"
place.at = [0.0, 1.0, -2.0]

[entities.cup]
parent = "table"
place.at = [0.0, 1.0, 0.0]
"#,
    );

    let shelf = document
        .place("shelf.toml", &at(3.0))
        .expect("a prefab")
        .expect("an id");
    let text = document
        .copied(&BTreeSet::from([id("table"), shelf]))
        .expect("text");

    assert!(text.contains("from = \"shelf.toml\""), "{text}");
    assert!(!text.contains("Board"), "{text}");

    let mut other =
        into.opened("laurus = \"scene\"\nversion = 1\n\n[entities.table]\nname = \"Another\"\n");

    let pasted = other.paste(&text).expect("entities");

    assert_eq!(pasted, ids(&["table-2", "shelf"]));
    assert_eq!(
        other.scene().entities[&id("cup")].parent,
        Some(id("table-2"))
    );
    assert!(other.scene().entities.contains_key(&id("shelf/board")));
    assert!(
        other
            .standing(&id("cup"))
            .at
            .abs_diff_eq(document.standing(&id("cup")).at, 1e-3)
    );

    other.save().expect("it is saved");

    let revision = other.revision();

    assert!(other.paste("a line from a letter").is_err());
    assert_eq!(other.revision(), revision);
    assert_eq!(other.can_undo(), Some("paste"));
}

#[test]
fn what_is_written_elsewhere_is_taken_up_beside_what_is_not_saved_and_can_be_undone() {
    const PLACED: &str = "[entities.lantern]\nfrom = \"lantern.toml\"\n";
    const LANTERN: &str =
        "laurus = \"scene\"\nversion = 1\n[entities.flame]\nlamp.lumens = 100.0\n";

    let scratch = Scratch::new("elsewhere");
    let prefab = scratch.0.join("lantern.toml");
    let scene = scratch.0.join("scene.toml");

    fs::write(&prefab, LANTERN).expect("a prefab");

    let mut document = scratch.opened(&format!("{STREET}{PLACED}"));

    let lumens = |document: &Document, of: &str| {
        document.scene().entities[&id(of)]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens)
    };
    let itself = [scene.to_string_lossy().into_owned()].into();
    let lantern = ["lantern.toml".to_owned()].into();

    document.save().expect("it is saved");

    assert!(!document.follows_its_files(&itself).expect("it follows"));

    fs::write(&prefab, LANTERN.replace("100", "50")).expect("a prefab");

    assert!(document.follows_its_files(&lantern).expect("it follows"));
    assert_eq!(lumens(&document, "lantern/flame"), Some(50.0));
    assert!(!document.is_unsaved());

    document.rename(&id("post"), "a post", Hand(1));

    let text = fs::read_to_string(&scene).expect("the scene");

    fs::write(&scene, "this is no scene").expect("a scene");

    assert!(document.follows_its_files(&itself).is_err());

    fs::write(&scene, text.replace("100", "70")).expect("a scene");

    assert!(document.follows_its_files(&itself).expect("it follows"));
    assert_eq!(lumens(&document, "lamp"), Some(70.0));
    assert_eq!(
        document.scene().entities[&id("post")].name.as_deref(),
        Some("a post")
    );
    assert!(document.is_unsaved());

    document.undo();

    assert_eq!(lumens(&document, "lamp"), Some(100.0));
    assert_eq!(lumens(&document, "lantern/flame"), Some(50.0));
}
