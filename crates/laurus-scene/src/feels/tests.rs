use super::{Feel, Feels, MOST_TILES_FELT, NamesNoKind};
use crate::{error::Error, kinds::Kinds, lattice::Weave, parts::Tilemap};

fn read(text: &str) -> Feels {
    Feels::read(text, &Kinds::default()).expect("how tiles feel")
}

fn refused(text: &str) -> Error {
    Feels::read(text, &Kinds::default()).expect_err("nothing a tile feels as")
}

#[test]
fn how_a_tile_feels_is_said_by_number_by_run_and_by_kind_and_is_whole_unsaid() {
    let kinds = Kinds::read("planks 4:all 5 6\nstone 9").expect("kinds");
    let text = "platform planks 12-10\nopen 5\nslope 0 0.5 20\nceiling 1 0 21\nladder 30\n";

    let feels = Feels::read(text, &kinds).expect("how tiles feel");

    assert_eq!(feels.written(), text);
    assert_eq!(feels.of_tile(4), Feel::Platform);
    assert_eq!(feels.of_tile(11), Feel::Platform);
    assert_eq!(feels.of_tile(5), Feel::Open);
    assert_eq!(feels.of_tile(20), Feel::Slope([0.0, 0.5]));
    assert_eq!(feels.of_tile(21), Feel::Ceiling([1.0, 0.0]));
    assert_eq!(feels.of_tile(30), Feel::Ladder);
    assert_eq!(feels.of_tile(9), Feel::Whole);
}

#[test]
fn what_makes_no_sense_of_how_tiles_feel_is_refused_by_what_is_wrong_with_it() {
    assert!(matches!(refused("soft 4"), Error::NotAFeel { line: 1, .. }));
    assert!(matches!(
        refused("open 1\nslope 0 4"),
        Error::NotASlope { line: 2 }
    ));
    assert!(matches!(
        refused("slope 0 1.5 4"),
        Error::NotASlope { line: 1 }
    ));
    assert!(matches!(
        refused("open 4:"),
        Error::NoTileOrKind { line: 1, .. }
    ));
    assert!(matches!(
        refused("open 1-4\nladder 3"),
        Error::TileFeltTwice { tile: 3 }
    ));
    assert!(matches!(
        refused("open 0-4294967295"),
        Error::TooManyTilesFelt {
            most: MOST_TILES_FELT
        }
    ));
}

#[test]
fn a_slope_as_high_all_along_is_whole_and_one_of_no_height_is_open() {
    assert_eq!(Feel::Slope([1.0, 1.0]).as_it_is_felt(), Feel::Whole);
    assert_eq!(Feel::Ceiling([0.0, 0.0]).as_it_is_felt(), Feel::Open);
    assert_eq!(
        Feel::Slope([0.5, 0.5]).as_it_is_felt(),
        Feel::Slope([0.5, 0.5])
    );
}

#[test]
fn a_tilemap_written_before_its_tiles_could_feel_otherwise_is_whole_all_over() {
    let feels = Feels::of(&Tilemap::default()).expect("nothing said");

    assert_eq!(feels, read(""));
    assert_eq!(feels.of_tile(0), Feel::Whole);
}

#[test]
fn a_tile_said_to_feel_otherwise_leaves_the_rest_as_it_was_written_and_the_text_as_short() {
    let kinds = Kinds::read("planks 4 5 6").expect("kinds");
    let begun = "platform planks 12-10\nopen 16-19\nslope 0.2 0.7 20\n";

    let after = |text: &str, tile: u32, feel: Feel| {
        let feels = Feels::read(text, &kinds).expect("how tiles feel");
        let said = feels.felt_as(&kinds, tile, feel).expect("another feel");

        assert_eq!(said.of_tile(tile), feel, "{tile} in {text}");
        assert!(
            (0..32)
                .filter(|other| *other != tile)
                .all(|other| said.of_tile(other) == feels.of_tile(other))
        );

        said.written()
    };

    let ladder = after(begun, 17, Feel::Ladder);
    let open_again = after(&ladder, 17, Feel::Open);
    let of_its_kind = after(begun, 5, Feel::Whole);

    assert_eq!(
        ladder,
        "platform planks 12-10\nopen 16 18-19\nslope 0.2 0.7 20\nladder 17\n"
    );
    assert_eq!(open_again, begun);
    assert_eq!(of_its_kind, format!("{begun}whole 5\n"));
    assert_eq!(after(&of_its_kind, 5, Feel::Platform), begun);
    assert_eq!(after(begun, 17, Feel::Open), begun);
    assert_eq!(
        after(begun, 11, Feel::Whole),
        "platform planks 12 10\nopen 16-19\nslope 0.2 0.7 20\n"
    );
    assert_eq!(
        after(begun, 20, Feel::Slope([0.0, 1.0])),
        "platform planks 12-10\nopen 16-19\nslope 0 1 20\n"
    );
    assert_eq!(after("open 1-3 9\n", 6, Feel::Open), "open 1-3 6 9\n");
    assert_eq!(after("open 1-3 5\n", 4, Feel::Open), "open 1-5\n");
}

#[test]
fn a_tile_past_as_many_as_may_be_felt_is_refused_and_the_text_is_left() {
    let most = Feels::read(
        &format!("open 0-{}", MOST_TILES_FELT - 1),
        &Kinds::default(),
    )
    .expect("as many as may be");

    assert!(matches!(
        most.felt_as(&Kinds::default(), 1 << 20, Feel::Open),
        Err(Error::TooManyTilesFelt { .. })
    ));
}

fn feels_alike(one: &Feels, other: &Feels) -> bool {
    (0..64).all(|tile| one.of_tile(tile) == other.of_tile(tile))
}

#[test]
fn a_kind_that_is_not_there_is_passed_over_and_all_else_that_is_said_holds() {
    let kinds = Kinds::read("planks 4 5 6").expect("kinds");
    let text = "platform planks\nopen grass 16\n\nladder 9 grass\n";

    let feels = Feels::read(text, &kinds).expect("how tiles feel");
    let gone = |line| NamesNoKind {
        line,
        word: "grass".to_owned(),
    };

    assert_eq!(feels.passed_over(), [gone(2), gone(4)]);
    assert_eq!(feels.of_tile(5), Feel::Platform);
    assert_eq!(feels.of_tile(16), Feel::Open);
    assert_eq!(feels.of_tile(9), Feel::Ladder);

    let laid = feels.felt_as(&kinds, 30, Feel::Open).expect("another feel");

    assert_eq!(
        laid.written(),
        "platform planks\nopen grass 16 30\nladder 9 grass\n"
    );
}

#[test]
fn a_kind_renamed_is_named_so_in_how_tiles_feel_and_nothing_feels_otherwise() {
    let kinds = Kinds::read("planks 4 5 6\nmud 7 8").expect("kinds");
    let after = kinds.renamed(0, "boards").expect("another name");
    let renamed = |text: &str, to: [&str; 2], after: &Kinds| {
        let feels = Feels::read(text, &kinds).expect("how tiles feel");
        let renamed = feels.with_a_kind_renamed(to, after).expect("the same");

        assert!(feels_alike(&feels, &renamed), "{text}");

        renamed.written()
    };

    assert_eq!(
        renamed(
            "platform planks 12-10\nopen 5 mud\n",
            ["planks", "boards"],
            &after
        ),
        "platform boards 12-10\nopen 5 mud\n"
    );
    assert_eq!(
        renamed(
            "platform planks\nopen boards\nladder boards 9\n",
            ["planks", "boards"],
            &after
        ),
        "platform boards\nladder 9\n"
    );
    assert_eq!(
        renamed("open mud\n\n", ["planks", "boards"], &after),
        "open mud\n"
    );
}

#[test]
fn a_kind_given_the_name_the_text_already_says_takes_the_feel_that_waited_for_it() {
    let kinds = Kinds::read("turf 4 5").expect("kinds");
    let after = kinds.renamed(0, "grass").expect("another name");

    let feels = Feels::read("open grass\n", &kinds).expect("how tiles feel");
    let renamed = feels
        .with_a_kind_renamed(["turf", "grass"], &after)
        .expect("the same text");
    let twice = Feels::read("open grass\nladder grass\n", &kinds).expect("how tiles feel");

    assert_eq!(renamed.written(), "open grass\n");
    assert!(!feels.passed_over().is_empty() && renamed.passed_over().is_empty());
    assert_eq!(renamed.of_tile(4), Feel::Open);
    assert!(matches!(
        twice.with_a_kind_renamed(["turf", "grass"], &after),
        Err(Error::TileFeltTwice { .. })
    ));
}

#[test]
fn the_tiles_of_a_kind_taken_out_feel_as_they_did_by_number_and_only_where_that_must_be_said() {
    let kinds = Kinds::read("planks 4 5 6 8\nmud 9").expect("kinds");
    let left = |text: &str| {
        let feels = Feels::read(text, &kinds).expect("how tiles feel");
        let left = feels.without_a_kind(&kinds, 0).expect("the rest");

        assert!(feels_alike(&feels, &left), "{text}");
        assert!(left.passed_over().is_empty(), "{text}");

        left.written()
    };

    assert_eq!(
        left("platform planks 12-10\nopen mud\n"),
        "platform 4-6 8 12-10\nopen mud\n"
    );
    assert_eq!(
        left("slope 0 0.5 planks\nladder 5\nopen 7\n"),
        "slope 0 0.5 4 6 8\nladder 5\nopen 7\n"
    );
    assert_eq!(
        left("platform planks\nwhole 5 20\n"),
        "platform 4 6 8\nwhole 20\n"
    );
    assert_eq!(left("whole planks\nopen 5\n"), "open 5\n");
    assert_eq!(left("open mud 3\n"), "open mud 3\n");
}

#[test]
fn a_grid_without_squares_feels_whole_and_open_alone_and_says_so_of_the_rest() {
    for weave in [Weave::Isometric, Weave::Hexagons, Weave::HexagonsFlat] {
        let kinds = Kinds::read_on(weave, "wall 4 5").expect("kinds");
        let felt = Feels::read("open 1 2\nwhole wall", &kinds).expect("feels");

        assert_eq!(felt.of_tile(1), Feel::Open);
        assert_eq!(felt.of_tile(4), Feel::Whole);

        for word in ["platform 1", "ladder 1", "slope 0 1 1", "ceiling 0 1 1"] {
            assert!(matches!(
                Feels::read(&format!("open 2\n{word}"), &kinds),
                Err(Error::FeltBySquaresAlone { line: 2, grid, .. }) if grid == weave.name()
            ));
        }
    }
}
