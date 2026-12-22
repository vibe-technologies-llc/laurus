use laurus_runtime::{Lane, Moment};
use laurus_scene::{Id, Place, Standing};

use super::Keying;
use crate::{
    document::{Document, Hand, Stood},
    graphing::tests::Scratch,
    handles::Grip,
};

const SLIDES: &str = "laurus = \"scene\"
version = 1

[entities.slides]
cutscene = { lasts = 10.0 }

[entities.crate]
place = { at = [1.0, 0.0, 0.0], bearing = 10.0 }

[entities.beside]
place.at = [5.0, 0.0, 0.0]

[entities.goes]
parent = \"slides\"
lane = { of = \"crate\", sets = \"place.at\", keys = \"0 0 0 0 in-out\\n8 8 0 0\" }

[entities.spins]
parent = \"slides\"
lane = { of = \"crate\", sets = \"place.bearing\", keys = \"0 0\\n8 720\" }
";
const HAND: Hand = Hand(7);

fn id(word: &str) -> Id {
    Id::new(word).expect("an id")
}

fn standing(at: [f64; 3], bearing: f32) -> Standing {
    Standing::default().with(&Place {
        at,
        bearing,
        ..Place::default()
    })
}

fn stood(word: &str, at: [f64; 3], bearing: f32) -> Stood {
    Stood {
        id: id(word),
        under: Standing::default(),
        at: standing(at, bearing),
    }
}

fn at_four_seconds(document: &Document, grip: Grip, things: &[Stood]) -> Keying {
    let moment = Moment {
        cutscene: id("slides"),
        seconds: 4.0,
        goes: false,
        is_looked_through: false,
    };

    Keying::begins(document, &moment, grip, things)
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
fn what_a_lane_drives_is_keyed_where_it_is_put_and_the_scene_keeps_what_it_says() {
    let scratch = Scratch::new("keyed");
    let mut document = scratch.opened(SLIDES);

    let before = document.scene().clone();

    let there = [stood("crate", [4.0, 0.0, 0.0], 0.0)];
    let keying = at_four_seconds(&document, Grip::Along(1), &there);

    for metres in [0.5, 1.0, 1.5] {
        keying.stands(
            &mut document,
            HAND,
            &[stood("crate", [4.0, metres, 0.0], 0.0)],
        );
    }

    assert_eq!(
        keys_of(&document, "goes"),
        "0 0 0 0 in-out\n4 4 1.5 0 in-out\n8 8 0 0\n"
    );
    assert_eq!(
        document.scene().entities[&id("crate")],
        before.entities[&id("crate")]
    );
    assert_eq!(document.can_undo(), Some("set a key"));

    document.undo();

    assert_eq!(document.scene(), &before);
    assert_eq!(document.can_undo(), None);
}

#[test]
fn a_turn_is_keyed_the_short_way_from_what_the_lane_said_and_put_back_leaves_no_key() {
    let scratch = Scratch::new("turned");
    let mut document = scratch.opened(SLIDES);

    let before = document.scene().clone();

    let there = [stood("crate", [4.0, 0.0, 0.0], 360.0)];
    let keying = at_four_seconds(&document, Grip::Around(1), &there);

    keying.stands(
        &mut document,
        HAND,
        &[stood("crate", [4.0, 0.0, 0.0], -30.0)],
    );

    assert_eq!(keys_of(&document, "spins"), "0 0\n4 330\n8 720\n");
    assert_eq!(document.can_undo(), Some("set a key"));

    keying.stands(&mut document, HAND, &there);

    assert_eq!(document.scene(), &before);
}

#[test]
fn what_no_lane_drives_is_moved_in_the_scene_by_as_much_as_it_was_dragged() {
    let scratch = Scratch::new("unled");
    let mut document = scratch.opened(SLIDES);

    let there = [
        stood("beside", [6.0, 0.0, 0.0], 0.0),
        stood("crate", [4.0, 0.0, 0.0], 0.0),
    ];
    let keying = at_four_seconds(&document, Grip::Across(1), &there);

    keying.stands(
        &mut document,
        HAND,
        &[
            stood("beside", [6.0, 0.0, 2.0], 0.0),
            stood("crate", [4.0, 0.0, 2.0], 0.0),
        ],
    );

    assert_eq!(place_of(&document, "beside").at, [5.0, 0.0, 2.0]);
    assert_eq!(place_of(&document, "crate").at, [1.0, 0.0, 0.0]);
    assert!(keys_of(&document, "goes").contains("\n4 4 0 2 in-out\n"));
    assert_eq!(document.can_undo(), Some("set a key"));

    document.undo();

    let alone = [stood("beside", [6.0, 0.0, 0.0], 0.0)];
    let keying = at_four_seconds(&document, Grip::Across(1), &alone);

    keying.stands(
        &mut document,
        HAND,
        &[stood("beside", [6.0, 1.0, 0.0], 0.0)],
    );

    assert_eq!(document.can_undo(), Some("move"));
}
