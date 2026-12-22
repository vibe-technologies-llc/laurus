use std::collections::BTreeSet;

use laurus_runtime::{Lane, Moment};
use laurus_scene::{Id, Place, Value, Written};

use super::AtTheMoment;
use crate::{
    document::{Document, Hand},
    graphing::tests::Scratch,
};

const SLIDES: &str = "laurus = \"scene\"
version = 1

[wind]
speed = 1.0

[entities.slides]
cutscene = { lasts = 10.0 }

[entities.crate]
place = { at = [1.0, 0.0, 0.0], bearing = 10.0 }

[entities.beside]
place = { at = [5.0, 0.0, 0.0], bearing = 20.0 }

[entities.goes]
parent = \"slides\"
lane = { of = \"crate\", sets = \"place.at\", keys = \"0 0 0 0 in-out\\n8 8 0 0\" }

[entities.spins]
parent = \"slides\"
lane = { of = \"crate\", sets = \"place.bearing\", keys = \"6 0\\n8 720\" }

[entities.blows]
parent = \"slides\"
lane = { sets = \"wind.speed\", keys = \"0 2\\n8 6\" }
";
const HAND: Hand = Hand(7);

fn id(word: &str) -> Id {
    Id::new(word).expect("an id")
}

fn chosen(words: &[&str]) -> BTreeSet<Id> {
    words.iter().copied().map(id).collect()
}

fn at_four_seconds(document: &Document, chosen: &BTreeSet<Id>) -> AtTheMoment {
    let moment = Moment {
        cutscene: id("slides"),
        seconds: 4.0,
        goes: false,
        is_looked_through: false,
    };

    AtTheMoment::of(document, &moment, chosen)
}

fn keys_of(document: &Document, lane: &str) -> String {
    document.scene().entities[&id(lane)]
        .part::<Lane>()
        .expect("a lane")
        .keys
}

fn place_of(document: &Document, word: &str) -> Place {
    document.scene().entities[&id(word)]
        .part::<Place>()
        .expect("a place")
}

#[test]
fn a_place_is_shown_as_its_lanes_have_it_and_what_is_typed_is_a_key_of_them() {
    let scratch = Scratch::new("typed");
    let mut document = scratch.opened(SLIDES);

    let of = chosen(&["crate"]);
    let before = document.scene().clone();
    let moment = at_four_seconds(&document, &of);

    let shown = moment.as_it_has(
        &document,
        of.first(),
        &document.scene().entities[&id("crate")].parts,
    );
    let place: Place = Written {
        parts: shown,
        ..Written::default()
    }
    .part()
    .expect("a place");

    assert_eq!((place.at, place.bearing), ([4.0, 0.0, 0.0], 10.0));
    assert_eq!(moment.lane_of("place", "at"), Some(&id("goes")));
    assert_eq!(moment.lane_of("place", "scale"), None);
    assert_eq!(moment.lane_of("wind", "speed"), None);

    let typed = |document: &mut Document, field: &str, value: Value| {
        moment.is_typed(document, &of, ("place", field, &value), (4.0, HAND))
    };

    assert!(typed(&mut document, "at", Value::Three([3.0, 1.0, 0.0])));
    assert!(!typed(&mut document, "scale", Value::Number(2.0)));
    assert_eq!(
        keys_of(&document, "goes"),
        "0 0 0 0 in-out\n4 3 1 0 in-out\n8 8 0 0\n"
    );
    assert_eq!(place_of(&document, "crate").at, [1.0, 0.0, 0.0]);
    assert_eq!(document.can_undo(), Some("set a key"));

    document.undo();

    assert_eq!(document.scene(), &before);
}

#[test]
fn of_several_typed_into_those_a_lane_moves_are_keyed_and_the_others_say_it() {
    let scratch = Scratch::new("typed-several");
    let mut document = scratch.opened(SLIDES);

    let of = chosen(&["beside", "crate"]);
    let before = document.scene().clone();
    let moment = at_four_seconds(&document, &of);

    assert!(moment.is_typed(
        &mut document,
        &of,
        ("place", "bearing", &Value::Number(90.0)),
        (4.0, HAND)
    ));
    assert_eq!(keys_of(&document, "spins"), "4 90\n6 0\n8 720\n");
    assert_eq!(place_of(&document, "crate").bearing, 10.0);
    assert_eq!(place_of(&document, "beside").bearing, 90.0);

    document.undo();

    assert_eq!(document.scene(), &before);
}

#[test]
fn a_lane_of_the_scene_as_a_whole_is_keyed_where_nothing_is_chosen() {
    let scratch = Scratch::new("typed-whole");
    let mut document = scratch.opened(SLIDES);

    let nothing = BTreeSet::new();
    let moment = at_four_seconds(&document, &nothing);

    assert_eq!(moment.lane_of("wind", "speed"), Some(&id("blows")));
    assert!(moment.is_typed(
        &mut document,
        &nothing,
        ("wind", "speed", &Value::Number(3.0)),
        (4.0, HAND)
    ));
    assert_eq!(keys_of(&document, "blows"), "0 2\n4 3\n8 6\n");

    let of_another = at_four_seconds(&document, &chosen(&["beside"]));

    assert!(of_another.drives_nothing());
}
