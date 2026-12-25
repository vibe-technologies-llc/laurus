use std::collections::BTreeSet;

use super::{Kinds, LaidOut, Layout, Painted, Sides, may_name_a_kind};
use crate::{
    error::Error,
    lattice::Weave,
    parts::Tilemap,
    tiles::{Tile, Tiles},
};

const GRASS: usize = 0;

fn kinds(text: &str) -> Kinds {
    Kinds::read(text).expect("kinds")
}

fn sides(word: &str) -> Sides {
    Sides::named(word).expect("sides")
}

fn grid(text: &str) -> Tiles {
    Tiles::read(text).expect("a grid")
}

fn every_cell(tiles: &Tiles, what: Painted) -> Vec<([usize; 2], Painted)> {
    (0..tiles.high())
        .flat_map(|row| (0..tiles.wide()).map(move |column| ([column, row], what)))
        .collect()
}

#[test]
fn a_kind_is_a_name_a_layout_and_the_tiles_marked_by_hand_and_is_written_as_it_was_read() {
    let text = "grass edges 0 4 16:alone\ndirt 20:all 21:n+e 22\nstone counted-blob 32\n";

    let read = kinds(text);
    let dirt = read.at(1).expect("dirt");

    assert_eq!(read.written(), text);
    assert_eq!(read.named("stone"), Some(2));
    assert_eq!(read.kind_of(5), Some(GRASS));
    assert_eq!(read.kind_of(22), Some(1));
    assert_eq!(read.kind_of(78), Some(2));
    assert_eq!(read.kind_of(79), None);
    assert_eq!(dirt.sides_of(20), Some(Sides::ALL));
    assert_eq!(dirt.sides_of(22), None);
    assert!(dirt.holds(22));
    assert_eq!(kinds("\n  dirt 3:e+n+se \n\n").written(), "dirt 3:n+e\n");
}

#[test]
fn kinds_that_make_no_sense_are_refused_by_what_is_wrong_with_them() {
    let refused = |text: &str| Kinds::read(text).expect_err("no kinds");

    assert!(matches!(
        refused("grass 1\n5 edges 0 4"),
        Error::NotAKind { line: 2 }
    ));
    assert!(matches!(
        refused("grass edges 0"),
        Error::LaidOutFromNowhere { line: 1 }
    ));
    assert!(matches!(
        refused("\ngrass 4:up"),
        Error::NotAMark { line: 2, .. }
    ));
    assert!(matches!(
        refused("grass 1\ngrass 2"),
        Error::KindTwice { .. }
    ));
    assert!(matches!(
        refused("grass edges 0 4\ndirt 5"),
        Error::TileOfTwoKinds { tile: 5, .. }
    ));
    assert!(!may_name_a_kind("7") && !may_name_a_kind(".") && !may_name_a_kind("a:b"));
    assert!(!may_name_a_kind("") && !may_name_a_kind("tall grass") && may_name_a_kind("grass"));
}

#[test]
fn a_layout_has_one_tile_for_every_way_its_sides_may_join() {
    for (layout, count, columns) in [
        (Layout::Edges, 16, 4),
        (Layout::CountedEdges, 16, 0),
        (Layout::Blob, 47, 12),
        (Layout::CountedBlob, 47, 0),
    ] {
        let laid = layout.tiles(Weave::Square, 100, 20);

        let tiles: BTreeSet<u32> = laid.iter().map(|(tile, _)| *tile).collect();
        let ways: BTreeSet<Sides> = laid.iter().map(|(_, sides)| *sides).collect();

        assert_eq!((tiles.len(), ways.len()), (count, count), "{layout:?}");
        assert!(
            ways.iter()
                .all(|sides| sides.without_loose_corners() == *sides),
            "{layout:?}"
        );
        assert_eq!(Layout::named(layout.name()), Some(layout));

        if columns > 0 {
            assert!(
                tiles.iter().all(|tile| (tile - 100) % 20 < columns),
                "{layout:?}"
            );
        }
    }
}

#[test]
fn the_layouts_are_those_tilesets_are_drawn_in() {
    let at = |layout: Layout, column: u32, row: u32, across: u32| {
        layout
            .tiles(Weave::Square, 0, across)
            .into_iter()
            .find(|(tile, _)| *tile == row * across + column)
            .map(|(_, sides)| sides.written_on(Weave::Square).to_string())
    };

    assert_eq!(at(Layout::Edges, 1, 0, 8).as_deref(), Some("e+s"));
    assert_eq!(at(Layout::Edges, 2, 1, 8).as_deref(), Some("n+e+s+w"));
    assert_eq!(at(Layout::Edges, 0, 3, 8).as_deref(), Some("alone"));
    assert_eq!(at(Layout::Blob, 9, 2, 12).as_deref(), Some("all"));
    assert_eq!(at(Layout::Blob, 8, 0, 12).as_deref(), Some("e+se+s"));
    assert_eq!(at(Layout::Blob, 10, 1, 12), None);
    assert_eq!(at(Layout::CountedEdges, 5, 0, 16).as_deref(), Some("n+e"));
    assert_eq!(at(Layout::CountedBlob, 46, 0, 47).as_deref(), Some("all"));
    assert_eq!(at(Layout::CountedBlob, 2, 0, 47).as_deref(), Some("w"));
}

#[test]
fn a_kind_painted_over_a_patch_takes_the_tile_of_each_edge_and_corner() {
    let kinds = kinds("grass edges 0 4");
    let mut tiles = grid(". . . .\n. . . .\n. . . .\n");

    let cells = every_cell(&tiles, Painted::Kind(GRASS));

    kinds.paints(&mut tiles, &cells);

    assert_eq!(tiles.written(), "1 2 2 3\n5 6 6 7\n9 10 10 11\n");
}

#[test]
fn an_inner_corner_takes_its_own_tile_where_the_layout_has_one() {
    let kinds = kinds("grass blob 0 12");
    let mut tiles = grid(". . .\n. . .\n. . .\n");

    let mut cells = every_cell(&tiles, Painted::Kind(GRASS));

    cells.retain(|(cell, _)| *cell != [2, 0]);
    kinds.paints(&mut tiles, &cells);

    let middle = tiles.number_at(1, 1).expect("a tile");

    assert_eq!(
        kinds.at(GRASS).and_then(|grass| grass.sides_of(middle)),
        Some(Sides::ALL.without(sides("n+e+ne")).with(sides("n+e")))
    );
}

#[test]
fn a_few_tiles_marked_by_hand_are_enough_and_the_nearest_is_taken() {
    let kinds = kinds("ground 1:e+s+w 2:all");
    let mut tiles = grid(". . . .\n. . . .\n. . . .\n");

    let mut cells = every_cell(&tiles, Painted::Kind(GRASS));

    cells.retain(|(cell, _)| *cell != [0, 0]);
    kinds.paints(&mut tiles, &cells);

    assert_eq!(tiles.written(), ". 1 1 1\n1 2 2 2\n2 2 2 2\n");
}

#[test]
fn what_is_painted_beside_tiles_of_its_kind_turns_them_but_not_one_changed_by_hand() {
    let kinds = kinds("grass edges 0 4 30");
    let mut tiles = grid(". . . .\n. 1 3 .\n. 14 11 .\n8 . . .\n");

    kinds.paints(
        &mut tiles,
        &[
            ([3, 1], Painted::Kind(GRASS)),
            ([1, 0], Painted::Kind(GRASS)),
        ],
    );

    assert_eq!(tiles.number_at(2, 1), Some(2));
    assert_eq!(tiles.number_at(1, 1), Some(5));
    assert_eq!(tiles.number_at(3, 1), Some(15));
    assert_eq!(tiles.number_at(1, 2), Some(14));
    assert_eq!(tiles.number_at(2, 2), Some(11));
    assert_eq!(tiles.number_at(0, 3), Some(8));

    let as_it_was = tiles.clone();

    kinds.paints(&mut tiles, &[([1, 1], Painted::Tile(Tile::plain(30)))]);

    assert_eq!(tiles.number_at(1, 1), Some(30));
    assert_eq!(tiles.number_at(2, 1), as_it_was.number_at(2, 1));

    kinds.paints(&mut tiles, &[([3, 1], Painted::Tile(None))]);

    assert_eq!(tiles.number_at(2, 1), Some(3));
    assert_eq!(tiles.number_at(1, 1), Some(30));

    kinds.paints(&mut tiles, &[([1, 1], Painted::Kind(GRASS))]);

    assert_eq!(tiles.number_at(1, 1), Some(5));
}

#[test]
fn one_of_several_tiles_that_fit_alike_stays_where_it_was_put() {
    let kinds = kinds("ground 1:e+s+w 2:all 6:all");
    let mut tiles = grid("1 1 1\n2 6 2\n2 2 2\n");

    kinds.paints(&mut tiles, &[([1, 0], Painted::Tile(None))]);

    assert_eq!(tiles.written(), "1 . 1\n2 1 2\n2 2 2\n");

    kinds.paints(&mut tiles, &[([1, 0], Painted::Kind(GRASS))]);

    assert_eq!(tiles.written(), "1 1 1\n2 2 2\n2 2 2\n");

    let mut varied = grid(". 1 1\n2 6 6\n2 2 2\n");

    kinds.paints(&mut varied, &[([0, 0], Painted::Kind(GRASS))]);

    assert_eq!(varied.written(), "1 1 1\n2 6 6\n2 2 2\n");
}

#[test]
fn marks_change_one_kind_and_a_tile_let_go_of_from_a_layout_leaves_the_rest_as_marks() {
    let laid = kinds("grass edges 0 4");

    let marked = laid
        .marks(GRASS, 20, Some(sides("n+e+ne")))
        .expect("another tile");
    let without = marked.lets_go_of(GRASS, 6).expect("one tile fewer");
    let again = without.lets_go_of(GRASS, 20).expect("one tile fewer");

    assert_eq!(marked.written(), "grass edges 0 4 20:n+ne+e\n");
    assert!(without.at(GRASS).is_some_and(|grass| !grass.holds(6)
        && grass.holds(5)
        && grass.holds(20)
        && grass.laid_out().is_none()));
    assert!(again.at(GRASS).is_some_and(|grass| !grass.holds(20)));
    assert_eq!(kinds(&without.written()), without);
}

#[test]
fn a_kind_is_added_and_taken_out_and_never_takes_anothers_tiles() {
    let laid_out = LaidOut {
        layout: Layout::CountedEdges,
        first: 8,
        across: 0,
    };
    let grass = kinds("grass edges 0 4");

    let taken = grass.with_a_kind("dirt", Some(laid_out));
    let beside = grass
        .with_a_kind(
            "dirt",
            Some(LaidOut {
                first: 16,
                ..laid_out
            }),
        )
        .expect("two kinds");

    assert!(matches!(taken, Err(Error::TileOfTwoKinds { .. })));
    assert_eq!(beside.written(), "grass edges 0 4\ndirt counted-edges 16\n");
    assert_eq!(beside.without(0).written(), "dirt counted-edges 16\n");
    assert_eq!(
        beside.renamed(1, "mud").expect("another name").written(),
        "grass edges 0 4\nmud counted-edges 16\n"
    );
    assert!(matches!(
        beside.renamed(1, "grass"),
        Err(Error::KindTwice { .. })
    ));
    assert!(matches!(
        beside.renamed(1, "two words"),
        Err(Error::NotAKind { .. })
    ));

    let [first, grass, dirt] = [0, 16, 20].map(Tile::plain);

    assert!(beside.are_alike(grass, dirt) && !beside.are_alike(first, grass));
    assert!(beside.are_alike(None, None) && !beside.are_alike(first, None));
}

#[test]
fn a_tilemap_written_before_there_were_kinds_has_none_and_paints_as_it_did() {
    let tilemap = Tilemap {
        tiles: "1 1\n".into(),
        ..Tilemap::default()
    };

    let kinds = Kinds::of(&tilemap).expect("none");
    let mut tiles = Tiles::of(&tilemap).expect("tiles");

    kinds.paints(&mut tiles, &[([0, 0], Painted::Tile(Tile::plain(4)))]);

    assert!(kinds.is_empty());
    assert_eq!(tiles.written(), "4 1\n");
}

fn every_way_around() -> impl Iterator<Item = [[bool; 3]; 3]> {
    (0..1_u32 << 8).map(|way| {
        let mut around = [[false; 3]; 3];

        for (bit, [across, down]) in Sides::AROUND.into_iter().enumerate() {
            around[(down + 1) as usize][(across + 1) as usize] = way >> bit & 1 == 1;
        }

        around[1][1] = true;
        around
    })
}

#[test]
fn a_kind_that_joins_another_chooses_among_every_arrangement_as_if_that_were_its_own() {
    let joining = kinds("earth blob 0 12 +stone\nstone blob 48 12\n");
    let alone = kinds("earth blob 0 12\nstone blob 48 12\n");

    for around in every_way_around() {
        for turn in 0..3_usize {
            let of = |column: usize, row: usize| {
                usize::from([column, row] != [1, 1] && (column + row) % 3 != turn)
            };
            let painted = |all_of_one: bool| -> Vec<_> {
                (0..9)
                    .map(|at| [at % 3, at / 3])
                    .filter(|[column, row]| around[*row][*column])
                    .map(|[column, row]| {
                        let kind = if all_of_one { 0 } else { of(column, row) };

                        ([column, row], Painted::Kind(kind))
                    })
                    .collect()
            };

            let mut joined = grid(". . .\n. . .\n. . .\n");

            let mut of_one = joined.clone();
            let mut apart = joined.clone();

            joining.paints(&mut joined, &painted(false));
            alone.paints(&mut of_one, &painted(true));
            alone.paints(&mut apart, &painted(false));

            let has_stone = painted(false).iter().any(|([column, row], what)| {
                let is_an_edge = *column == 1 || *row == 1;
                let is_held_by_both = around[*row][1] && around[1][*column];

                *what == Painted::Kind(1) && (is_an_edge || is_held_by_both)
            });

            assert_eq!(joined.at(1, 1), of_one.at(1, 1), "{around:?}");
            assert_eq!(apart.at(1, 1) != of_one.at(1, 1), has_stone, "{around:?}");
        }
    }
}

#[test]
fn only_the_kind_that_says_so_joins_and_it_turns_as_the_other_is_painted_beside_it() {
    let kinds = kinds("earth edges 0 4 +stone\nstone edges 16 4\n");
    let mut tiles = grid("12 .\n");

    kinds.paints(&mut tiles, &[([1, 0], Painted::Kind(1))]);

    let sides_at = |tiles: &Tiles, column: usize, kind: usize| {
        kinds
            .at(kind)
            .and_then(|kind| kind.sides_of(tiles.number_at(column, 0)?))
    };

    assert_eq!(sides_at(&tiles, 0, 0), Some(sides("e")));
    assert_eq!(sides_at(&tiles, 1, 1), Some(Sides::ALONE));

    kinds.paints(&mut tiles, &[([1, 0], Painted::Tile(None))]);

    assert_eq!(tiles.written(), "12 .\n");
}

#[test]
fn a_kind_that_is_joined_is_followed_by_its_name_and_let_go_of_with_it() {
    let text = "earth edges 0 4 +stone 40:all\nstone counted-edges 16\n";
    let joined = kinds(text);

    assert_eq!(joined.written(), text);
    assert!(joined.joins(0, 1) && !joined.joins(1, 0) && joined.joins(1, 1));
    assert!(joined.renamed(1, "rock").expect("a name").joins(0, 1));
    assert_eq!(joined.without(1).written(), "earth edges 0 4 40:all\n");
    assert_eq!(
        joined.joining(1, 0, true).written(),
        "earth edges 0 4 +stone 40:all\nstone counted-edges 16 +earth\n"
    );
    assert!(!joined.joining(0, 1, false).joins(0, 1));
    assert!(matches!(
        Kinds::read("earth 1 +stone"),
        Err(Error::JoinsNoKind { .. })
    ));
}

#[test]
fn a_kind_filled_from_one_corner_one_edge_and_one_middle_turns_them_into_a_block() {
    let kinds =
        kinds("grass 0:e+s 0r:s+w 0rr:n+w 0l:n+e 1:e+s+w 1r:n+s+w 1rr:n+e+w 1l:n+e+s 2:all");
    let mut tiles = grid(". . .\n. . .\n. . .\n");
    let block: Vec<_> = (0..3)
        .flat_map(|row| (0..3).map(move |column| ([column, row], Painted::Kind(GRASS))))
        .collect();

    kinds.paints(&mut tiles, &block);

    assert_eq!(tiles.written(), "0 1 0r\n1l 2 1r\n0l 1rr 0rr\n");
    assert_eq!(Kinds::read(&kinds.written()).expect("kinds"), kinds);
    assert_eq!(kinds.kind_of(1), Some(GRASS));

    let without = kinds.lets_go_of(GRASS, 1).expect("one tile fewer");

    assert_eq!(without.kind_of(1), None);
}

#[test]
fn a_kind_is_not_given_the_name_a_turned_tile_is_written_as_but_one_in_a_scene_is_read() {
    let beside = kinds("grass edges 0 4");

    for name in ["12r", "3m"] {
        assert!(matches!(
            beside.with_a_kind(name, None),
            Err(Error::KindNamedLikeATile { .. })
        ));
        assert!(matches!(
            beside.renamed(0, name),
            Err(Error::KindNamedLikeATile { .. })
        ));
    }

    let written = kinds("12r 4:all");

    assert!(
        written
            .at(0)
            .is_some_and(|kind| kind.is_named_like_a_tile())
    );
    assert_eq!(written.named("12r"), Some(0));
}

fn on(weave: Weave, text: &str) -> Kinds {
    Kinds::read_on(weave, text).expect("kinds")
}

const OF_HEXAGONS: [Weave; 2] = [Weave::Hexagons, Weave::HexagonsFlat];

#[test]
fn a_layout_of_hexagons_has_one_tile_for_every_way_their_six_sides_may_join() {
    for (weave, order) in [
        (Weave::Hexagons, ["ne", "e", "se", "sw", "w", "nw"]),
        (Weave::HexagonsFlat, ["n", "ne", "se", "s", "sw", "nw"]),
    ] {
        let laid = Layout::CountedSides.tiles(weave, 100, 8);

        let tiles: BTreeSet<u32> = laid.iter().map(|(tile, _)| *tile).collect();
        let ways: BTreeSet<Sides> = laid.iter().map(|(_, sides)| *sides).collect();

        assert_eq!((tiles.len(), ways.len()), (64, 64));
        assert_eq!(tiles.first().zip(tiles.last()), Some((&100, &163)));

        for (at, side) in order.into_iter().enumerate() {
            assert!(laid.contains(&(100 + (1 << at), sides(side))), "{side}");
        }

        assert!(laid.contains(&(163, Sides::every_one_of(weave))));
    }
}

#[test]
fn a_hexagon_joins_those_across_its_sides_whatever_row_it_is_in() {
    for weave in OF_HEXAGONS {
        let kinds = on(weave, "grass counted-sides 0\n");
        let laid = Layout::CountedSides.tiles(weave, 0, 8);

        for middle in [[2, 2], [3, 3], [2, 3], [3, 2]] {
            for way in 0..64_u32 {
                let mut tiles = grid(&[". . . . . . "; 6].join("\n"));

                let beside: Vec<[usize; 2]> = weave
                    .sides()
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| way >> at & 1 == 1)
                    .map(|(_, side)| {
                        weave
                            .beside(middle.map(|at: usize| at as i64), *side)
                            .map(|at| at as usize)
                    })
                    .collect();

                let joined = weave
                    .sides()
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| way >> at & 1 == 1)
                    .fold(Sides::ALONE, |all, (_, side)| all.with(*side));
                let painted: Vec<_> = beside
                    .iter()
                    .chain([&middle])
                    .map(|cell| (*cell, Painted::Kind(GRASS)))
                    .collect();

                kinds.paints(&mut tiles, &painted);

                let chosen = tiles.at(middle[0], middle[1]).expect("a tile").number();

                assert!(laid.contains(&(chosen, joined)), "{weave:?} {way}");
            }
        }
    }
}

#[test]
fn what_is_chosen_for_a_map_of_any_grid_is_the_same_however_it_is_painted() {
    for weave in Weave::ALL {
        let kinds = if weave.is_of_hexagons() {
            on(
                weave,
                "grass counted-sides 0 +dirt\ndirt counted-sides 64\n",
            )
        } else {
            on(weave, "grass blob 0 12 +dirt\ndirt blob 48 12\n")
        };
        let empty = Tiles::read(&[". . . . . . . "; 7].join("\n")).expect("a grid");
        let painted: Vec<_> = (0..49)
            .filter(|at| at % 5 != 3)
            .map(|at| ([at % 7, at / 7], Painted::Kind(at * 11 % 3 / 2)))
            .collect();

        let mut at_once = empty.clone();
        let mut one_by_one = empty.clone();
        let mut backwards = empty.clone();

        kinds.paints(&mut at_once, &painted);

        for one in &painted {
            kinds.paints(&mut one_by_one, &[*one]);
        }

        for one in painted.iter().rev() {
            kinds.paints(&mut backwards, &[*one]);
        }

        assert_eq!(at_once.written(), one_by_one.written(), "{weave:?}");
        assert_eq!(at_once.written(), backwards.written(), "{weave:?}");
    }
}

#[test]
fn a_kind_laid_out_or_marked_for_another_grid_is_refused_by_its_word() {
    let refused = |weave: Weave, text: &str| Kinds::read_on(weave, text).expect_err("no kinds");

    assert!(matches!(
        refused(Weave::Hexagons, "grass edges 0 4"),
        Error::LayoutOfAnotherGrid {
            line: 1,
            layout: "edges",
            grid: "hexagons"
        }
    ));
    assert!(matches!(
        refused(Weave::Square, "\ngrass counted-sides 0"),
        Error::LayoutOfAnotherGrid { line: 2, .. }
    ));
    assert!(matches!(
        refused(Weave::Hexagons, "grass 4:n"),
        Error::NoSideOfTheGrid { line: 1, .. }
    ));
    assert!(matches!(
        refused(Weave::HexagonsFlat, "grass 4:ne+e"),
        Error::NoSideOfTheGrid { line: 1, .. }
    ));
    assert_eq!(
        on(Weave::Hexagons, "grass 4:ne+e 5:all 6:alone").written(),
        "grass 4:ne+e 5:all 6:alone\n"
    );
    assert!(Kinds::read_on(Weave::Isometric, "grass edges 0 4").is_ok());
}
