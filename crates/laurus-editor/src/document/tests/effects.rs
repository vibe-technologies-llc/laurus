use std::fs;

use laurus_scene::{EffectFile, nodes::Nodes};

use super::Scratch;
use crate::{
    document::{Kept, Stands},
    error::Error,
};

const NOTHING: &str = "laurus = \"scene\"\nversion = 1\n";
const PUFFS: &str = "puffs.toml";

#[test]
fn what_was_changed_in_an_effect_and_not_saved_is_taken_up_again_and_written_with_the_scene() {
    let scratch = Scratch::new("effect-left");
    let mut document = scratch.opened(NOTHING);

    let begun = EffectFile::of(Nodes::plain_effect());
    let path = document.path().with_file_name(PUFFS);
    let stands = Stands {
        file: PUFFS.to_owned(),
        path: path.clone(),
    };

    fs::write(&path, begun.written()).expect("an effect");
    document.takes_in_an_effect(&stands).expect("puffs");

    let renamed = begun
        .written()
        .replace("nodes.puffs", "nodes.clouds")
        .replace("\"puffs\"", "\"clouds\"");
    let changed = EffectFile::read(&renamed).expect("an effect");

    document.has_an_effect_say("change a node", None, PUFFS, &changed);

    let kept = Kept {
        text: document.put_into_text()().expect("a text"),
        pictures: document.changed_pictures(),
        clips: document.changed_clips(),
        materials: document.changed_materials(),
        effects: document.changed_effects(),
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

    assert_eq!(again.effect(PUFFS), Some(&changed));
    assert!(again.is_unsaved());
    assert_eq!(
        fs::read_to_string(&path).expect("a file"),
        begun.written(),
        "the file is as it was"
    );

    again.save().expect("saved");

    let written = fs::read_to_string(&path).expect("a file");

    assert_eq!(EffectFile::read(&written).expect("an effect"), changed);
    assert!(!again.is_unsaved());
}

#[test]
fn an_effect_that_makes_no_sense_any_more_is_never_written_over() {
    let scratch = Scratch::new("effect-broken");
    let mut document = scratch.opened(NOTHING);

    let path = document.path().with_file_name(PUFFS);
    let begun = EffectFile::of(Nodes::plain_effect());
    let torn = "laurus = \"effect\"\nversion = 1\n\n[nodes.";

    fs::write(&path, begun.written()).expect("an effect");
    document
        .takes_in_an_effect(&Stands {
            file: PUFFS.to_owned(),
            path: path.clone(),
        })
        .expect("puffs");
    document.has_an_effect_say("empty it", None, PUFFS, &EffectFile::of(Nodes::default()));
    fs::write(&path, torn).expect("a file");

    assert!(matches!(document.save(), Err(Error::NoEffect { .. })));
    assert!(matches!(
        document.save(),
        Err(Error::EffectOfSomebodyElse { .. })
    ));
    assert_eq!(fs::read_to_string(&path).expect("a file"), torn);
    assert!(document.is_unsaved());
}
