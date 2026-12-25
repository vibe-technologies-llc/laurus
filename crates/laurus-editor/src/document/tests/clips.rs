use std::{fs, path::PathBuf, sync::Arc};

use laurus_scene::{Channel, MadeClip};

use super::{Hand, STREET, Scratch};
use crate::{
    clipping::{adds_a_mark, sets_a_key, sets_a_weight, swaps_a_picture, swaps_an_order},
    document::{Among, Document, Kept},
    error::Error,
};

const FILE: &str = "fox.clips/leap.toml";
const ARM: &str = "left arm";

fn path_of(scratch: &Scratch) -> PathBuf {
    scratch.0.join("fox.clips").join("leap.toml")
}

fn turned(clip: &MadeClip, degrees: f64) -> Arc<MadeClip> {
    let mut turned = clip.clone();

    sets_a_key(&mut turned, (ARM, Channel::Turn), 0.5, [0.0, 0.0, degrees]);

    Arc::new(turned)
}

fn becomes(document: &mut Document, hand: Option<Hand>, clip: Option<Arc<MadeClip>>) {
    document.edit("change a clip", hand, |editing| editing.clip(FILE, clip));
}

fn on_disk(scratch: &Scratch) -> MadeClip {
    MadeClip::read(&fs::read_to_string(path_of(scratch)).expect("the clip")).expect("a clip")
}

fn with_one_written(named: &str) -> (Scratch, Document, MadeClip) {
    let scratch = Scratch::new(named);
    let clip = MadeClip::from_a_clip("walk");
    let path = path_of(&scratch);

    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
    fs::write(&path, clip.written()).expect("a clip");

    let mut document = scratch.opened(STREET);

    document.takes_in_a_clip(FILE, &path).expect("it is read");

    (scratch, document, clip)
}

#[test]
fn a_clip_begun_is_written_beside_its_model_when_the_scene_is_saved_and_gone_when_undone() {
    let scratch = Scratch::new("clip-begun");
    let mut document = scratch.opened(STREET);
    let begun = Arc::new(MadeClip::from_nothing(1.0));

    document
        .takes_in_a_clip(FILE, &path_of(&scratch))
        .expect("nothing is there yet");

    assert!(document.clips_held_over().is_empty());

    becomes(&mut document, None, Some(Arc::clone(&begun)));

    assert!(document.is_unsaved());
    assert!(!path_of(&scratch).exists());
    assert_eq!(
        document.clips_held_over()["fox.clips"]["leap"],
        Some(Arc::clone(&begun))
    );

    document.save().expect("it is saved");

    assert!(!document.is_unsaved());
    assert_eq!(on_disk(&scratch), *begun);

    document.undo();

    assert!(document.is_unsaved());
    assert_eq!(document.clips_held_over()["fox.clips"]["leap"], None);

    document.save().expect("it is saved");

    assert!(!scratch.0.join("fox.clips").exists());

    document.redo();
    document.save().expect("it is saved");

    assert_eq!(on_disk(&scratch), *begun);
}

#[test]
fn what_a_hand_changes_of_a_clip_is_undone_at_once_and_done_again() {
    let (_scratch, mut document, clip) = with_one_written("clip-hand");

    for degrees in 1..20 {
        becomes(
            &mut document,
            Some(Hand(3)),
            Some(turned(&clip, f64::from(degrees))),
        );
    }

    let after = document.clip(FILE).cloned();

    assert_eq!(after, Some(turned(&clip, 19.0)));

    document.undo();

    assert_eq!(document.clip(FILE).map(|clip| &**clip), Some(&clip));
    assert_eq!(document.can_undo(), None);
    assert!(!document.is_unsaved());

    document.redo();

    assert_eq!(document.clip(FILE).cloned(), after);
}

#[test]
fn a_clip_and_what_was_done_to_the_scene_are_undone_in_the_order_they_were_done() {
    let (_scratch, mut document, clip) = with_one_written("clip-order");
    let street = document.scene().clone();

    becomes(&mut document, None, Some(turned(&clip, 5.0)));
    document.add("wall", laurus_scene::Written::default(), &Among::ByItsId);
    document.undo();

    assert_eq!(document.scene(), &street);
    assert_eq!(document.clip(FILE).cloned(), Some(turned(&clip, 5.0)));

    document.undo();

    assert_eq!(document.clip(FILE).map(|clip| &**clip), Some(&clip));
}

#[test]
fn what_was_written_elsewhere_of_a_clip_is_taken_up_beside_what_was_changed_here() {
    let (scratch, mut document, clip) = with_one_written("clip-elsewhere");
    let mut theirs = clip.clone();

    adds_a_mark(&mut theirs, 0.25);
    fs::write(path_of(&scratch), theirs.written()).expect("written elsewhere");
    document.follows_its_clips().expect("it is read");

    assert!(!document.is_unsaved());
    assert_eq!(document.clip(FILE).map(|clip| &**clip), Some(&theirs));

    becomes(&mut document, None, Some(turned(&theirs, 40.0)));

    let mut again = theirs.clone();

    again.joins_over = 0.25;
    fs::write(path_of(&scratch), again.written()).expect("written elsewhere");
    document.save().expect("it is saved");

    assert_eq!(on_disk(&scratch), *turned(&again, 40.0));
}

#[test]
fn pieces_swapped_here_and_elsewhere_are_both_kept() {
    let (scratch, mut document, clip) = with_one_written("clip-pieces");
    let with_the_hand = |clip: &MadeClip| {
        let mut swapped = clip.clone();

        swaps_a_picture(&mut swapped, "hand", 0.5, "open");
        swapped
    };
    let mut theirs = clip.clone();

    swaps_an_order(&mut theirs, "head", 0.25, 7);
    becomes(&mut document, None, Some(Arc::new(with_the_hand(&clip))));
    fs::write(path_of(&scratch), theirs.written()).expect("written elsewhere");
    document.save().expect("it is saved");

    assert_eq!(on_disk(&scratch), with_the_hand(&theirs));
}

#[test]
fn a_broken_clip_is_not_taken_in_and_one_broken_elsewhere_keeps_the_scene_from_being_saved() {
    let (scratch, mut document, clip) = with_one_written("clip-broken");

    becomes(&mut document, None, Some(turned(&clip, 5.0)));
    fs::write(
        path_of(&scratch),
        "laurus = \"clip\"\nversion = 1\nlasts = -3\n",
    )
    .expect("written");

    let refused = document.save();

    assert!(matches!(refused, Err(Error::Runtime { .. })), "{refused:?}");
    assert!(document.is_unsaved());

    let mut other = scratch.opened(STREET);

    let taken_in = other.takes_in_a_clip(FILE, &path_of(&scratch));

    assert!(
        matches!(taken_in, Err(Error::Runtime { .. })),
        "{taken_in:?}"
    );
    assert_eq!(other.clip(FILE), None);
}

#[test]
fn a_clip_left_unsaved_by_a_crash_is_taken_up_again() {
    let (scratch, mut document, clip) = with_one_written("clip-left");

    becomes(&mut document, None, Some(turned(&clip, 12.0)));

    let kept = Kept {
        text: document.put_into_text()().expect("a scene"),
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

    assert!(again.is_unsaved());
    assert_eq!(again.clip(FILE).cloned(), Some(turned(&clip, 12.0)));

    again.save().expect("it is saved");

    assert_eq!(on_disk(&scratch), *turned(&clip, 12.0));
}

#[test]
fn shapes_keyed_here_and_elsewhere_are_both_kept_and_undone() {
    let (scratch, mut document, clip) = with_one_written("clip-shapes");
    let smiling = |clip: &MadeClip| {
        let mut smiling = clip.clone();

        sets_a_weight(&mut smiling, "smile", 0.5, 1.0);
        smiling
    };
    let mut theirs = clip.clone();

    sets_a_weight(&mut theirs, "blink", 0.25, 1.0);
    becomes(&mut document, None, Some(Arc::new(smiling(&clip))));
    document.undo();

    assert_eq!(document.clip(FILE).map(|clip| &**clip), Some(&clip));

    document.redo();
    fs::write(path_of(&scratch), theirs.written()).expect("written elsewhere");
    document.save().expect("it is saved");

    assert_eq!(on_disk(&scratch), smiling(&theirs));
}
