use super::PaintedHere;
use crate::tiles::{Tiles, WrittenTiles};

fn grid(text: &str) -> WrittenTiles {
    Tiles::read(text).expect("a grid").into()
}

#[test]
fn each_cell_goes_back_by_itself_as_its_own_time_is_over() {
    let told = grid("1 1 1 1");
    let mut painted = PaintedHere::default();

    painted.is_painted(&grid("5 1 1 1"), Some(&told), 0.0);
    painted.is_painted(&grid("5 6 1 1"), Some(&told), 400.0);

    assert!(
        painted
            .goes_back(&grid("5 6 1 1"), Some(&told), -1.0)
            .is_none()
    );

    let first = painted
        .goes_back(&grid("5 6 1 1"), Some(&told), 0.0)
        .expect("it goes back");
    let second = painted
        .goes_back(&first, Some(&told), 400.0)
        .expect("it goes back");

    assert!(first.lies_as(&grid("1 6 1 1")));
    assert!(second.lies_as(&told));
    assert!(painted.is_empty());
}

#[test]
fn a_cell_the_host_speaks_of_is_as_it_says_and_the_others_stay_over_it() {
    let told = grid("1 1 1 1");
    let here = grid("5 5 5 1");
    let mut painted = PaintedHere::default();

    painted.is_painted(&here, Some(&told), 0.0);

    let now_told = grid("5 7 1 7");
    let stays = painted
        .stays_over(&here, &now_told)
        .expect("something stays");

    assert!(stays.lies_as(&grid("5 7 5 7")));

    let goes_back = painted
        .goes_back(&stays, Some(&now_told), 0.0)
        .expect("one goes back");

    assert!(goes_back.lies_as(&now_told));
}

#[test]
fn what_is_painted_over_since_waits_anew_and_what_the_host_has_alike_does_not_wait() {
    let told = grid("1 1");
    let mut painted = PaintedHere::default();

    painted.is_painted(&grid("5 5"), Some(&told), 0.0);
    painted.is_painted(&grid("6 1"), Some(&told), 500.0);

    let here = grid("6 1");

    assert!(painted.goes_back(&here, Some(&told), 499.0).is_none());
    assert!(
        painted
            .goes_back(&here, Some(&told), 500.0)
            .is_some_and(|back| back.lies_as(&told))
    );
}

#[test]
fn a_map_of_another_size_stays_and_goes_back_whole() {
    let told = grid("1 1");
    let here = grid("1 1 1\n5 5 5");
    let mut painted = PaintedHere::default();

    painted.is_painted(&here, Some(&told), 0.0);

    let stays = painted.stays_over(&here, &told).expect("it stays");

    assert!(stays.lies_as(&here));
    assert!(painted.stays_over(&here, &grid("2 2")).is_none());
    assert!(
        painted
            .goes_back(&here, Some(&told), 0.0)
            .is_some_and(|back| back.lies_as(&told))
    );
    assert!(painted.is_empty());
}

#[test]
fn what_is_painted_before_the_host_tells_of_it_stays_until_it_says_another_thing() {
    let here = grid("5 1");
    let first = grid("1 1");
    let mut painted = PaintedHere::default();

    painted.is_painted(&here, None, 0.0);

    assert!(
        painted
            .stays_over(&here, &first)
            .is_some_and(|stays| stays.lies_as(&here))
    );
    assert!(painted.stays_over(&here, &grid("3 1")).is_none());
}
