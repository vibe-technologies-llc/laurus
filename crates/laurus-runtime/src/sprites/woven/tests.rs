use std::collections::{BTreeMap, BTreeSet};

use glam::{DVec2, DVec3, Mat3};
use laurus_core::{BYTES_OF_A_CORNER, Corner};
use laurus_scene::{At, Lattice, Standing, Tilemap, Tiles, Weave};

use super::Woven;
use crate::sprites::{
    METRES_A_LAYER, Tiled,
    ranks::Ranks,
    tiled::{Cut, Seen, TILES_A_CHUNK, Tileset},
};

const NO_SQUARES: [Weave; 3] = [Weave::Isometric, Weave::Hexagons, Weave::HexagonsFlat];
const WIDE: usize = 70;
const HIGH: usize = 90;

fn all_of_one(wide: usize, high: usize) -> Tiles {
    Tiles::read(&vec!["1 ".repeat(wide); high].join("\n")).expect("a grid")
}

fn a_map(weave: Weave, pixels_high: Option<u32>, tiles: Tiles) -> Tilemap {
    Tilemap {
        grid: weave.name().to_owned(),
        tiles: tiles.into(),
        metres: 0.5,
        pixels: 32,
        pixels_high,
        ..Tilemap::default()
    }
}

fn standing(turned_by: f32) -> Standing {
    Standing {
        at: DVec3::new(-3.0, 5.0, 0.0),
        turned: Mat3::from_rotation_z(turned_by) * 1.5,
    }
}

fn corners_of(cut: &Cut) -> Vec<Corner> {
    cut.corners
        .as_chunks::<BYTES_OF_A_CORNER>()
        .0
        .iter()
        .map(|bytes| cut.grid.unpacked(bytes))
        .collect()
}

fn is_shown(tilemap: &Tilemap, stands: &Standing, seen: &Seen, cell: At) -> bool {
    let lattice = Lattice::of(tilemap);
    let foot = lattice.foot(cell);
    let high = lattice.high_of_a_picture(tilemap);

    (0..=4)
        .flat_map(|across| (0..=8).map(move |up| [across, up]))
        .any(|[across, up]| {
            let share = DVec2::new(f64::from(across) / 4.0, high * f64::from(up) / 8.0);
            let at = (foot + share) * f64::from(tilemap.metres);
            let in_the_world = stands.at + stands.turned.as_dmat3() * at.extend(0.0);
            let away = (in_the_world.truncate() - seen.middle).abs();

            away.cmple(seen.half).all()
        })
}

#[test]
fn a_window_brings_every_tile_it_shows_and_ranks_it_even_where_its_foot_is_under_the_edge() {
    let tiles = all_of_one(WIDE, HIGH);

    for weave in NO_SQUARES {
        for pixels_high in [None, Some(20), Some(120)] {
            let tilemap = a_map(weave, pixels_high, tiles.clone());
            let woven = Woven::of(&tilemap).expect("no squares");

            for step in 0..24 {
                let stands = standing(if step % 3 == 0 { 0.4 } else { 0.0 });
                let [least, most] = woven.reach(&tiles).map(|corner| stands.point(corner));
                let share = f64::from(step) / 23.0;

                let seen = Seen {
                    middle: least.lerp(most, share).truncate() + DVec2::new(0.31, -0.17),
                    half: DVec2::new(4.0, 2.3),
                };

                let chunks = woven.seen_in(&tiles, &stands, &seen);
                let [first, last] = woven.ranks_seen_in(&stands, &seen);

                for row in 0..HIGH as i64 {
                    for column in 0..WIDE as i64 {
                        if !is_shown(&tilemap, &stands, &seen, [column, row]) {
                            continue;
                        }

                        let chunk = [column, row].map(|at| at as u32 / TILES_A_CHUNK);

                        assert!(chunks.has(chunk), "{weave:?} {step} {column} {row}");
                        assert!(
                            (first..=last).contains(&weave.rank([column, row])),
                            "{weave:?} {step} {column} {row}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_tile_is_drawn_from_the_foot_of_its_cell_as_high_as_its_picture_in_every_chunk() {
    let tiles = all_of_one(WIDE, HIGH);

    for weave in NO_SQUARES {
        for pixels_high in [None, Some(96)] {
            let tilemap = a_map(weave, pixels_high, tiles.clone());
            let lattice = Lattice::of(&tilemap);
            let woven = Woven::of(&tilemap).expect("no squares");

            let [_, pixels_high] = lattice.pixels_of_a_picture(&tilemap);
            let tileset = Tileset::smooth(64, pixels_high, lattice.pixels_of_a_picture(&tilemap));
            let level = Standing {
                at: DVec3::ZERO,
                turned: Mat3::IDENTITY,
            };

            for chunk in [[0, 0], [3, 1], [4, 5]] {
                let from = woven.chunk_stood(&level, chunk);
                let mut feet = BTreeSet::new();
                let near = |at: DVec2| (at * 1e2).to_array().map(|along| along.round() as i64);

                for rank in woven.ranks_of(&tiles, chunk) {
                    let cut = woven.cut(&rank, tileset, Some).expect("tiles");

                    for quad in corners_of(&cut).chunks(4) {
                        let [top, foot] = [&quad[1], &quad[3]].map(|corner| {
                            from.truncate()
                                + DVec2::new(
                                    f64::from(corner.position[0]),
                                    f64::from(corner.position[1]),
                                )
                        });

                        let size = top - foot;
                        let high = lattice.high_of_a_picture(&tilemap) * 0.5;

                        assert!((size - DVec2::new(0.5, high)).length() < 1e-3);
                        assert!(feet.insert(near(foot)));
                    }
                }

                let [first_column, first_row] = chunk.map(|at| i64::from(at * TILES_A_CHUNK));
                let last =
                    |first: i64, many: usize| (first + i64::from(TILES_A_CHUNK)).min(many as i64);

                let expected: Vec<DVec2> = (first_row..last(first_row, HIGH))
                    .flat_map(|row| {
                        (first_column..last(first_column, WIDE)).map(move |column| [column, row])
                    })
                    .map(|cell| lattice.foot(cell) * 0.5)
                    .collect();

                assert_eq!(feet.len(), expected.len());

                for foot in expected {
                    let [x, y] = near(foot);

                    assert!(
                        (-1..=1)
                            .any(|across| (-1..=1)
                                .any(|down| feet.contains(&[x + across, y + down]))),
                        "{weave:?} {chunk:?} {foot}"
                    );
                }
            }
        }
    }
}

#[test]
fn only_a_map_whose_pictures_rise_out_of_their_cells_is_parted_by_rank_and_no_two_parts_are_one() {
    let tiles = all_of_one(WIDE, HIGH);

    for weave in NO_SQUARES {
        let flat = Woven::of(&a_map(weave, None, tiles.clone())).expect("no squares");
        let risen = Woven::of(&a_map(weave, Some(96), tiles.clone())).expect("no squares");

        assert!(!flat.rises() && risen.rises());
        assert_eq!(flat.ranks_of(&tiles, [0, 0]).len(), 1);

        let parts: Vec<(i64, u32)> = [[0, 0], [1, 0], [0, 1], [4, 5]]
            .into_iter()
            .flat_map(|chunk| risen.ranks_of(&tiles, chunk))
            .map(|rank| (rank.rank.expect("a rank"), rank.first_of(|_| true)))
            .collect();
        let firsts: BTreeSet<u32> = parts.iter().map(|(_, first)| *first).collect();

        assert!(parts.len() > 50, "{}", parts.len());
        assert_eq!(firsts.len(), parts.len());

        for (rank, first) in parts {
            let cell = [first as i64 % WIDE as i64, first as i64 / WIDE as i64];

            assert_eq!(weave.rank(cell), rank);
        }
    }

    assert!(Woven::of(&a_map(Weave::Square, Some(96), tiles)).is_none());
}

#[test]
fn what_walks_between_two_walls_stands_before_the_one_behind_it_and_behind_the_one_before_it() {
    for weave in NO_SQUARES {
        let tilemap = Tilemap {
            layer: 3,
            ..a_map(weave, Some(96), all_of_one(WIDE, HIGH))
        };
        let lattice = Lattice::of(&tilemap);
        let stands = standing(0.0);

        let mut tiled = Tiled::of(&tilemap);

        for walked in 0..40 {
            let cell = [walked % 9 + 20, walked + 20];
            let feet =
                stands.at + stands.turned.as_dmat3() * (lattice.middle(cell) * 0.5).extend(0.0);
            let seen = Seen {
                middle: feet.truncate(),
                half: DVec2::new(3.0, 1.7),
            };

            tiled.ranks_what_is_seen(&[stands], &[seen]);

            let among = tiled.among_it(&stands, feet);
            let layer = 3.0 * METRES_A_LAYER;
            let depth_of = |cell: At| layer + tiled.nearer_by(Some(weave.rank(cell)));

            assert!((layer..layer + METRES_A_LAYER).contains(&among));

            for side in weave.around() {
                let beside = weave.beside(cell, *side);
                let is_before = lattice.middle(beside).y < lattice.middle(cell).y - 1e-6;

                assert_eq!(depth_of(beside) > among, is_before, "{weave:?} {side:?}");
            }

            assert!(depth_of(cell) < among);
        }
    }
}

#[test]
fn what_stands_among_flat_tiles_is_before_all_of_them_and_under_the_next_layer() {
    for weave in Weave::ALL {
        let tiled = Tiled::of(&a_map(weave, None, all_of_one(4, 4)));
        let stands = standing(0.0);

        for at in [stands.at, stands.at - DVec3::Y * 40.0] {
            let among = tiled.among_it(&stands, at);

            assert!(among > 0.0 && among < METRES_A_LAYER);
        }
    }
}

#[test]
fn at_the_far_corner_of_the_largest_map_a_nearer_row_is_nearer_the_eye() {
    const LONGEST: i64 = 4096;

    for weave in NO_SQUARES {
        let tilemap = a_map(weave, Some(96), Tiles::default());
        let woven = Woven::of(&tilemap).expect("no squares");
        let lattice = Lattice::of(&tilemap);
        let stands = standing(0.0);

        for corner in [[0, 0], [LONGEST - 1, 0], [0, LONGEST - 1], [LONGEST - 1; 2]] {
            let middle =
                stands.at + stands.turned.as_dmat3() * (lattice.middle(corner) * 0.5).extend(0.0);
            let seen = Seen {
                middle: middle.truncate(),
                half: DVec2::new(8.0, 4.5),
            };
            let window = woven.ranks_seen_in(&stands, &seen);
            let ranks = Ranks::default().seen_in(&[window]);

            let depths: BTreeMap<i64, f64> = (window[0]..=window[1])
                .map(|rank| (rank, ranks.nearer_by(rank)))
                .collect();
            let of = |cell: At| depths.get(&weave.rank(cell)).copied();

            assert!(of(corner).is_some(), "{weave:?} {corner:?}");

            for side in weave.around() {
                let beside = weave.beside(corner, *side);
                let is_before = lattice.middle(beside).y < lattice.middle(corner).y - 1e-6;

                if is_before {
                    assert!(of(beside) > of(corner), "{weave:?} {corner:?}");
                }
            }
        }
    }
}
