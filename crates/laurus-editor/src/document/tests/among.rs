use std::fs;

use laurus_scene::{Id, Place, Written};

use super::{Scratch, at, id, ids, made_to_give_way};
use crate::document::{Among, Document, Placed, Toward};

const A_SHELF: &str = "laurus = \"scene\"
version = 1

[entities.a]

[entities.b]

[entities.c]

[entities.d]

[entities.shelf]

[entities.x]
parent = \"shelf\"

[entities.y]
parent = \"shelf\"

[entities.z]
parent = \"shelf\"
";

fn stand(document: &Document, under: Option<&str>) -> String {
    let under = under.map(id);

    document
        .scene()
        .siblings(under.as_ref())
        .iter()
        .map(Id::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

fn orders(document: &Document) -> usize {
    document
        .scene()
        .entities
        .values()
        .filter(|written| written.order.is_some())
        .count()
}

fn hangs(document: &mut Document, hung: &[&str], from: Option<&str>, among: &Among) {
    let from = from.map(id);

    document.hang_placed(&ids(hung), from.as_ref(), among, Placed::WhereItStands);
}

#[test]
fn a_row_dropped_between_two_stands_there_through_undo_a_save_and_opening_it_again() {
    let scratch = Scratch::new("among-drop");
    let mut document = scratch.opened(A_SHELF);

    hangs(&mut document, &["d"], None, &Among::Before(id("b")));

    assert_eq!(stand(&document, None), "a d b c shelf");
    assert_eq!(orders(&document), 1);
    assert_eq!(document.can_undo(), Some("put in order"));

    document.undo();

    assert_eq!(stand(&document, None), "a b c d shelf");
    assert!(!document.is_unsaved());

    document.redo();
    hangs(&mut document, &["a"], Some("shelf"), &Among::After(id("y")));

    assert_eq!(stand(&document, Some("shelf")), "x y a z");
    assert_eq!(document.can_undo(), Some("hang"));

    document.save().expect("it is saved");

    let again = scratch.again();

    assert_eq!(stand(&again, None), "d b c shelf");
    assert_eq!(stand(&again, Some("shelf")), "x y a z");
    assert_eq!(again.scene(), document.scene());
}

#[test]
fn several_are_dropped_in_the_order_they_stood_in_and_last_is_past_all() {
    let scratch = Scratch::new("among-several");
    let mut document = scratch.opened(A_SHELF);

    hangs(&mut document, &["c"], None, &Among::Before(id("a")));
    hangs(
        &mut document,
        &["a", "c", "x"],
        Some("shelf"),
        &Among::Before(id("z")),
    );

    assert_eq!(stand(&document, Some("shelf")), "y c a x z");

    hangs(&mut document, &["b"], None, &Among::Last);

    assert_eq!(stand(&document, None), "d shelf b");
}

#[test]
fn what_stands_there_already_is_told_and_a_drop_there_is_no_deed() {
    let scratch = Scratch::new("among-already");
    let mut document = scratch.opened(A_SHELF);

    for (among, already) in [
        (Among::ByItsId, true),
        (Among::After(id("a")), true),
        (Among::Before(id("c")), true),
        (Among::Before(id("b")), true),
        (Among::Before(id("a")), false),
        (Among::Last, false),
    ] {
        assert_eq!(
            document.stand_already(&ids(&["b"]), None, &among),
            already,
            "{among:?}"
        );
    }

    assert!(!document.stand_already(&ids(&["b"]), Some(&id("shelf")), &Among::ByItsId));

    hangs(&mut document, &["b"], None, &Among::After(id("a")));

    assert_eq!(document.can_undo(), None);
    assert!(!document.is_unsaved());
}

#[test]
fn whatever_is_dropped_wherever_is_there_already_only_where_the_drop_changes_nothing() {
    let scratch = Scratch::new("among-everywhere");
    let mut document = scratch.opened(A_SHELF);

    hangs(&mut document, &["d"], None, &Among::Before(id("b")));
    hangs(&mut document, &["shelf"], None, &Among::Before(id("a")));

    let root = ["a", "b", "c", "d", "shelf"];
    let mut tried = [0; 2];

    for chosen in 1..1 << root.len() {
        let of: Vec<&str> = (0..root.len())
            .filter(|nth| chosen & (1 << nth) != 0)
            .map(|nth| root[nth])
            .collect();
        let beside = root
            .iter()
            .flat_map(|beside| [Among::Before(id(beside)), Among::After(id(beside))]);

        for among in beside.chain([Among::Last]) {
            let already = document.stand_already(&ids(&of), None, &among);
            let before = stand(&document, None);

            hangs(&mut document, &of, None, &among);

            let changed = stand(&document, None) != before;

            assert_eq!(already, !changed, "{of:?} {among:?} in {before}");

            if changed {
                document.undo();
            }

            tried[usize::from(changed)] += 1;
        }
    }

    assert!(tried.iter().all(|times| *times > 20), "{tried:?}");
}

#[test]
fn a_step_up_or_down_passes_one_sibling_and_stops_at_the_ends() {
    let scratch = Scratch::new("among-steps");
    let mut document = scratch.opened(A_SHELF);

    for (chosen, toward, root, shelf) in [
        (&["c"][..], Toward::TheFirst, "a c b d shelf", "x y z"),
        (&["c"], Toward::TheFirst, "c a b d shelf", "x y z"),
        (&["c", "b"], Toward::TheLast, "a c d b shelf", "x y z"),
        (&["d", "b", "x"], Toward::TheLast, "a c shelf d b", "y x z"),
        (&["shelf", "x"], Toward::TheFirst, "a shelf c d b", "y x z"),
    ] {
        document.moves_among_its_siblings(&ids(chosen), toward);

        assert_eq!(stand(&document, None), root, "{chosen:?} {toward:?}");
        assert_eq!(
            stand(&document, Some("shelf")),
            shelf,
            "{chosen:?} {toward:?}"
        );
    }

    for _ in 0..5 {
        document.undo();
    }

    assert!(!document.is_unsaved());

    document.moves_among_its_siblings(&ids(&["a"]), Toward::TheFirst);

    assert_eq!(document.can_undo(), None);
}

#[test]
fn what_is_copied_or_duplicated_keeps_its_order_and_stands_beside_what_it_was_made_of() {
    let scratch = Scratch::new("among-copied");
    let mut document = scratch.opened(A_SHELF);

    hangs(
        &mut document,
        &["z"],
        Some("shelf"),
        &Among::Before(id("x")),
    );
    hangs(&mut document, &["d"], None, &Among::Before(id("b")));

    let whole = document.copied(&ids(&["shelf"])).expect("text");
    let rows = document.copied(&ids(&["x", "z"])).expect("text");

    let other = Scratch::new("among-pasted");
    let mut into = other.opened("laurus = \"scene\"\nversion = 1\n[entities.x]\n");

    into.paste(&whole).expect("entities");

    assert_eq!(stand(&into, Some("shelf")), "z x-2 y");

    into.paste(&rows).expect("entities");

    let root = stand(&into, None);
    let place_of = |held: &str| {
        root.split(' ')
            .position(|found| found == held)
            .unwrap_or_else(|| panic!("{held} is not in {root}"))
    };

    assert!(place_of("z-2") < place_of("x-3"), "{root}");

    document.duplicate(&ids(&["d", "shelf"]));

    assert_eq!(stand(&document, None), "a d d-2 b c shelf shelf-2");
    assert_eq!(stand(&document, Some("shelf-2")), "z-2 x-2 y-2");
}

#[test]
fn another_id_leaves_every_row_where_it_stood() {
    let scratch = Scratch::new("among-renamed");
    let mut document = scratch.opened(A_SHELF);

    document.calls(&id("a"), &id("m"));

    assert_eq!(stand(&document, None), "b c d m shelf");
    assert_eq!(orders(&document), 0);

    document.undo();
    hangs(&mut document, &["d"], None, &Among::Before(id("b")));
    document.calls(&id("a"), &id("zebra"));
    document.calls(&id("d"), &id("lamp"));

    assert_eq!(stand(&document, None), "zebra lamp b c shelf");
}

#[test]
fn a_prefab_keeps_the_order_it_was_made_with_and_stands_where_what_it_took_stood() {
    let scratch = Scratch::new("among-prefab");
    let mut document = scratch.opened(A_SHELF);

    hangs(
        &mut document,
        &["z"],
        Some("shelf"),
        &Among::Before(id("x")),
    );
    hangs(&mut document, &["shelf"], None, &Among::Before(id("b")));

    let (placed, _) =
        made_to_give_way(&scratch, &mut document, &["shelf"], "rack.toml").expect("given way");

    assert_eq!(placed, id("rack"));
    assert_eq!(stand(&document, None), "a rack b c d");
    assert_eq!(stand(&document, Some("rack/shelf")), "rack/z rack/x rack/y");

    let another = document
        .place_under("rack.toml", &at(3.0), None, &Among::After(id("c")))
        .expect("a prefab")
        .expect("an id");

    hangs(
        &mut document,
        &["rack-2/y"],
        Some("rack-2/shelf"),
        &Among::Before(id("rack-2/z")),
    );
    document.duplicate(&ids(&["rack-2"]));
    document.calls(&another, &id("stand"));

    assert_eq!(stand(&document, Some("rack/shelf")), "rack/z rack/x rack/y");
    assert_eq!(
        stand(&document, Some("stand/shelf")),
        "stand/y stand/z stand/x"
    );
    assert_eq!(
        stand(&document, Some("rack-3/shelf")),
        "rack-3/y rack-3/z rack-3/x"
    );
    assert_eq!(stand(&document, None), "a rack b c stand rack-3 d");

    document.save().expect("it is saved");

    assert_eq!(scratch.again().scene(), document.scene());
}

#[test]
fn what_is_added_at_a_place_is_one_deed_with_it() {
    let scratch = Scratch::new("among-added");
    let mut document = scratch.opened(A_SHELF);

    let written = Written::default().with(&Place::default());

    document.add("stone", written, &Among::Before(id("a")));

    assert_eq!(stand(&document, None), "stone a b c d shelf");

    document.undo();

    assert_eq!(stand(&document, None), "a b c d shelf");
    assert!(!document.is_unsaved());
}

#[test]
fn a_scene_from_before_there_were_orders_is_saved_word_for_word_as_it_was() {
    let scratch = Scratch::new("among-older");
    let mut document = scratch.opened(A_SHELF);

    hangs(&mut document, &["d"], None, &Among::Before(id("a")));
    document.save().expect("it is saved");

    let ordered = fs::read_to_string(document.path()).expect("the scene");
    let added: Vec<&str> = ordered
        .lines()
        .filter(|line| !A_SHELF.lines().any(|before| before == *line))
        .collect();

    assert_eq!(added.len(), 1, "{ordered}");
    assert!(added[0].starts_with("order = "), "{ordered}");

    document.undo();
    document.save().expect("it is saved");

    assert_eq!(
        fs::read_to_string(document.path()).expect("the scene"),
        A_SHELF
    );
}

const A_LIST: &str = "laurus = \"scene\"
version = 1

[entities.list]
panel = {}

[entities.a]
parent = \"list\"
panel.rank = 1

[entities.b]
parent = \"list\"
panel.rank = 2

[entities.c]
parent = \"list\"
panel.rank = 3

[entities.light]
parent = \"list\"

[entities.plain]
panel = {}

[entities.other]
panel = {}
";

fn rank(document: &Document, of: &str) -> f64 {
    document.scene().entities[&id(of)].parts["panel"]
        .get("rank")
        .map_or(0.0, |rank| {
            rank.as_float()
                .or_else(|| rank.as_integer().map(|rank| rank as f64))
                .expect("a number")
        })
}

fn on_the_screen(document: &Document, under: Option<&str>) -> String {
    let under = under.map(id);
    let mut panels: Vec<Id> = document
        .scene()
        .siblings(under.as_ref())
        .into_iter()
        .filter(|id| document.scene().entities[id].parts.contains_key("panel"))
        .collect();

    panels.sort_by(|one, other| {
        rank(document, one.as_str()).total_cmp(&rank(document, other.as_str()))
    });

    panels.iter().map(Id::as_str).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_panel_with_a_rank_stands_on_the_screen_where_it_is_put_in_the_tree() {
    let scratch = Scratch::new("among-ranks");
    let mut document = scratch.opened(A_LIST);

    for (moved, among, shown) in [
        (&["c"][..], Among::Before(id("a")), "c a b"),
        (&["c"], Among::After(id("a")), "a c b"),
        (&["a"], Among::Last, "c b a"),
        (&["plain"], Among::After(id("c")), "c plain b a"),
        (&["a", "b"], Among::Before(id("c")), "b a c plain"),
        (&["plain"], Among::After(id("light")), "b a c plain"),
    ] {
        hangs(&mut document, moved, Some("list"), &among);

        assert_eq!(
            on_the_screen(&document, Some("list")),
            shown,
            "{moved:?} {among:?}"
        );
    }

    hangs(&mut document, &["c"], None, &Among::After(id("list")));

    assert_eq!(on_the_screen(&document, None), "list c other");
    assert!(
        document.scene().entities[&id("c")].parts["panel"]
            .get("rank")
            .is_none()
    );

    for _ in 0..7 {
        document.undo();
    }

    assert!(!document.is_unsaved());
}

#[test]
fn a_step_past_a_panel_with_a_rank_passes_it_on_the_screen_too() {
    let scratch = Scratch::new("among-ranked-steps");
    let mut document = scratch.opened(A_LIST);

    for (moved, toward, shown) in [
        (&["c"][..], Toward::TheFirst, "a c b"),
        (&["c"], Toward::TheFirst, "c a b"),
        (&["c"], Toward::TheLast, "a c b"),
        (&["b"], Toward::TheLast, "a c b"),
        (&["a", "c"], Toward::TheLast, "a c b"),
        (&["a", "c"], Toward::TheLast, "b a c"),
    ] {
        document.moves_among_its_siblings(&ids(moved), toward);

        assert_eq!(
            on_the_screen(&document, Some("list")),
            shown,
            "{moved:?} {toward:?}"
        );
    }
}

#[test]
fn a_panel_a_rank_keeps_from_where_the_tree_shows_it_is_not_there_already() {
    let scratch = Scratch::new("among-ranks-apart");
    let mut document = scratch.opened(&A_LIST.replace("rank = 1", "rank = 9"));

    assert_eq!(stand(&document, Some("list")), "a b c light");
    assert_eq!(on_the_screen(&document, Some("list")), "b c a");

    let before_b = Among::Before(id("b"));

    assert!(!document.stand_already(&ids(&["a"]), Some(&id("list")), &before_b));

    hangs(&mut document, &["a"], Some("list"), &before_b);

    assert_eq!(on_the_screen(&document, Some("list")), "a b c");
    assert!(document.stand_already(&ids(&["a"]), Some(&id("list")), &before_b));
}

#[test]
fn a_panel_dropped_onto_another_stands_on_the_screen_where_the_tree_shows_it() {
    let scratch = Scratch::new("among-dropped");
    let mut document = scratch.opened(&format!(
        "{A_LIST}
[entities.bar]
parent = \"plain\"
panel.rank = 7

[entities.zone]
parent = \"plain\"
panel.rank = -4
"
    ));

    document.hang(&ids(&["bar"]), Some(&id("list")));

    assert_eq!(stand(&document, Some("list")), "a b bar c light");
    assert_eq!(on_the_screen(&document, Some("list")), "a b bar c");
    assert_eq!(rank(&document, "bar"), 2.0);

    document.hang(&ids(&["a", "c", "zone"]), Some(&id("other")));

    assert_eq!(
        rank(&document, "zone"),
        -4.0,
        "nothing is there to stand by"
    );
    assert_eq!(rank(&document, "a"), 1.0);

    document.hang(&ids(&["b"]), Some(&id("other")));

    assert_eq!(stand(&document, Some("other")), "a b c zone");
    assert_eq!(on_the_screen(&document, Some("other")), "zone a b c");
    assert_eq!(rank(&document, "b"), 1.0);

    for _ in 0..3 {
        document.undo();
    }

    assert!(!document.is_unsaved());
}
