use super::{Feel, Feels, MOST_TILES_FELT};
use crate::{error::Error, kinds::Kinds, parts::Tilemap};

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
    assert!(matches!(refused("open grass"), Error::NoTileOrKind { .. }));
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
