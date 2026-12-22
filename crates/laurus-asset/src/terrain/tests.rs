use std::{collections::BTreeMap, sync::Arc};

use glam::{DVec2, DVec3, Vec2, Vec3};
use laurus_core::Corner;

use super::{
    Area, Bed, Beside, Covering, Ground, Heights, Lay, Neighbour, Road, Side, Sides, Sowing, Tile,
    TileId, Touched,
};

const LAY: Lay = Lay {
    across: 300.0,
    rises: 50.0,
    aside: Vec2::ZERO,
};

fn hills(wide: u32, deep: u32) -> Heights {
    Heights::made(wide, deep, |x, z| {
        0.5 + 0.3 * (x as f32 * 0.11).sin() * (z as f32 * 0.07).cos() + 0.1 * (x as f32 * 0.9).sin()
    })
}

fn corners_of(tile: &Tile) -> Vec<Corner> {
    tile.corners
        .as_chunks()
        .0
        .iter()
        .map(|corner| tile.grid.unpacked(corner))
        .collect()
}

fn all_below(ground: &Ground, of: TileId) -> Vec<TileId> {
    let mut found = vec![of];
    let mut next = 0;

    while next < found.len() {
        let parts: Vec<TileId> = ground.parts_of(found[next]).collect();

        found.extend(parts);
        next += 1;
    }

    found
}

#[test]
fn the_finest_tiles_hold_every_sample_where_it_is_and_cover_the_ground_once() {
    let heights = Arc::new(hills(151, 90));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[]);

    let mut covered = 0.0;

    for id in all_below(&ground, ground.whole())
        .into_iter()
        .filter(|id| id.level == 0)
    {
        let tile = ground.cut(id).expect("a tile");
        let corners = corners_of(&tile);

        for triangle in tile.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| Vec3::from(corners[index as usize].position));

            let spanned = (b - a).cross(c - a);

            if spanned.normalize_or_zero().y < 0.1 {
                continue;
            }

            covered += spanned.y * 0.5;

            for place in [a, b, c] {
                let inside = LAY.size(&heights) * 0.49999;
                let held = place.clamp(-inside, inside);
                let known = LAY
                    .height_at(&heights, held.x, held.z)
                    .expect("a place on it");

                assert!((known - place.y).abs() < 0.02, "{known} {place}");
            }
        }

        assert!(ground.off_by(id) == 0.0);
    }

    let size = LAY.size(&heights);

    assert!((covered - size.x * size.z).abs() < size.x * size.z * 1e-3);
}

#[test]
fn a_coarser_tile_is_off_by_no_more_than_it_says_and_no_less_than_its_parts() {
    let heights = Arc::new(hills(257, 257));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[]);
    let whole = ground.whole();

    assert!(ground.off_by(whole) > 0.5);

    for id in all_below(&ground, whole) {
        let tile = ground.cut(id).expect("a tile");
        let corners = corners_of(&tile);
        let off_by = ground.off_by(id);
        let [least, most] = ground.around(id);

        for part in ground.parts_of(id) {
            assert!(ground.off_by(part) <= off_by);
        }

        for triangle in tile.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| Vec3::from(corners[index as usize].position));

            let middle = (a + b + c) / 3.0;

            if (b - a).cross(c - a).normalize_or_zero().y < 0.1 {
                continue;
            }

            let known = LAY
                .height_at(&heights, middle.x, middle.z)
                .expect("a place on it");

            assert!((known - middle.y).abs() <= off_by + 0.01);
            assert!(middle.y > least.y - 0.01 && middle.y < most.y + 0.01);
        }
    }
}

#[test]
fn a_skirt_hangs_below_the_edge_of_whatever_lies_beside_it() {
    let heights = Arc::new(hills(257, 257));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[]);
    let coarse = ground
        .parts_of(ground.whole())
        .next()
        .expect("a part of the whole");

    for id in ground.parts_of(coarse) {
        let mut lowest: BTreeMap<[i64; 2], f32> = BTreeMap::new();
        let tile = ground.cut(id).expect("a tile");

        for corner in corners_of(&tile) {
            let [x, y, z] = corner.position;

            let at = [x, z].map(|part| (part * 100.0).round() as i64);
            let held = lowest.entry(at).or_insert(y);

            *held = held.min(y);
        }

        let [least, most] = ground.around(id);

        for ([x, z], y) in lowest {
            let [x, z] = [x, z].map(|part| part as f32 / 100.0);

            let is_at_the_edge = [x - least.x, most.x - x, z - least.z, most.z - z]
                .into_iter()
                .any(|away| away.abs() < 0.02);

            if is_at_the_edge {
                let known = LAY.height_at(&heights, x, z).expect("a place on it");

                assert!(y <= known - ground.off_by(coarse));
            }
        }
    }
}

#[test]
fn a_texture_of_a_tile_goes_on_past_its_edge_as_the_next_one_begins() {
    let heights = Arc::new(hills(513, 513));
    let ground = Ground::of(heights, LAY, &[]);
    let tile = ground
        .cut(TileId {
            level: 2,
            x: 0,
            z: 0,
        })
        .expect("a tile");

    assert_eq!((tile.leans.width, tile.leans.levels.len()), (264, 3));
    assert!((tile.texels_a_metre * 300.0 / 2.0 - 256.0 / 264.0).abs() < 1e-3);

    let corners = corners_of(&tile);
    let [least, most] = corners.iter().fold(
        [f32::INFINITY, f32::NEG_INFINITY],
        |[least, most], corner| [least.min(corner.at[0]), most.max(corner.at[0])],
    );

    assert!((least - 4.0 / 264.0).abs() < 1e-6 && (most - 260.0 / 264.0).abs() < 1e-6);
}

fn covering(painted: Option<Heights>) -> Covering {
    Covering {
        flattest: 0.0,
        steepest: 40.0,
        lowest: None,
        highest: Some(35.0),
        painted: painted.map(Arc::new),
    }
}

fn is_as_if_made_whole(partly: &Ground, before: &Ground, touched: &Touched) -> usize {
    let whole = Ground::among(
        Arc::clone(partly.heights()),
        partly.lay(),
        partly.coverings(),
        partly.beside().clone(),
    );
    let mut as_before = 0;

    for id in all_below(&whole, whole.whole()) {
        assert_eq!(partly.off_by(id), whole.off_by(id), "{id:?}");
        assert_eq!(partly.around(id), whole.around(id), "{id:?}");

        let cut = partly.cut(id);

        assert!(cut == whole.cut(id), "{id:?}");

        if partly.is_cut_as_before(before, touched, id) {
            as_before += 1;

            assert!(cut == before.cut(id), "{id:?}");
        }
    }

    as_before
}

#[test]
fn a_ground_changed_in_part_is_the_one_made_whole_tile_for_tile() {
    let heights = Arc::new(hills(300, 190));
    let painted = Heights::made(151, 120, |x, _| if x < 75 { 1.0 } else { 0.25 });
    let coverings = [covering(None), covering(Some(painted.clone()))];

    let ground = Ground::of(Arc::clone(&heights), LAY, &coverings);

    for (least, most) in [
        ([0, 0], [3, 3]),
        ([127, 128], [128, 170]),
        ([299, 0], [299, 189]),
    ] {
        let area = Area { least, most };
        let raised = heights.with(area, |x, z| (heights.steps_at(x, z) * 0.5) as u16);
        let (changed, touched) = ground.changed_to(Arc::new(raised), &coverings, Beside::default());

        assert_eq!(touched.within, Some(area));
        assert!(is_as_if_made_whole(&changed, &ground, &touched) > 0);

        let (back, _) = changed.changed_to(Arc::clone(&heights), &coverings, Beside::default());

        is_as_if_made_whole(&back, &changed, &touched);
    }

    let dab = Area {
        least: [70, 10],
        most: [80, 22],
    };
    let repainted = [
        covering(None),
        covering(Some(painted.with(dab, |_, _| u16::MAX / 2))),
    ];
    let (changed, touched) = ground.changed_to(Arc::clone(&heights), &repainted, Beside::default());

    assert!(is_as_if_made_whole(&changed, &ground, &touched) > 4);

    let all = [covering(None), covering(None)];
    let (unpainted, touched) = ground.changed_to(heights, &all, Beside::default());

    is_as_if_made_whole(&unpainted, &ground, &touched);
}

#[test]
fn a_sheet_painted_whole_lies_as_none_does() {
    let heights = Arc::new(hills(257, 257));
    let ground = Ground::of(Arc::clone(&heights), LAY, &[covering(None)]);
    let sheet = heights.filled_like(1.0);

    let (changed, touched) =
        ground.changed_to(heights, &[covering(Some(sheet))], Beside::default());

    assert!(touched.is_none());

    is_as_if_made_whole(&changed, &ground, &touched);
}

type Lands = BTreeMap<[i32; 2], Ground>;

const EACH_AS_ITS_OWN: [Option<usize>; 4] = [Some(0), Some(1), Some(2), Some(3)];

fn beside(lands: &Lands, [right, down]: [i32; 2]) -> Beside {
    Beside::from_each(|side| {
        let toward = side.toward();

        lands
            .get(&[right + toward[0], down + toward[1]])
            .map(|other| Neighbour {
                relief: Arc::new(other.relief().only_at_the_edge(side.back().toward())),
                covers: EACH_AS_ITS_OWN,
            })
    })
}

fn lay_of([right, down]: [i32; 2]) -> Lay {
    let size = Vec2::splat(LAY.across);

    Lay {
        aside: size * Vec2::new(right as f32, down as f32),
        ..LAY
    }
}

fn drawn_together(pictures: &BTreeMap<[i32; 2], Arc<Heights>>, coverings: &[Covering]) -> Lands {
    let alone: Lands = pictures
        .iter()
        .map(|(at, heights)| {
            let others = Sides::from_each(|side| {
                let toward = side.toward();

                pictures
                    .get(&[at[0] + toward[0], at[1] + toward[1]])
                    .cloned()
            });
            let together = heights
                .drawn_together_with(&others)
                .map_or_else(|| Arc::clone(heights), Arc::new);

            (*at, Ground::of(together, lay_of(*at), coverings))
        })
        .collect();

    alone
        .iter()
        .map(|(at, ground)| {
            let (among, _) =
                ground.changed_to(Arc::clone(ground.heights()), coverings, beside(&alone, *at));

            (*at, among)
        })
        .collect()
}

fn four_pictures_that_differ() -> BTreeMap<[i32; 2], Arc<Heights>> {
    [[0, 0], [1, 0], [0, 1], [1, 1]]
        .into_iter()
        .map(|[right, down]| {
            let tilts = 0.02 * (right * 2 + down) as f32;
            let heights = Heights::made(257, 257, |x, z| {
                let [x, z] = [x as i32 + right * 256, z as i32 + down * 256].map(|at| at as f32);

                0.4 + tilts + 0.2 * (x * 0.021).sin() * (z * 0.017).cos() + 0.03 * (x * 0.4).sin()
            });

            ([right, down], Arc::new(heights))
        })
        .collect()
}

fn along_the_edge(ground: &Ground, level: u32, side: Side) -> BTreeMap<[u32; 2], [u32; 4]> {
    let quads = ground.heights().wide() - 1;
    let step = 1 << level;
    let toward = side.toward();

    let samples = (0..=quads / step).map(|at| at * step);
    let edge = |toward: i32| if toward < 0 { 0 } else { quads };

    let places: Vec<[u32; 2]> = match toward {
        [0, down] => samples.map(|x| [x, edge(down)]).collect(),
        [right, 0] => samples.map(|z| [edge(right), z]).collect(),
        [right, down] => vec![[edge(right), edge(down)]],
    };

    places
        .into_iter()
        .map(|[x, z]| {
            let (place, normal) = ground.stands(x, z, step);
            let [nx, ny, nz] = normal.to_array();
            let along = [(x, toward[0]), (z, toward[1])]
                .map(|(at, toward)| if toward == 0 { at } else { 0 });

            (along, [place.y, nx, ny, nz].map(f32::to_bits))
        })
        .collect()
}

#[test]
fn heights_and_normals_where_two_grounds_meet_are_the_same_from_both_sides_at_any_two_levels() {
    let lands = drawn_together(&four_pictures_that_differ(), &[covering(None)]);
    let mut compared = 0;

    for (at, ground) in &lands {
        for side in Side::all() {
            let toward = side.toward();
            let Some(other) = lands.get(&[at[0] + toward[0], at[1] + toward[1]]) else {
                continue;
            };
            let back = side.back();

            assert_eq!(back.toward(), toward.map(|toward| -toward));

            for level in 0..=ground.whole().level {
                let mine = along_the_edge(ground, level, side);

                assert!(!mine.is_empty());

                for theirs in 0..=other.whole().level {
                    for (place, seen) in along_the_edge(other, theirs, back) {
                        if let Some(mine) = mine.get(&place) {
                            compared += 1;

                            assert_eq!(*mine, seen, "{at:?} {side:?} {level} {theirs} {place:?}");
                        }
                    }
                }
            }
        }
    }

    assert!(compared > 2000, "{compared}");
}

#[test]
fn a_texture_where_two_grounds_meet_is_of_the_same_cells_from_both_sides() {
    let split = Heights::made(
        257,
        257,
        |x, z| {
            if (x / 32 + z / 32) % 2 == 0 { 1.0 } else { 0.0 }
        },
    );
    let coverings = [covering(None), covering(Some(split))];
    let lands = drawn_together(&four_pictures_that_differ(), &coverings);

    let [left, right] = [[0, 0], [1, 0]].map(|at| &lands[&at]);

    for level in 0..=5 {
        let cells = 256_i64 >> level;

        for down in -4..cells + 4 {
            for across in -4..4 {
                let seen_from_the_left = left.cell(level, [cells + across, down]);
                let seen_from_the_right = right.cell(level, [across, down]);

                let is_known_to_both = (0..cells).contains(&down) || down >= cells;

                if is_known_to_both {
                    assert_eq!(
                        seen_from_the_left, seen_from_the_right,
                        "{level} {across} {down}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_ground_whose_neighbour_changed_is_the_one_made_whole_and_only_its_edge_is_cut_anew() {
    let coverings = [covering(None)];
    let lands = drawn_together(&four_pictures_that_differ(), &coverings);
    let [left, right] = [[0, 0], [1, 0]].map(|at| &lands[&at]);

    let without = left.changed_to(Arc::clone(left.heights()), &coverings, Beside::default());
    let kept = is_as_if_made_whole(&without.0, left, &without.1);

    assert!(kept > 4, "{kept}");

    for (area, all_stay) in [
        (
            Area {
                least: [1, 40],
                most: [9, 50],
            },
            false,
        ),
        (
            Area {
                least: [250, 3],
                most: [255, 9],
            },
            true,
        ),
    ] {
        let heights = right.heights();
        let raised = heights.with(area, |x, z| heights.steps_at(x, z) as u16 + 900);
        let (changed, _) = right.changed_to(Arc::new(raised), &coverings, right.beside().clone());

        let mut among: Lands = lands
            .iter()
            .filter(|(at, _)| **at != [1, 0])
            .map(|(at, ground)| {
                (
                    *at,
                    Ground::among(
                        Arc::clone(ground.heights()),
                        ground.lay(),
                        &coverings,
                        Beside::default(),
                    ),
                )
            })
            .collect();

        among.insert([1, 0], changed);

        let (after, touched) = left.changed_to(
            Arc::clone(left.heights()),
            &coverings,
            beside(&among, [0, 0]),
        );
        let all = all_below(left, left.whole());
        let finest = |id: &&TileId| id.level == 0;

        is_as_if_made_whole(&after, left, &touched);

        let stay = all
            .iter()
            .filter(finest)
            .filter(|id| after.is_cut_as_before(left, &touched, **id))
            .count();

        assert_eq!(stay == all.iter().filter(finest).count(), all_stay);
    }
}

const ACROSS_THE_HILLS: [DVec3; 4] = [
    DVec3::new(-160.0, 20.0, -30.0),
    DVec3::new(-50.0, 26.0, 20.0),
    DVec3::new(40.0, 31.0, -25.0),
    DVec3::new(170.0, 24.0, 40.0),
];
const TRACK: Bed = Bed {
    wide: 6.0,
    shoulders: 5.0,
    sinks: 0.0,
    clears: 0.5,
};

fn crossed(bed: Bed) -> (Ground, Road) {
    let heights = Heights::made(301, 301, |x, z| {
        0.5 + 0.2 * (x as f32 * 0.11).sin() * (z as f32 * 0.07).cos()
    });
    let road = Road::through(&ACROSS_THE_HILLS, bed).expect("a road");

    let laid = heights
        .crossed_by(&LAY, std::slice::from_ref(&road))
        .expect("it goes over it");

    let ground = Ground::of(Arc::new(laid), LAY, &[]).crossed_by(Arc::from([road.clone()]));

    (ground, road)
}

fn down_the_middle(road: &Road) -> impl Iterator<Item = (DVec3, DVec2)> {
    road.stations().windows(2).step_by(5).filter_map(|pair| {
        let goes = pair[1] - pair[0];
        let aside = DVec2::new(-goes.z, goes.x).normalize();

        (pair[0].x.abs() < 140.0).then_some((pair[0], aside))
    })
}

fn height_beside(ground: &Ground, at: DVec3, aside: DVec2) -> f64 {
    let place = DVec2::new(at.x, at.z) + aside;

    f64::from(
        ground
            .height_at(place.x as f32, place.y as f32)
            .expect("a place on it"),
    )
}

#[test]
fn a_road_is_flat_across_and_as_high_as_its_points_and_the_ground_rises_to_what_it_was_beside_it() {
    let (ground, road) = crossed(TRACK);
    let step = f64::from(LAY.rises / 65_535.0);
    let mut looked_at = 0;

    for (at, aside) in down_the_middle(&road) {
        looked_at += 1;

        for metres in [-3.0, -1.7, 0.0, 0.6, 2.2, 3.0] {
            let height = height_beside(&ground, at, aside * metres);

            assert!(
                (height - at.y).abs() < step * 2.0 + 0.02,
                "{at} {metres}: {height}"
            );
        }
    }

    assert!(looked_at > 30, "{looked_at}");

    let was = Heights::made(301, 301, |x, z| {
        0.5 + 0.2 * (x as f32 * 0.11).sin() * (z as f32 * 0.07).cos()
    });

    assert!(ground.heights().differs_in(&was).is_some());
    assert_eq!(ground.heights().at(150, 10), was.at(150, 10));
    assert_eq!(ground.heights().at(20, 290), was.at(20, 290));
}

#[test]
fn a_bed_is_as_deep_as_it_says_in_its_middle_and_its_banks_stand_over_the_water() {
    let bed = Bed {
        sinks: 2.0,
        wide: 10.0,
        ..TRACK
    };
    let (ground, road) = crossed(bed);

    assert!(road.stations().is_sorted_by(|one, other| one.y >= other.y));

    for (at, aside) in down_the_middle(&road) {
        assert!((height_beside(&ground, at, DVec2::ZERO) - at.y + 2.0).abs() < 0.12);

        for side in [-1.0, 1.0] {
            let bank = height_beside(&ground, at, aside * side * 5.5);

            assert!(bank > at.y + 0.1, "{at} {bank}");
        }
    }
}

#[test]
fn no_plant_stands_on_a_road_and_as_many_as_ever_stand_beside_it() {
    let (ground, road) = crossed(TRACK);
    let sowing = Sowing {
        a_square_metre: 2.0,
        sizes: [1.0, 1.0],
        leans: 0.0,
        sinks: 0.0,
        gathers: 0.0,
        number: 7,
        grows: Covering {
            steepest: 90.0,
            highest: None,
            ..covering(None)
        },
    };
    let mut beside = 0;
    let mut metres = 0.0;

    for (at, aside) in down_the_middle(&road) {
        let within = |least: f64, most: f64| {
            let middle = DVec2::new(at.x, at.z);

            ground
                .grown_between(&sowing, (middle - 9.0).as_vec2(), (middle + 9.0).as_vec2())
                .into_iter()
                .filter(|grown| {
                    let from = DVec2::new(f64::from(grown.at.x), f64::from(grown.at.z)) - middle;
                    let along = from.dot(DVec2::new(aside.y, -aside.x));

                    along.abs() < 1.0 && (least..most).contains(&from.dot(aside).abs())
                })
                .count()
        };

        assert_eq!(within(0.0, 3.4), 0, "{at}");

        beside += within(4.5, 8.5);
        metres += 2.0 * 4.0 * 2.0;
    }

    let a_square_metre = beside as f64 / metres;

    assert!((a_square_metre - 2.0).abs() < 0.3, "{a_square_metre}");
}
