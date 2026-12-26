use std::{collections::BTreeSet, fs, path::PathBuf};

use laurus_scene::{MaterialFile, Model, Value};

use super::{Scratch, ids};
use crate::{
    document::{Document, Hand, Kept, Stands},
    error::Error,
};

const OAK: &str = "oak.toml";
const SAID_OF_OAK: &str = "laurus = \"material\"\nversion = 1\n\nroughness = 0.8\n";
const A_TABLE: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.table]\n\
                       model = { file = \"table.glb\", wears = \"oak.toml\" }\n\n\
                       [entities.chair]\nmodel.file = \"chair.glb\"\n";

fn with_oak(scratch: &Scratch) -> (Document, PathBuf) {
    let path = scratch.0.join(OAK);
    let mut document = scratch.opened(A_TABLE);

    fs::write(&path, SAID_OF_OAK).expect("a material");
    document.takes_in_a_material(&stands(&path)).expect("oak");

    (document, path)
}

fn stands(path: &std::path::Path) -> Stands {
    Stands {
        file: OAK.to_owned(),
        path: path.to_owned(),
    }
}

fn says(document: &mut Document, field: &str, share: f64, hand: Option<Hand>) {
    let mut material = document.material(OAK).expect("oak").clone();

    material
        .set(field, &Value::Number(share))
        .expect("it may be said");
    document
        .has_a_material_say("change a material", hand, OAK, &material)
        .unwrap();
}

fn said_in(document: &Document, field: &str) -> Option<Value> {
    document.material(OAK).expect("oak").said(field)
}

fn read_at(path: &std::path::Path) -> MaterialFile {
    MaterialFile::read(&fs::read_to_string(path).expect("a file")).expect("a material")
}

#[test]
fn a_change_of_a_material_is_one_deed_a_drag_and_is_written_with_the_scene_alone() {
    let scratch = Scratch::new("material-deeds");
    let (mut document, path) = with_oak(&scratch);

    let hand = Some(Hand(7));

    for share in [0.1, 0.2, 0.3] {
        says(&mut document, "metal", share, hand);
    }

    let drafted = document.take_what_is_drafted();

    assert!(document.is_unsaved());
    assert_eq!(document.can_undo(), Some("change a material"));
    assert_eq!(drafted.len(), 1);
    assert_eq!(fs::read_to_string(&path).expect("a file"), SAID_OF_OAK);

    document.undo();

    assert_eq!(said_in(&document, "metal"), None);
    assert_eq!(document.can_undo(), None);
    assert!(!document.is_unsaved());
    assert_eq!(document.take_what_is_drafted(), [(OAK.to_owned(), None)]);

    document.redo();
    document.save().expect("saved");

    assert_eq!(read_at(&path).said("metal"), said_in(&document, "metal"));
    assert_eq!(read_at(&path).said("roughness"), Some(Value::Number(0.8)));
    assert!(!document.is_unsaved());
    assert!(document.material_drafts().is_empty());

    document.undo();

    assert!(document.is_unsaved());
    assert_eq!(said_in(&document, "metal"), None);
}

#[test]
fn a_material_written_elsewhere_is_taken_up_beside_what_was_changed_here() {
    let scratch = Scratch::new("material-elsewhere");
    let (mut document, path) = with_oak(&scratch);

    says(&mut document, "metal", 0.5, None);
    fs::write(
        &path,
        "laurus = \"material\"\nversion = 1\n\nroughness = 0.25\nopacity = 0.5\n",
    )
    .expect("a material");
    document.save().expect("saved");

    let written = read_at(&path);

    assert_eq!(written.said("metal"), Some(Value::Number(0.5)));
    assert_eq!(written.said("roughness"), Some(Value::Number(0.25)));
    assert_eq!(written.said("opacity"), Some(Value::Number(0.5)));
}

#[test]
fn a_material_that_makes_no_sense_any_more_is_never_written_over() {
    let scratch = Scratch::new("material-broken");
    let (mut document, path) = with_oak(&scratch);

    says(&mut document, "metal", 0.5, None);
    fs::write(&path, "laurus = \"material\"\nversion = 1\n\nmetal = [").expect("a file");

    assert!(matches!(document.save(), Err(Error::NoMaterial { .. })));
    assert!(matches!(
        document.save(),
        Err(Error::MaterialOfSomebodyElse { .. })
    ));
    assert!(
        fs::read_to_string(&path)
            .expect("a file")
            .ends_with("metal = [")
    );
    assert!(document.is_unsaved());
}

#[test]
fn what_was_changed_in_a_material_and_not_saved_is_taken_up_again() {
    let scratch = Scratch::new("material-left");
    let (mut document, path) = with_oak(&scratch);

    says(&mut document, "metal", 0.5, None);

    let kept = Kept {
        text: document.put_into_text()().expect("a text"),
        pictures: document.changed_pictures(),
        clips: document.changed_clips(),
        materials: document.changed_materials(),
        effects: Vec::new(),
        shared: document.changed_shared_values(),
        rules: document.changed_rules(),
        figures: document.changed_figures(),
        stories: document.changed_stories(),
        casts: document.changed_casts(),
        prefabs: document.changed_prefabs(),
        called: Vec::new(),
    };

    let mut again = scratch.again();

    again.takes_up(&kept).expect("it is taken up");

    assert_eq!(said_in(&again, "metal"), Some(Value::Number(0.5)));
    assert_eq!(said_in(&again, "roughness"), Some(Value::Number(0.8)));
    assert!(again.is_unsaved());
    assert_eq!(fs::read_to_string(&path).expect("a file"), SAID_OF_OAK);
}

#[test]
fn a_slot_is_given_a_material_and_what_the_others_wear_stays() {
    let scratch = Scratch::new("material-worn");
    let mut document = scratch.opened(A_TABLE);

    let both: BTreeSet<_> = ids(&["table", "chair"]);
    let wears = |document: &Document, word: &str| {
        document.scene().entities[&super::id(word)]
            .part::<Model>()
            .expect("a model")
            .wears
    };

    document.has_worn(&both, Some("Legs"), "steel.toml");

    assert_eq!(wears(&document, "table"), "oak.toml\nLegs: steel.toml");
    assert_eq!(wears(&document, "chair"), "Legs: steel.toml");

    document.has_worn(&both, None, "pine.toml");

    assert_eq!(wears(&document, "table"), "pine.toml");
    assert_eq!(wears(&document, "chair"), "pine.toml");

    document.undo();
    document.undo();

    assert_eq!(wears(&document, "table"), "oak.toml");
    assert_eq!(wears(&document, "chair"), "");
}
