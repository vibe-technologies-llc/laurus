use std::{collections::BTreeSet, fs};

use laurus_fuzz::Scratch as FuzzScratch;
use laurus_runtime::Folders;
use laurus_scene::Id;

use super::{KeptBack, Stays};
use crate::{bench::Bench, document::Document, graphing::tests::Scratch, log::Messages};

const HOUSE: &str = "laurus = \"scene\"
version = 1

[entities.house]
name = \"House\"
place.at = [0.0, 0.0, 0.0]

[entities.door]
parent = \"house\"
place.at = [1.0, 0.0, 0.0]

[entities.handle]
parent = \"door\"
place.at = [0.0, 1.0, 0.0]

[entities.tree]
place.at = [4.0, 0.0, 0.0]
";

fn id(word: &str) -> Id {
    Id::new(word).expect("an id")
}

fn ids(words: &[&str]) -> BTreeSet<Id> {
    words.iter().map(|word| id(word)).collect()
}

fn a_bench_with(document: Document, named: &str) -> (FuzzScratch, Bench) {
    let scratch = FuzzScratch::named(&format!("laurus-editor-kept-{named}"));
    let folder = scratch.folder();
    let folders = Folders {
        sources: folder.to_path_buf(),
        library: folder.to_path_buf(),
        settings: folder.to_path_buf(),
        saves: folder.to_path_buf(),
        upscalers: folder.to_path_buf(),
        packs: folder.join("packs"),
    };
    let mut bench = Bench::new(Messages::default(), folders);

    bench.document = Some(document);
    (scratch, bench)
}

fn document_of(bench: &mut Bench) -> &mut Document {
    bench.document.as_mut().expect("a document")
}

#[test]
fn what_hangs_from_a_hidden_or_held_entity_is_so_too() {
    let scratch = Scratch::new("kept-hangs");
    let document = scratch.opened(HOUSE);
    let mut kept = KeptBack::default();

    kept.turns_hidden(&ids(&["door"]));
    kept.turns_held(&ids(&["house"]));

    assert!(kept.hides(&document, &id("door")));
    assert!(kept.hides(&document, &id("handle")));
    assert!(!kept.hides(&document, &id("house")));
    assert!(!kept.hides(&document, &id("tree")));
    assert!(kept.holds(&document, &id("handle")));
    assert!(!kept.holds(&document, &id("tree")));

    kept.turns_hidden(&ids(&["door"]));

    assert!(!kept.hides(&document, &id("handle")));
}

#[test]
fn turning_several_where_only_some_are_hidden_hides_them_all() {
    let mut kept = KeptBack::default();

    kept.turns_hidden(&ids(&["door"]));
    kept.turns_hidden(&ids(&["door", "tree"]));

    assert_eq!(kept.hidden, ids(&["door", "tree"]));

    kept.turns_hidden(&ids(&["door", "tree"]));

    assert!(kept.hidden.is_empty());
}

#[test]
fn held_and_hidden_things_are_passed_over_by_what_moves_and_it_is_said_why() {
    let scratch = Scratch::new("kept-moves");
    let document = scratch.opened(HOUSE);
    let mut kept = KeptBack::default();

    kept.turns_held(&ids(&["house"]));

    let (movable, stays) = kept.movable(&document, [id("handle"), id("tree")]);

    assert_eq!(movable, vec![id("tree")]);
    assert_eq!(
        stays,
        Some(Stays::Held {
            named: "handle".to_owned()
        })
    );

    kept.turns_hidden(&ids(&["house"]));

    assert_eq!(
        kept.why_it_stays(&document, &id("house")),
        Some(Stays::Hidden {
            named: "House".to_owned()
        })
    );
}

#[test]
fn what_is_kept_back_follows_a_rename_and_its_undo_and_goes_with_what_is_removed() {
    let scratch = Scratch::new("kept-renamed");
    let (_bench_scratch, mut bench) = a_bench_with(scratch.opened(HOUSE), "renamed");

    bench.kept_back.turns_hidden(&ids(&["door"]));
    bench.kept_back.turns_held(&ids(&["tree"]));

    bench.calls(&id("door"), &id("gate"), None);

    assert_eq!(bench.kept_back.hidden, ids(&["gate"]));

    document_of(&mut bench).undo();
    bench.lets_go_of_what_is_gone();

    assert_eq!(bench.kept_back.hidden, ids(&["door"]));

    document_of(&mut bench).delete(&ids(&["tree"]));
    bench.lets_go_of_what_is_gone();

    assert!(bench.kept_back.held.is_empty());
}

#[test]
fn putting_a_scene_away_keeps_nothing_back_in_the_next() {
    let scratch = Scratch::new("kept-away");
    let (_bench_scratch, mut bench) = a_bench_with(scratch.opened(HOUSE), "away");

    bench.kept_back.turns_hidden(&ids(&["door"]));
    bench.kept_back.turns_held(&ids(&["tree"]));
    bench.puts_away();

    assert_eq!(bench.kept_back, KeptBack::default());
}

#[test]
fn the_stage_is_handed_no_hidden_entity_until_it_is_played() {
    let scratch = Scratch::new("kept-handed");
    let mut document = scratch.opened(HOUSE);
    let mut kept = KeptBack::default();

    assert!(kept.hands_over(&mut document, true).is_none());

    kept.turns_hidden(&ids(&["door"]));

    let (partly, changed) = kept.hands_over(&mut document, true).expect("a change");
    let partly = partly.expect("a scene short of what is hidden");

    assert_eq!(changed.entities, ids(&["door", "handle"]));
    assert!(partly.entities.is_empty());
    assert!(kept.hands_over(&mut document, true).is_none());

    let (whole, changed) = kept.hands_over(&mut document, false).expect("a change");

    assert_eq!(changed.entities, ids(&["door", "handle"]));
    assert!(whole.is_none());
    assert_eq!(document.scene().entities.len(), 4);
}

#[test]
fn a_scene_with_hidden_things_is_saved_as_the_same_text() {
    let saved_with = |named: &str, hides: bool| {
        let scratch = Scratch::new(named);
        let mut document = scratch.opened(HOUSE);
        let mut kept = KeptBack::default();

        if hides {
            kept.turns_hidden(&ids(&["house"]));
            kept.turns_held(&ids(&["tree"]));
        }

        kept.hands_over(&mut document, true);

        assert!(!document.is_unsaved());

        document.delete(&ids(&["tree"]));
        kept.hands_over(&mut document, true);
        document.save().expect("saved");

        fs::read_to_string(document.path()).expect("the scene")
    };

    assert_eq!(
        saved_with("kept-saved-hidden", true),
        saved_with("kept-saved-seen", false)
    );
}

#[test]
fn a_held_wall_has_no_doorway_cut_through_it() {
    let scratch = Scratch::new("kept-wall");
    let document = scratch.opened(
        "laurus = \"scene\"
version = 1

[entities.wall]
place.at = [0.0, 0.0, 0.0]
block.size = [4.0, 2.5, 0.25]
",
    );
    let (_bench_scratch, mut bench) = a_bench_with(document, "wall");

    bench.choose(&id("wall"), false);
    bench.kept_back.turns_held(&ids(&["wall"]));
    bench.cuts_a_doorway();

    assert_eq!(document_of(&mut bench).scene().entities.len(), 1);

    bench.kept_back.turns_held(&ids(&["wall"]));
    bench.cuts_a_doorway();

    assert_eq!(document_of(&mut bench).scene().entities.len(), 2);
}
