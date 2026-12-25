use std::collections::BTreeSet;

use glam::DVec2;

use super::{At, Lattice, Weave};
use crate::{
    error::Error, id::Id, kinds::Sides, parts::Tilemap, registry::Registry, scene::Scene,
    tiles::Lie,
};

const TALL: f64 = 0.8;
const FAR: i64 = 2_000_000;

fn lattices() -> impl Iterator<Item = Lattice> {
    Weave::ALL
        .into_iter()
        .flat_map(|weave| [Lattice::plain(weave), Lattice { weave, high: TALL }])
        .filter(|lattice| !lattice.weave.is_square() || lattice.high == 1.0)
}

fn cells_around(middle: At, reach: i64) -> impl Iterator<Item = At> {
    (-reach..=reach).flat_map(move |row| {
        (-reach..=reach).map(move |column| [middle[0] + column, middle[1] + row])
    })
}

fn area(corners: &[DVec2]) -> f64 {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(one, other)| one.perp_dot(*other))
        .sum::<f64>()
        * 0.5
}

fn overlap([least, most]: [DVec2; 2], [low, high]: [DVec2; 2]) -> bool {
    least.x < high.x && low.x < most.x && least.y < high.y && low.y < most.y
}

fn box_of(corners: &[DVec2]) -> [DVec2; 2] {
    corners.iter().fold(
        [DVec2::INFINITY, DVec2::NEG_INFINITY],
        |[least, most], corner| [least.min(*corner), most.max(*corner)],
    )
}

fn tilemap(grid: &str) -> Tilemap {
    Tilemap {
        grid: grid.to_owned(),
        ..Tilemap::default()
    }
}

#[test]
fn every_cell_is_found_again_by_its_middle_and_by_what_lies_just_within_its_corners() {
    for lattice in lattices() {
        for middle in [[0, 0], [FAR, -FAR], [-FAR + 1, FAR + 1]] {
            for cell in cells_around(middle, 7) {
                let at = lattice.middle(cell);

                assert_eq!(lattice.cell_at(at), cell, "{lattice:?}");

                for corner in lattice.corners(cell) {
                    let within = corner.lerp(at, 1e-3);
                    let beyond = corner.lerp(at, -1e-3);

                    assert_eq!(lattice.cell_at(within), cell, "{lattice:?}");
                    assert_ne!(lattice.cell_at(beyond), cell, "{lattice:?}");
                }
            }
        }
    }
}

#[test]
fn a_point_on_a_border_belongs_to_one_of_the_two_cells_that_share_it() {
    for lattice in lattices() {
        for cell in cells_around([3, 4], 4) {
            let corners = lattice.corners(cell);

            for (at, side) in lattice.weave.sides().iter().enumerate() {
                let next = corners[(at + 1) % corners.len()];
                let halfway = corners[at].midpoint(next);
                let found = lattice.cell_at(halfway);

                assert!(
                    [cell, lattice.weave.beside(cell, *side)].contains(&found),
                    "{lattice:?} {cell:?} {found:?}"
                );
            }
        }
    }
}

#[test]
fn a_neighbour_across_a_side_shares_it_the_other_way_round_and_has_the_cell_for_its_own() {
    for weave in Weave::ALL {
        for cell in cells_around([-1, 2], 5) {
            let beside: BTreeSet<At> = weave
                .around()
                .iter()
                .map(|side| weave.beside(cell, *side))
                .collect();

            assert_eq!(beside.len(), weave.around().len());
            assert!(!beside.contains(&cell));

            for side in weave.around() {
                assert_eq!(weave.beside(weave.beside(cell, *side), side.across()), cell);
            }

            for (at, side) in weave.sides().iter().enumerate() {
                let count = weave.sides().len();
                let [from, to] = weave.side_of(cell, at);
                let other = weave.side_of(weave.beside(cell, *side), at + count / 2);

                assert_eq!([to, from], other, "{weave:?} {cell:?}");
            }
        }
    }
}

#[test]
fn a_cell_is_drawn_round_against_the_clock_and_as_large_as_its_grid_says() {
    for lattice in lattices() {
        let share = match lattice.weave {
            Weave::Square => 1.0,
            Weave::Isometric => 0.5,
            Weave::Hexagons | Weave::HexagonsFlat => 0.75,
        };

        let corners = lattice.corners([5, 3]);
        let [least, most] = box_of(&corners);

        assert!((area(&corners) - share * lattice.high).abs() < 1e-9);
        assert!((least - lattice.foot([5, 3])).length() < 1e-9);
        assert!((most - least - DVec2::new(1.0, lattice.high)).length() < 1e-9);
    }
}

#[test]
fn a_hexagon_that_says_no_height_is_regular_and_a_diamond_is_half_as_high_as_wide() {
    for weave in [Weave::Hexagons, Weave::HexagonsFlat] {
        let corners = Lattice::plain(weave).corners([2, 1]);
        let first = corners[0].distance(corners[1]);

        for (one, other) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            assert!((one.distance(*other) - first).abs() < 1e-9);
        }
    }

    let diamond = Lattice::plain(Weave::Isometric);

    assert_eq!(diamond.high(), 0.5);
    assert_eq!(diamond.middle([1, 0]), DVec2::new(0.5, -0.5));
    assert_eq!(diamond.middle([0, 1]), DVec2::new(-0.5, -0.5));
}

#[test]
fn a_window_holds_every_cell_it_shows_wherever_it_lies() {
    for lattice in lattices() {
        for step in 0..60 {
            let least = DVec2::new(
                f64::from(step) * 0.137 - 3.0,
                f64::from(step) * -0.219 + 2.0,
            );
            let window = [least, least + DVec2::new(3.3, 2.1)];
            let [from, to] = lattice.cells_within(window);

            for cell in cells_around(lattice.cell_at(least), 12) {
                let corners = lattice.corners(cell);
                let is_seen = overlap(window, box_of(&corners))
                    && corners
                        .iter()
                        .chain([&lattice.middle(cell)])
                        .any(|at| at.cmpge(window[0]).all() && at.cmple(window[1]).all());
                let is_within = (0..2).all(|axis| (from[axis]..=to[axis]).contains(&cell[axis]));

                assert!(!is_seen || is_within, "{lattice:?} {cell:?} {window:?}");
            }

            assert!((to[0] - from[0]).max(to[1] - from[1]) < 14, "{lattice:?}");
        }
    }
}

#[test]
fn the_bounds_of_a_map_are_those_of_its_cells() {
    for lattice in lattices() {
        for size in [[1, 1], [4, 1], [1, 4], [3, 2], [2, 5]] {
            let corners: Vec<DVec2> = (0..size[1] as i64)
                .flat_map(|row| (0..size[0] as i64).map(move |column| [column, row]))
                .flat_map(|cell| lattice.corners(cell))
                .collect();

            let [least, most] = lattice.bounds(size);
            let [low, high] = box_of(&corners);

            assert!((least - low).length() < 1e-9, "{lattice:?} {size:?}");
            assert!((most - high).length() < 1e-9, "{lattice:?} {size:?}");
        }
    }
}

#[test]
fn a_cell_nearer_the_foot_is_of_a_later_rank_and_those_level_with_one_another_share_theirs() {
    for lattice in lattices() {
        for middle in [[0, 0], [-7, 8], [4095, 4095]] {
            for one in cells_around(middle, 4) {
                for other in cells_around(middle, 4) {
                    let lower = lattice.middle(one).y - lattice.middle(other).y;
                    let ranks = lattice.weave.rank(other) - lattice.weave.rank(one);

                    if lower.abs() < 1e-6 {
                        assert_eq!(ranks, 0, "{lattice:?}");
                    } else {
                        assert_eq!(ranks > 0, lower > 0.0, "{lattice:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_ranks_between_two_heights_are_those_of_the_cells_there() {
    for lattice in lattices() {
        let [first, last] = lattice.ranks_between(-6.3, -2.2);

        for cell in cells_around([0, 0], 20) {
            let foot = lattice.foot(cell).y;
            let is_there = foot < -2.2 - 1e-6 && foot + lattice.high > -6.3 + 1e-6;
            let is_told = (first..=last).contains(&lattice.weave.rank(cell));

            assert!(!is_there || is_told, "{lattice:?} {cell:?}");
        }
    }
}

#[test]
fn a_line_goes_from_one_cell_to_another_by_neighbours_and_no_longer_than_it_must() {
    for weave in Weave::ALL {
        for from in [[0, 0], [2, 3]] {
            for to in cells_around([0, 0], 9) {
                let line = weave.line(from, to);

                assert_eq!((line.first(), line.last()), (Some(&from), Some(&to)));

                for pair in line.windows(2) {
                    assert!(
                        weave
                            .around()
                            .iter()
                            .any(|side| weave.beside(pair[0], *side) == pair[1]),
                        "{weave:?} {pair:?}"
                    );
                }

                let once: BTreeSet<At> = line.iter().copied().collect();

                assert_eq!(once.len(), line.len());
            }
        }
    }
}

#[test]
fn what_is_carried_elsewhere_keeps_its_shape_whatever_row_it_lands_on() {
    for lattice in lattices() {
        let weave = lattice.weave;

        for to in cells_around([4, -3], 3) {
            for cell in cells_around([0, 0], 3) {
                let from = [1, 1];
                let carried = weave.carried(cell, from, to);

                let before = lattice.middle(cell) - lattice.middle(from);
                let after = lattice.middle(carried) - lattice.middle(to);

                assert!((before - after).length() < 1e-9, "{lattice:?}");
                assert_eq!(weave.carried(carried, to, from), cell);
            }
        }
    }
}

#[test]
fn a_map_grown_from_where_it_may_keeps_every_cell_in_its_place() {
    for lattice in lattices() {
        for wanted in cells_around([-3, -4], 4) {
            let corner = lattice.weave.may_grow_from(wanted);
            let moved = lattice.origin(corner);

            assert!(corner[0] <= wanted[0] && corner[1] <= wanted[1]);

            for cell in cells_around([2, 2], 3) {
                let anew = [cell[0] - corner[0], cell[1] - corner[1]];
                let stays = lattice.middle(anew) + moved - lattice.middle(cell);

                assert!(stays.length() < 1e-9, "{lattice:?}");
            }
        }
    }
}

#[test]
fn what_is_mirrored_is_the_picture_of_what_it_was() {
    for lattice in lattices() {
        let weave = lattice.weave;
        let size = [4, 3];

        let [wide, high] = weave.size_mirrored(size);

        for begins in [[0, 0], [1, 1]] {
            let placed = weave.begins_mirrored(begins, size[0] as i64);
            let sums: BTreeSet<i64> = (0..high)
                .flat_map(|row| (0..wide).map(move |column| [column, row]))
                .map(|to| {
                    let from = weave.mirrored_from(to, size[0]);
                    let of = |begins: At, [column, row]: [usize; 2]| {
                        lattice.middle([begins[0] + column as i64, begins[1] + row as i64])
                    };

                    let (was, is) = (of(begins, from), of(placed, to));

                    assert!(
                        (was.y
                            - is.y
                            - (of(begins, weave.mirrored_from([0, 0], size[0])).y
                                - of(placed, [0, 0]).y))
                            .abs()
                            < 1e-9,
                        "{weave:?}"
                    );

                    ((was.x + is.x) * 1e3).round() as i64
                })
                .collect();

            assert_eq!(sums.len(), 1, "{weave:?} {begins:?}");
        }
    }
}

#[test]
fn only_squares_are_turned_and_every_grid_mirrors() {
    let turned = Lie::ALL
        .into_iter()
        .filter(|lie| lie.quarters() != 0)
        .count();

    assert!(turned > 0);

    for weave in Weave::ALL {
        let laid = Lie::ALL.into_iter().filter(|lie| weave.lays(*lie)).count();

        assert_eq!(
            laid,
            if weave.is_square() {
                Lie::ALL.len()
            } else {
                Lie::ALL.len() - turned
            }
        );
    }
}

#[test]
fn a_grid_no_one_knows_is_told_by_its_word_and_its_cells_are_square() {
    let unknown = tilemap("triangles");

    assert!(matches!(
        Weave::of(&unknown),
        Err(Error::NoGridOfTiles { word }) if word == "triangles"
    ));
    assert_eq!(Lattice::of(&unknown), Lattice::default());
    assert_eq!(Lattice::of(&Tilemap::default()), Lattice::default());
}

#[test]
fn a_picture_is_as_high_as_said_and_else_as_its_cell_and_that_of_a_square_as_wide() {
    let mut iso = Tilemap {
        pixels: 32,
        ..tilemap("isometric")
    };

    let lattice = Lattice::of(&iso);

    assert_eq!(lattice.pixels_of_a_picture(&iso), [32, 16]);
    assert_eq!(lattice.high_of_a_picture(&iso), 0.5);

    iso.pixels_high = Some(48);

    assert_eq!(lattice.pixels_of_a_picture(&iso), [32, 48]);
    assert_eq!(lattice.high_of_a_picture(&iso), 1.5);

    iso.grid = "square".to_owned();
    iso.metres_high = Some(3.0);

    assert_eq!(Lattice::of(&iso), Lattice::default());
    assert_eq!(Lattice::of(&iso).pixels_of_a_picture(&iso), [32, 32]);
}

#[test]
fn the_height_of_a_cell_that_makes_no_sense_is_bounded() {
    for high in [f32::NAN, f32::INFINITY, 0.0, -4.0, 1e30] {
        let said = Tilemap {
            metres_high: Some(high),
            ..tilemap("hexagons")
        };
        let lattice = Lattice::of(&said);

        assert!(lattice.high() > 0.0 && lattice.high() <= 1e3, "{high}");
        assert_eq!(lattice.cell_at(lattice.middle([3, 5])), [3, 5]);
    }
}

#[test]
fn a_side_is_marked_where_it_is_seen() {
    assert_eq!(Weave::Isometric.side_shown_toward([1, -1]), Some(Sides::N));
    assert_eq!(Weave::Square.side_shown_toward([1, -1]), Some(Sides::NE));
    assert_eq!(Weave::Hexagons.side_shown_toward([0, -1]), None);
    assert_eq!(Weave::HexagonsFlat.side_shown_toward([1, 0]), None);

    for lattice in lattices() {
        for away in cells_around([0, 0], 1).filter(|away| *away != [0, 0]) {
            let Some(side) = lattice.weave.side_shown_toward(away) else {
                continue;
            };
            let toward =
                lattice.middle(lattice.weave.beside([0, 0], side)) - lattice.middle([0, 0]);

            assert!(toward.x * away[0] as f64 >= -1e-9, "{lattice:?} {away:?}");
            assert!(toward.y * -away[1] as f64 >= -1e-9, "{lattice:?} {away:?}");
        }
    }
}

const FROM_BEFORE_THERE_WERE_GRIDS: &str = r#"laurus = "scene"
version = 1

[entities.ground]
tilemap = { feels = "slope 0 1 3", kinds = "grass edges 0 4", metres = 0.5, pixels = 128, tiles = """
1 1r 2
. 3m 12rr
""", tileset = "tiles.png" }
"#;

#[test]
fn a_tilemap_written_before_there_were_grids_is_of_squares_and_is_written_to_the_byte_as_it_was() {
    let registry = Registry::default();
    let scene = Scene::read(FROM_BEFORE_THERE_WERE_GRIDS, &registry).expect("a scene");
    let tilemap: Tilemap = scene.entities[&Id::new("ground").expect("an id")]
        .part()
        .expect("a tilemap");

    assert_eq!(scene.written(&registry), FROM_BEFORE_THERE_WERE_GRIDS);
    assert_eq!(Lattice::of(&tilemap), Lattice::default());
    assert_eq!(
        Lattice::of(&tilemap).pixels_of_a_picture(&tilemap),
        [128, 128]
    );
}
