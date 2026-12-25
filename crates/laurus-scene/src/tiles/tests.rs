use super::{CELLS_ALONG_A_BLOCK, Lie, MOST_TILES, Tile, Tiles, WrittenTiles};
use crate::{
    error::Error,
    value::{Holds, Value},
};

#[test]
fn a_grid_is_read_row_by_row_from_the_top_with_dots_for_nothing() {
    let tiles = Tiles::read("\n0 1 2\n. 4\n7 . 9 10\n").expect("a grid");

    assert_eq!((tiles.wide(), tiles.high()), (4, 3));
    assert_eq!(tiles.number_at(0, 0), Some(0));
    assert_eq!(tiles.number_at(2, 0), Some(2));
    assert_eq!(tiles.number_at(3, 0), None);
    assert_eq!(tiles.number_at(0, 1), None);
    assert_eq!(tiles.number_at(1, 1), Some(4));
    assert_eq!(tiles.number_at(3, 2), Some(10));
    assert_eq!(tiles.number_at(4, 2), None);
    assert_eq!(tiles.number_at(0, 3), None);
}

#[test]
fn a_grid_written_reads_back_as_it_was() {
    let tiles = Tiles::read("3 . 5\n. . 1\n").expect("a grid");

    assert_eq!(Tiles::read(&tiles.written()).expect("a grid"), tiles);
    assert_eq!(Tiles::read("").expect("nothing"), Tiles::default());
}

#[test]
fn a_word_that_is_no_tile_is_refused_with_where_it_stands() {
    assert!(matches!(
        Tiles::read("1 2\n3 x 4"),
        Err(Error::NotATile { row: 2, column: 2, word }) if word == "x"
    ));
    assert!(matches!(Tiles::read("-1"), Err(Error::NotATile { .. })));
}

#[test]
fn a_tile_is_put_only_inside_the_grid_and_says_whether_it_changed() {
    let mut tiles = Tiles::read("0 1\n2 .\n").expect("a grid");

    assert!(tiles.put([1, 1], Some(7)));
    assert!(!tiles.put([1, 1], Some(7)));
    assert!(!tiles.put([2, 0], Some(7)));
    assert!(!tiles.put([0, 2], Some(7)));
    assert!(tiles.put([0, 0], None));

    assert_eq!(tiles.written(), ". 1\n2 7\n");
    assert!(tiles.holds([1, 1]) && !tiles.holds([-1, 0]) && !tiles.holds([0, 2]));
}

#[test]
fn a_grid_grown_up_and_left_keeps_its_tiles_where_they_were_counted_from_its_old_corner() {
    let mut tiles = Tiles::read("0 1\n2 3\n").expect("a grid");

    assert_eq!(tiles.grown_to_hold([-1, -2], [-1, -2]).ok(), Some([-1, -2]));
    assert_eq!((tiles.wide(), tiles.high()), (3, 4));
    assert_eq!(tiles.written(), ". . .\n. . .\n. 0 1\n. 2 3\n");

    assert_eq!(tiles.grown_to_hold([3, 4], [4, 4]).ok(), Some([0, 0]));
    assert_eq!((tiles.wide(), tiles.high()), (5, 5));
    assert_eq!(tiles.number_at(2, 3), Some(3));

    assert_eq!(tiles.grown_to_hold([0, 0], [1, 1]).ok(), Some([0, 0]));
    assert_eq!((tiles.wide(), tiles.high()), (5, 5));
}

#[test]
fn an_empty_grid_grows_around_what_it_is_to_hold_alone() {
    let mut tiles = Tiles::default();

    assert_eq!(tiles.grown_to_hold([3, 2], [4, 2]).ok(), Some([3, 2]));
    assert_eq!(tiles.written(), ". .\n");
}

#[test]
fn a_grid_is_never_grown_past_the_most_tiles_it_may_hold() {
    let mut tiles = Tiles::read("1").expect("a grid");
    let far = i64::try_from(MOST_TILES).expect("a number");

    assert!(matches!(
        tiles.grown_to_hold([0, 0], [far, 1]),
        Err(Error::TooManyTiles { most: MOST_TILES })
    ));
    assert!(matches!(
        tiles.grown_to_hold([i64::MIN, 0], [i64::MAX, 0]),
        Err(Error::TooManyTiles { .. })
    ));
    assert_eq!(tiles.written(), "1\n");
}

fn a_wide_grid() -> Tiles {
    let side = CELLS_ALONG_A_BLOCK * 2 + 5;
    let text: String = (0..side)
        .map(|row| {
            let words: Vec<String> = (0..side)
                .map(|column| (row * side + column).to_string())
                .collect();

            words.join(" ") + "\n"
        })
        .collect();

    Tiles::read(&text).expect("a grid")
}

#[test]
fn a_grid_of_many_blocks_holds_every_tile_where_it_was_written_and_grows_with_them() {
    let side = CELLS_ALONG_A_BLOCK * 2 + 5;
    let tiles = a_wide_grid();
    let mut grown = tiles.clone();

    let moved = grown.grown_to_hold([-3, -70], [0, 0]).expect("a grid");

    assert_eq!(moved, [-3, -70]);
    assert_eq!(Tiles::read(&tiles.written()).expect("a grid"), tiles);

    for (row, column) in (0..side).flat_map(|row| (0..side).map(move |column| (row, column))) {
        let tile = u32::try_from(row * side + column).ok();

        assert_eq!(tiles.number_at(column, row), tile);
        assert_eq!(grown.number_at(column + 3, row + 70), tile);
    }
}

#[test]
fn a_grid_painted_leaves_the_one_it_was_taken_from_and_is_unlike_it_only_where_it_was_painted() {
    let before = a_wide_grid();
    let mut after = before.clone();

    assert!(after.put([70, 3], None));

    assert_eq!(before.number_at(70, 3), Some(3 * 133 + 70));
    assert_ne!(before, after);
    assert!(!after.is_alike_within(&before, [64, 0], [80, 16]));
    assert!(after.is_alike_within(&before, [71, 0], [80, 16]));
    assert!(after.is_alike_within(&before, [0, 0], [64, 200]));
    assert_eq!(after.cells_unlike(&before), [[70, 3]]);

    assert!(after.put([70, 3], Some(3 * 133 + 70)));
    assert_eq!(before, after);
    assert!(after.cells_unlike(&before).is_empty());
}

#[test]
fn a_grid_is_bare_where_no_block_of_it_holds_a_tile() {
    let mut tiles = Tiles::read(&". ".repeat(CELLS_ALONG_A_BLOCK * 3)).expect("a grid");

    assert!(tiles.is_bare_within([0, 0], [CELLS_ALONG_A_BLOCK * 3, 1]));
    assert!(tiles.put([CELLS_ALONG_A_BLOCK + 1, 0], Some(4)));

    assert!(!tiles.is_bare_within([0, 0], [CELLS_ALONG_A_BLOCK * 3, 1]));
    assert!(tiles.is_bare_within([0, 0], [CELLS_ALONG_A_BLOCK, 1]));
    assert!(tiles.is_bare_within([CELLS_ALONG_A_BLOCK * 2, 0], [usize::MAX, usize::MAX]));
}

#[test]
fn tiles_are_kept_as_a_person_wrote_them_until_they_are_painted_and_then_as_they_are_written() {
    let as_said = WrittenTiles::from("1  2\n 3 .");
    let grid = as_said.grid().expect("a grid");
    let painted = WrittenTiles::from(grid.clone());

    assert_eq!(as_said.text(), "1  2\n 3 .");
    assert_eq!(as_said.shown(), Value::Text("1  2\n 3 .".to_owned()));
    assert_eq!(painted.text(), "1 2\n3 .\n");
    assert_eq!(painted, WrittenTiles::from("1 2\n3 .\n"));
    assert_ne!(painted, as_said);
    assert_eq!(as_said, as_said.clone());
}

#[test]
fn tiles_that_make_no_sense_are_kept_as_text_and_refused_each_time_they_are_read() {
    let broken = WrittenTiles::from("1 x");

    for _ in 0..2 {
        assert!(matches!(broken.grid(), Err(Error::NotATile { .. })));
    }

    assert_eq!(broken.text(), "1 x");
    assert_eq!(WrittenTiles::taken(&broken.shown()), Some(broken));
}

#[test]
fn a_grid_of_turned_and_mirrored_tiles_is_written_as_it_was_read() {
    let text = "12 12r 12rr 12l\n12m 12mr 12mrr 12ml\n. 0 0m .\n";
    let tiles = Tiles::read(text).expect("a grid");

    assert_eq!(tiles.written(), text);

    let quarters: Vec<u8> = (0..4)
        .map(|column| tiles.at(column, 0).expect("a tile").lie().quarters())
        .collect();

    assert_eq!(quarters, [0, 1, 2, 3]);
    assert!((0..4).all(|column| tiles.number_at(column, 1) == Some(12)));
    assert!((0..4).all(|column| tiles.at(column, 1).expect("a tile").lie().is_mirrored()));
}

#[test]
fn a_grid_of_tiles_that_lie_as_they_are_is_written_byte_for_byte_as_before() {
    let text = "0 1 2 .\n. 4 5 700\n";

    assert_eq!(Tiles::read(text).expect("a grid").written(), text);
}

#[test]
fn a_tile_that_lies_in_no_way_a_square_can_is_refused_with_where_it_stands() {
    for word in ["1rl", "1rrr", "1mm", "r", "1x", "536870911"] {
        assert!(
            matches!(
                Tiles::read(&format!("0 {word}")),
                Err(Error::NotATile { row: 1, column: 2, word: said }) if said == word
            ),
            "{word}"
        );
    }
}

#[test]
fn a_tile_turned_where_it_stood_is_unlike_it_there_and_nowhere_else() {
    let before = a_wide_grid();
    let mut after = before.clone();
    let turned = Tile::new(3 * 133 + 70, Lie::AS_IT_IS.turned_right()).expect("a tile");

    assert!(after.lay([70, 3], Some(turned)));
    assert!(!after.lay([70, 3], Some(turned)));

    assert_eq!(after.cells_unlike(&before), [[70, 3]]);
    assert_eq!(after.number_at(70, 3), before.number_at(70, 3));
    assert!(!after.is_alike_within(&before, [64, 0], [80, 16]));
}
