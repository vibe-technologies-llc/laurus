use glam::DVec2;

use super::{Bulk, Edge, Filled, Side};
use crate::{
    feels::{Feel, Feels},
    kinds::Kinds,
    lattice::{Lattice, Weave},
    tiles::{Lie, Tiles},
};

fn grid(text: &str) -> Tiles {
    Tiles::read(text).expect("a grid")
}

fn feels(text: &str) -> Feels {
    Feels::read(text, &Kinds::default()).expect("how tiles feel")
}

fn sides(tiles: &str, how: &str) -> Vec<Side> {
    grid(tiles).felt(Lattice::default(), &feels(how)).sides
}

fn enclosed_by(sides: &[Side]) -> f64 {
    sides
        .iter()
        .map(|[from, to]| from.perp_dot(*to) / 2.0)
        .sum()
}

fn is_closed(sides: &[Side]) -> bool {
    let sorted = |end: usize| {
        let mut ends: Vec<[f64; 2]> = sides.iter().map(|side| side[end].to_array()).collect();

        ends.sort_by(|one, other| one.partial_cmp(other).expect("finite"));
        ends
    };

    sorted(0) == sorted(1)
}

fn has(sides: &[Side], from: [f64; 2], to: [f64; 2]) -> bool {
    sides
        .iter()
        .any(|side| *side == [DVec2::from(from), DVec2::from(to)])
}

#[test]
fn what_is_filled_is_ringed_by_as_few_straight_sides_as_it_has() {
    for (tiles, count, area) in [
        ("1 2 3 4\n5 6 7 8\n", 4, 8.0),
        ("1 1 1\n1 . 1\n1 1 1\n", 8, 8.0),
        ("1 .\n. 1\n", 8, 2.0),
    ] {
        let found = sides(tiles, "");

        assert_eq!(found.len(), count, "{found:?}");
        assert_eq!(enclosed_by(&found), area, "{found:?}");
        assert!(is_closed(&found), "{found:?}");
    }

    assert!(sides(". .\n", "").is_empty());
    assert!(
        Tiles::default()
            .felt(Lattice::default(), &Feels::default())
            .sides
            .is_empty()
    );
}

#[test]
fn what_is_filled_is_covered_once_by_boxes() {
    let bulks = grid("1 1 1 .\n1 1 1 .\n1 . 1 1\n")
        .felt(Lattice::default(), &Feels::default())
        .bulks;

    let covered: f64 = bulks
        .iter()
        .map(|bulk| match bulk {
            Bulk::Box([low, high]) => (*high - *low).element_product(),
            Bulk::Wedge(_) => 0.0,
        })
        .sum();

    assert_eq!(
        bulks[0],
        Bulk::Box([DVec2::new(0.0, -2.0), DVec2::new(3.0, 0.0)])
    );
    assert_eq!((bulks.len(), covered), (3, 9.0));
}

#[test]
fn a_slope_of_many_tiles_is_one_side_and_joins_what_is_beside_it() {
    let hill = ". . 8 9 . .\n. 8 1 1 9 .\n1 1 1 1 1 1\n";

    let found = sides(hill, "slope 0 1 8\nslope 1 0 9");

    assert!(has(&found, [3.0, 0.0], [1.0, -2.0]), "{found:?}");
    assert!(has(&found, [5.0, -2.0], [3.0, 0.0]), "{found:?}");
    assert_eq!(found.len(), 7, "{found:?}");
    assert_eq!(enclosed_by(&found), 10.0);
    assert!(is_closed(&found), "{found:?}");
}

#[test]
fn a_gentle_slope_climbs_a_tile_over_several_and_a_ceiling_hangs_down() {
    let slope = sides("4 5 1\n", "slope 0 0.5 4\nslope 0.5 1 5");
    let ceiling = sides("1 6 .\n", "ceiling 1 0 6");
    let half = sides("7 7 1\n", "slope 0.5 0.5 7");

    assert!(has(&slope, [2.0, 0.0], [0.0, -1.0]), "{slope:?}");
    assert_eq!((slope.len(), enclosed_by(&slope)), (4, 2.0), "{slope:?}");
    assert!(has(&ceiling, [1.0, -1.0], [2.0, 0.0]), "{ceiling:?}");
    assert_eq!((ceiling.len(), enclosed_by(&ceiling)), (4, 1.5));
    assert!(has(&half, [2.0, -0.5], [2.0, 0.0]) || has(&half, [2.0, 0.0], [2.0, -0.5]));
    assert_eq!((half.len(), enclosed_by(&half)), (6, 2.0), "{half:?}");
    assert!(is_closed(&slope) && is_closed(&ceiling) && is_closed(&half));
}

#[test]
fn a_platform_is_the_line_along_its_top_and_a_ladder_a_box_and_neither_fills_anything() {
    let felt = grid("4 4 4 5\n. . . 5\n1 6 . 5\n")
        .felt(Lattice::default(), &feels("platform 4\nladder 5\nopen 6"));

    assert_eq!(felt.platforms, [[DVec2::new(3.0, 0.0), DVec2::ZERO]]);
    assert_eq!(
        felt.ladders,
        [[DVec2::new(3.0, -3.0), DVec2::new(4.0, 0.0)]]
    );
    assert_eq!((felt.sides.len(), felt.bulks.len()), (4, 1));
}

#[test]
fn a_part_of_a_map_is_felt_as_it_is_in_the_whole_of_it() {
    let map = grid("1 1 1 1\n1 . . 1\n1 1 8 1\n1 1 1 1\n");
    let how = feels("slope 0 1 8");

    let whole = map.felt(Lattice::default(), &how);
    let parts: f64 = [[0, 0], [2, 0], [0, 2], [2, 2]]
        .into_iter()
        .map(|[column, row]| {
            map.felt_within(
                Lattice::default(),
                &how,
                [column, row],
                [column + 2, row + 2],
            )
            .sides
            .iter()
            .map(|[from, to]| from.distance(*to))
            .sum::<f64>()
        })
        .sum();
    let around: f64 = whole
        .sides
        .iter()
        .map(|[from, to]| from.distance(*to))
        .sum();

    assert!((parts - around).abs() < 1e-9, "{parts} {around}");
}

const SHAPES: [Feel; 7] = [
    Feel::Whole,
    Feel::Slope([0.0, 1.0]),
    Feel::Slope([0.0, 0.5]),
    Feel::Slope([0.5, 0.5]),
    Feel::Slope([0.5, 1.0]),
    Feel::Ceiling([0.5, 0.0]),
    Feel::Ceiling([1.0, 0.5]),
];

fn samples() -> impl Iterator<Item = [f64; 2]> {
    (0..13)
        .flat_map(|row| (0..13).map(move |column| [column, row]))
        .map(|[column, row]: [i32; 2]| {
            [
                (f64::from(column) + 0.37) / 13.4,
                (f64::from(row) + 0.71) / 13.9,
            ]
        })
}

#[test]
fn a_tile_turned_or_mirrored_is_filled_where_the_tile_it_was_is_carried() {
    for feel in SHAPES {
        for lie in Lie::ALL {
            let turned = Filled::of(feel, lie);

            for [along, up] in samples() {
                let [was_along, was_up] = lie.moves_back([along, up]);

                assert_eq!(
                    turned.is_filled_at(along, up),
                    Filled::As(feel).is_filled_at(was_along, was_up),
                    "{feel:?} {lie:?} at {along} {up}"
                );
            }
        }
    }
}

#[test]
fn a_slope_mirrored_rises_the_other_way_and_a_ceiling_turned_over_is_a_floor() {
    let mirrored = Lie::AS_IT_IS.mirrored();
    let over = Lie::AS_IT_IS.turned_right().turned_right();

    assert_eq!(
        Filled::of(Feel::Slope([0.0, 0.5]), mirrored),
        Filled::As(Feel::Slope([0.5, 0.0]))
    );
    assert_eq!(
        Filled::of(Feel::Ceiling([0.5, 1.0]), over),
        Filled::As(Feel::Slope([1.0, 0.5]))
    );
    assert_eq!(
        Filled::of(Feel::Slope([0.5, 0.5]), over),
        Filled::As(Feel::Ceiling([0.5, 0.5]))
    );
    assert!(matches!(
        Filled::of(Feel::Slope([0.5, 0.5]), Lie::AS_IT_IS.turned_right()),
        Filled::Against(_)
    ));
}

#[test]
fn a_platform_a_ladder_and_an_open_tile_stand_as_they_did_however_they_lie() {
    for feel in [Feel::Platform, Feel::Ladder, Feel::Open, Feel::Whole] {
        for lie in Lie::ALL {
            assert_eq!(Filled::of(feel, lie), Filled::As(feel), "{feel:?} {lie:?}");
        }
    }
}

#[test]
fn each_way_of_a_shape_is_ringed_by_closed_sides_that_hold_as_much_as_it_did() {
    for (feels, filled) in [
        ("slope 0 1 1", 0.5),
        ("slope 0.5 0.5 1", 0.5),
        ("slope 0 0.5 1", 0.25),
        ("ceiling 0.5 1 1", 0.75),
    ] {
        for word in ["1", "1r", "1rr", "1l", "1m", "1mr", "1mrr", "1ml"] {
            let found = sides(word, feels);

            assert!(is_closed(&found), "{feels} {word}: {found:?}");
            assert_eq!(enclosed_by(&found), filled, "{feels} {word}: {found:?}");
        }
    }
}

#[test]
fn walls_and_floors_of_turned_halves_join_across_cells_and_are_bare_where_nothing_lies_against() {
    let half = "slope 0.5 0.5 1";
    let upright = sides("1r\n1r\n", half);
    let side_by_side = sides("1r 1r\n", half);
    let mirrored_apart = sides("1l 1r\n", half);

    assert_eq!(upright.len(), 4, "{upright:?}");
    assert_eq!(side_by_side.len(), 8, "{side_by_side:?}");
    assert_eq!(mirrored_apart.len(), 4, "{mirrored_apart:?}");

    for found in [upright, side_by_side, mirrored_apart] {
        assert!(is_closed(&found), "{found:?}");
    }
}

#[test]
fn a_turned_half_holds_up_water_only_where_it_reaches_the_edge() {
    let left = Filled::of(Feel::Slope([0.5, 0.5]), Lie::AS_IT_IS.turned_right());
    let right = Filled::of(Feel::Slope([0.5, 0.5]), Lie::AS_IT_IS.turned_left());

    assert_eq!(left.covers(Edge::Bottom), [0.0, 0.5]);
    assert_eq!(right.covers(Edge::Bottom), [0.5, 1.0]);
    assert!(left.holds_up(&left));
    assert!(!left.holds_up(&right));
}

fn on(weave: Weave) -> Lattice {
    Lattice::plain(weave)
}

fn area_of(bulk: &Bulk) -> f64 {
    match bulk {
        Bulk::Box([low, high]) => (*high - *low).element_product(),

        Bulk::Wedge(corners) => {
            corners
                .iter()
                .zip(corners.iter().cycle().skip(1))
                .map(|(one, other)| one.perp_dot(*other))
                .sum::<f64>()
                / 2.0
        }
    }
}

fn area_of_a_cell(weave: Weave) -> f64 {
    area_of(&Bulk::Wedge(on(weave).corners([0, 0])))
}

#[test]
fn the_outline_of_every_grid_is_closed_and_encloses_as_much_as_its_whole_tiles_cover() {
    let maps = [
        ("1 1 1\n1 . 1\n1 1 1\n", 8.0),
        ("1 .\n. 1\n", 2.0),
        ("1 1 1 1\n1 1 1 1\n1 1 1 1\n", 12.0),
        (". 1 .\n1 1 1\n. . 1\n1 . .\n", 6.0),
    ];

    for weave in Weave::ALL {
        for (tiles, count) in maps {
            let felt = grid(tiles).felt(on(weave), &Feels::default());
            let covered: f64 = felt.bulks.iter().map(area_of).sum();
            let area = count * area_of_a_cell(weave);

            assert!((enclosed_by(&felt.sides) - area).abs() < 1e-9, "{weave:?}");
            assert!((covered - area).abs() < 1e-9, "{weave:?}");
            assert!(felt.bulks.iter().all(|bulk| area_of(bulk) > 0.0));
        }
    }
}

#[test]
fn no_side_is_felt_between_two_whole_hexagons_nor_where_one_beside_it_is_open() {
    for weave in [Weave::Hexagons, Weave::HexagonsFlat] {
        let whole = |tiles: &str, how: &str| grid(tiles).felt(on(weave), &feels(how)).sides.len();

        assert_eq!(whole("1\n", ""), 6);
        assert_eq!(whole("1 1\n", ""), 10);
        assert_eq!(whole("1 2\n", "open 2"), 6);
        assert_eq!(whole("1 2\n", "open 1-2"), 0);
    }
}

#[test]
fn a_straight_wall_of_diamonds_is_one_side_however_long() {
    let felt = grid("1 1 1 1 1 1 1 1\n").felt(on(Weave::Isometric), &Feels::default());

    assert_eq!((felt.sides.len(), felt.bulks.len()), (4, 1));
    assert!(has(&felt.sides, [3.5, -2.25], [4.0, -2.0]));
}

#[test]
fn a_part_of_a_map_of_hexagons_is_felt_as_it_is_in_the_whole() {
    let map = grid("1 1 . 1 1\n. 1 1 . 1\n1 1 1 1 .\n1 . . 1 1\n");

    for weave in [Weave::Hexagons, Weave::HexagonsFlat] {
        let whole = map.edges_within(weave, &Feels::default(), [0, 0], [5, 4]);
        let parts: Vec<Side> = [[[0, 0], [3, 2]], [[3, 0], [5, 2]], [[0, 2], [5, 4]]]
            .into_iter()
            .flat_map(|[from, to]| map.edges_within(weave, &Feels::default(), from, to).leaning)
            .collect();

        assert_eq!(parts.len(), whole.leaning.len());
        assert!(whole.leaning.iter().all(|side| parts.contains(side)));
    }
}
