use glam::{DVec3, Vec3};
use laurus_fuzz::Scratch as FuzzScratch;
use laurus_runtime::Folders;
use laurus_scene::{Decal, Id, Place, Standing};

use super::writes_what_stands_in_the_game;
use crate::{
    bench::Bench,
    bringing::{Beneath, Landing},
    document::{Document, Hand, Stood},
    files::{Found, Kind},
    graphing::tests::Scratch,
    log::Messages,
};

const STREET: &str = "laurus = \"scene\"
version = 1

[entities.post]
place.at = [1.0, 0.0, 0.0]

[entities.lamp]
parent = \"post\"
place.at = [0.0, 2.0, 0.0]
";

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

fn place_of(document: &Document, word: &str) -> Place {
    document.scene().entities[&id(word)]
        .part::<Place>()
        .expect("a place")
}

fn is_near(at: [f64; 3], to: [f64; 3]) {
    assert!(
        DVec3::from(at).distance(DVec3::from(to)) < 1e-3,
        "{at:?} is not {to:?}"
    );
}

fn moves(document: &mut Document, under: Standing, from: DVec3, to: DVec3) {
    let stood = Stood {
        id: id("lamp"),
        under,
        at: Standing {
            at: from,
            turned: under.turned,
        },
    };
    let moved = Stood {
        at: Standing {
            at: to,
            turned: under.turned,
        },
        ..stood.clone()
    };

    writes_what_stands_in_the_game(document, ("move", Hand(1)), &[stood], &[moved]);
}

#[test]
fn what_hangs_from_a_moved_thing_is_written_against_where_the_game_has_it() {
    let scratch = Scratch::new("in-the-game-moved");
    let mut document = scratch.opened(STREET);

    let under = standing([11.0, 0.0, 0.0], 0.0);

    moves(
        &mut document,
        under,
        DVec3::new(11.0, 2.0, 0.0),
        DVec3::new(12.0, 2.0, 0.0),
    );

    is_near(place_of(&document, "lamp").at, [1.0, 2.0, 0.0]);
    is_near(place_of(&document, "post").at, [1.0, 0.0, 0.0]);
}

#[test]
fn what_hangs_from_a_turned_thing_is_written_in_the_turned_axes() {
    let scratch = Scratch::new("in-the-game-turned");
    let mut document = scratch.opened(STREET);

    let under = standing([1.0, 0.0, 0.0], 90.0);

    moves(
        &mut document,
        under,
        DVec3::new(1.0, 2.0, 0.0),
        DVec3::new(1.0, 2.0, 3.0),
    );

    is_near(place_of(&document, "lamp").at, [3.0, 2.0, 0.0]);
}

#[test]
fn what_is_left_where_the_game_has_it_is_not_written() {
    let scratch = Scratch::new("in-the-game-still");
    let mut document = scratch.opened(STREET);

    let under = standing([11.0, 0.0, 0.0], 45.0);
    let at = DVec3::new(11.0, 2.0, 0.0);

    moves(&mut document, under, at, at);

    assert_eq!(document.can_undo(), None);
}

#[test]
fn a_mark_laid_on_a_moved_thing_hangs_where_it_was_let_go() {
    let scratch = Scratch::new("in-the-game-mark");
    let bench_scratch = FuzzScratch::named("laurus-editor-in-the-game");
    let folder = bench_scratch.folder();
    let folders = Folders {
        sources: folder.to_path_buf(),
        library: folder.to_path_buf(),
        settings: folder.to_path_buf(),
        saves: folder.to_path_buf(),
        upscalers: folder.to_path_buf(),
        packs: folder.join("packs"),
    };
    let mut bench = Bench::new(Messages::default(), folders);

    bench.document = Some(scratch.opened(STREET));

    let found = Found {
        kind: Kind::Picture,
        file: "moss.png".to_owned(),
    };
    let under = standing([11.0, 0.0, 0.0], 90.0);

    bench.place(
        &found,
        Landing {
            at: [11.0, 1.0, 0.0],
            under: Some(Beneath {
                id: id("post"),
                facing: Vec3::Y,
                stands: Some(under),
            }),
        },
    );

    let document = bench.document.as_ref().expect("a document");
    let (_, mark) = document
        .scene()
        .entities
        .iter()
        .find(|(_, written)| written.part::<Decal>().is_some())
        .expect("a mark");
    let written = mark.part::<Place>().expect("a place");

    assert_eq!(mark.parent, Some(id("post")));

    is_near(under.with(&written).at.to_array(), [11.0, 1.0, 0.0]);
}
