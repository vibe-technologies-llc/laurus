use super::{Cycles, MOST_FRAMES_OF_A_CYCLE};
use crate::error::Error;

fn read(text: &str) -> Cycles {
    Cycles::read(text).expect("cycles")
}

fn refused(text: &str) -> Error {
    Cycles::read(text).expect_err("no cycles")
}

#[test]
fn a_tile_of_a_cycle_turns_from_itself_on_at_the_rate_of_its_cycle() {
    let text = "12-15 4\n20 21 20 23 2.5\n";

    let cycles = read(text);

    assert_eq!(cycles.written(), text);
    assert_eq!(cycles.shown_at(12, 0.0), 12);
    assert_eq!(cycles.shown_at(12, 0.25), 13);
    assert_eq!(cycles.shown_at(14, 0.5), 12);
    assert_eq!(cycles.shown_at(12, 1.0), 12);
    assert_eq!(cycles.shown_at(20, 0.8), 20);
    assert_eq!(cycles.shown_at(23, 0.4), 20);
    assert_eq!(cycles.shown_at(7, 100.0), 7);
}

#[test]
fn a_cycle_turns_when_as_many_steps_have_added_up_to_it() {
    let cycles = read("0-9 6");
    let mut seconds = 0.0;

    for step in 0..600_u32 {
        assert_eq!(cycles.shown_at(0, seconds), step / 10 % 10, "{step}");

        seconds += 1.0 / 60.0;
    }
}

#[test]
fn cycles_that_make_no_sense_are_refused_by_what_is_wrong_with_them() {
    assert!(matches!(refused("\n5"), Error::NotACycle { line: 2 }));
    assert!(matches!(
        refused("5 x 3"),
        Error::NoTileOfACycle { line: 1, .. }
    ));
    assert!(matches!(
        refused("5-9 0"),
        Error::NotTurnedAt { line: 1, .. }
    ));
    assert!(matches!(
        refused("0-4294967295 3"),
        Error::CycleTooLong {
            most: MOST_FRAMES_OF_A_CYCLE,
            ..
        }
    ));
    assert!(matches!(
        refused("1-3 5\n3-6 5"),
        Error::TileOfTwoCycles { tile: 3 }
    ));
}
