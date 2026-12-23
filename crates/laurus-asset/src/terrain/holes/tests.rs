use std::{collections::BTreeMap, sync::Arc};

use glam::{Vec2, Vec3};
use laurus_core::Corner;

use crate::terrain::{
    Area, Beside, Brush, Covering, Does, Ground, Heights, Lay, Sides, Sowing, Stroke, Tile, TileId,
};

const LAY: Lay = Lay {
    across: 256.0,
    rises: 40.0,
    aside: Vec2::ZERO,
};
const SAMPLES: u32 = 257;
const HALF: f32 = 128.0;

#[derive(Clone, Copy)]
struct Mouth {
    at: Vec2,
    radius: f32,
}

const MOUTHS: [Mouth; 4] = [
    Mouth {
        at: Vec2::new(-60.0, -60.0),
        radius: 23.0,
    },
    Mouth {
        at: Vec2::new(0.3, 0.8),
        radius: 9.0,
    },
    Mouth {
        at: Vec2::new(70.0, 11.0),
        radius: 1.4,
    },
    Mouth {
        at: Vec2::new(41.0, 90.0),
        radius: 4.0,
    },
];

fn hills() -> Arc<Heights> {
    Arc::new(Heights::made(SAMPLES, SAMPLES, |x, z| {
        0.5 + 0.3 * (x as f32 * 0.05).sin() * (z as f32 * 0.04).cos()
    }))
}

fn opened(mouths: &[Mouth]) -> Arc<Heights> {
    let mut picture = Arc::new(hills().filled_like(0.0));

    for mouth in mouths {
        let mut stroke = Stroke::over(picture, LAY.across, LAY.across);
        let brush = Brush {
            radius: mouth.radius,
            softness: 0.5,
        };

        stroke.goes(mouth.at + HALF, 0.0, &brush, Does::Opens);
        picture = Arc::clone(stroke.heights());
    }

    picture
}

fn pierced(picture: Arc<Heights>) -> Ground {
    Ground::of(hills(), LAY, &[]).pierced_by(Some(picture)).0
}

fn metres_inside(mouths: &[Mouth], at: Vec2) -> f32 {
    mouths
        .iter()
        .map(|mouth| mouth.radius - mouth.at.distance(at))
        .fold(f32::NEG_INFINITY, f32::max)
}

fn all_tiles(ground: &Ground) -> Vec<TileId> {
    let mut found = vec![ground.whole()];
    let mut next = 0;

    while next < found.len() {
        let parts: Vec<TileId> = ground.parts_of(found[next]).collect();

        found.extend(parts);
        next += 1;
    }

    found
}

fn corners_of(tile: &Tile) -> Vec<Corner> {
    tile.corners
        .as_chunks()
        .0
        .iter()
        .map(|corner| tile.grid.unpacked(corner))
        .collect()
}

fn triangles_of(tile: &Tile) -> Vec<[Vec3; 3]> {
    let corners = corners_of(tile);

    tile.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|triangle| triangle.map(|corner| Vec3::from(corners[corner as usize].position)))
        .collect()
}

fn flat(at: Vec3) -> Vec2 {
    Vec2::new(at.x, at.z)
}

fn area_from_above(triangle: &[Vec3; 3]) -> f32 {
    let [a, b, c] = triangle.map(flat);

    (b - a).perp_dot(c - a).abs() * 0.5
}

#[test]
fn a_hole_is_open_at_every_level_by_no_more_and_no_less_than_the_tile_says_it_is_off() {
    let ground = pierced(opened(&MOUTHS));
    let mut most_seen = 0.0_f32;

    for id in all_tiles(&ground) {
        let tile = ground.cut(id).expect("a tile");
        let off_by = ground.off_by(id) + 0.12;

        for triangle in triangles_of(&tile) {
            let is_a_skirt = area_from_above(&triangle) < 1e-3;
            let middle = (triangle[0] + triangle[1] + triangle[2]) / 3.0;

            for at in triangle.iter().chain([&middle]).copied().map(flat) {
                let inside = metres_inside(&MOUTHS, at);

                assert!(
                    inside <= off_by,
                    "{id:?} {is_a_skirt} {at} {inside} {off_by}"
                );

                most_seen = most_seen.max(inside);
            }
        }

        let [least, most] = ground.around(id);
        let covered: f32 = triangles_of(&tile).iter().map(area_from_above).sum();

        let of_the_tile = (most.x - least.x) * (most.z - least.z);

        let within = |by: f32| {
            let steps = 128;
            let is_open = |step: u32| {
                let share = Vec2::new(
                    ((step % steps) as f32 + 0.5) / steps as f32,
                    ((step / steps) as f32 + 0.5) / steps as f32,
                );

                metres_inside(&MOUTHS, flat(least) + share * (flat(most) - flat(least))) > by
            };

            (0..steps * steps).filter(|step| is_open(*step)).count() as f32 / (steps * steps) as f32
                * of_the_tile
        };

        let slack = of_the_tile * 2e-3;

        assert!(of_the_tile - covered <= within(-off_by) + slack, "{id:?}");
        assert!(of_the_tile - covered >= within(off_by) - slack, "{id:?}");
    }

    assert!(most_seen > 0.0);
}

#[test]
fn a_hole_too_small_for_a_coarse_tile_makes_it_off_by_as_much_as_the_hole_reaches() {
    let small = [MOUTHS[2]];
    let flat = Arc::new(Heights::made(SAMPLES, SAMPLES, |_, _| 0.5));
    let whole = Ground::of(Arc::clone(&flat), LAY, &[]);

    let (ground, _) =
        Ground::of(Arc::clone(whole.heights()), LAY, &[]).pierced_by(Some(opened(&small)));

    let over_it = |level: u32| {
        let across = (64 << level) as f32;
        let [x, z] = (small[0].at + HALF)
            .to_array()
            .map(|at| (at / across) as u32);

        TileId { level, x, z }
    };

    assert_eq!(ground.off_by(over_it(0)), 0.0);

    let coarsest = ground.whole().level;

    assert!(ground.off_by(over_it(coarsest)) >= small[0].radius * 0.7);
    assert!(ground.off_by(over_it(coarsest)) <= small[0].radius + 1.5);
    assert_eq!(
        ground.off_by(TileId {
            level: 1,
            x: 0,
            z: 0
        }),
        0.0
    );

    for id in all_tiles(&whole) {
        assert_eq!(whole.off_by(id), 0.0);
    }
}

#[test]
fn tiles_beside_one_another_have_the_same_rim_where_they_meet_and_no_skirt_hangs_across_a_hole() {
    let ground = pierced(opened(&MOUTHS));
    let mut rims: BTreeMap<(u32, [i64; 2]), Vec<[i64; 2]>> = BTreeMap::new();
    let mut hung = 0;

    for id in all_tiles(&ground).into_iter().filter(|id| id.level < 2) {
        let tile = ground.cut(id).expect("a tile");
        let [least, most] = ground.around(id);

        for triangle in triangles_of(&tile) {
            if area_from_above(&triangle) >= 1e-3 {
                continue;
            }

            hung += 1;

            for at in triangle.map(flat) {
                assert!(metres_inside(&MOUTHS, at) < ground.off_by(id) + 0.12);
            }
        }

        for corner in corners_of(&tile) {
            let at = Vec3::from(corner.position);
            let rounded = |at: f32| (at * 50.0).round() as i64;

            for (axis, edges) in [(0, [least.x, most.x]), (2, [least.z, most.z])] {
                let along = at[2 - axis];
                let is_on_a_sample = (along - along.round()).abs() < 5e-3;

                for edge in edges {
                    if (at[axis] - edge).abs() < 5e-3 && !is_on_a_sample && edge.abs() < HALF {
                        rims.entry((id.level * 2 + axis as u32, [rounded(edge), rounded(along)]))
                            .or_default()
                            .push([i64::from(id.x), i64::from(id.z)]);
                    }
                }
            }
        }
    }

    assert!(hung > 1000);
    assert!(rims.len() >= 4, "{}", rims.len());

    for ((level, at), mut tiles) in rims {
        tiles.sort_unstable();
        tiles.dedup();

        assert_eq!(tiles.len(), 2, "{level} {at:?}");
    }
}

fn is_as_if_made_whole(partly: &Ground) {
    let (whole, _) = Ground::of(Arc::clone(partly.heights()), LAY, partly.coverings())
        .pierced_by(partly.holes().cloned());

    for id in all_tiles(&whole) {
        assert_eq!(partly.off_by(id), whole.off_by(id), "{id:?}");
        assert_eq!(partly.is_all_open(id), whole.is_all_open(id), "{id:?}");
        assert!(partly.cut(id) == whole.cut(id), "{id:?}");
    }
}

#[test]
fn a_hole_opened_widened_and_closed_in_part_is_the_one_made_whole_and_other_tiles_stay() {
    let whole = Ground::of(hills(), LAY, &[]);
    let steps = [
        Some(opened(&MOUTHS[1..2])),
        Some(opened(&MOUTHS)),
        Some(opened(&MOUTHS[2..])),
        None,
    ];
    let mut before = Ground::of(Arc::clone(whole.heights()), LAY, &[]);

    for picture in steps {
        let (same, touched) = before.changed_to(hills(), &[], Beside::default());
        let (after, pierced) = same.pierced_by(picture);

        let touched = touched.along_with(pierced);

        assert!(touched.within.is_some());

        is_as_if_made_whole(&after);

        let mut stay = 0;

        for id in all_tiles(&after) {
            if after.is_cut_as_before(&before, &touched, id) {
                stay += 1;

                assert!(after.cut(id) == before.cut(id), "{id:?}");
            }
        }

        assert!(
            stay > 0
                || touched
                    .within
                    .is_some_and(|area| area.most[0] - area.least[0] > 128)
        );

        before = after;
    }

    assert!(before.holes().is_none());

    for id in all_tiles(&whole) {
        assert!(before.cut(id) == whole.cut(id));
    }
}

#[test]
fn a_black_picture_or_one_of_another_size_opens_nothing_and_a_white_one_leaves_nothing() {
    let black = hills().filled_like(0.0);
    let of_another_size = Heights::made(65, 65, |_, _| 1.0);

    for picture in [black, of_another_size.clone()] {
        let ground = pierced(Arc::new(picture));

        assert!(ground.holes().is_none() && ground.pierced().is_none());
        assert!(!ground.is_all_open(ground.whole()));
    }

    assert!(of_another_size.fits_as_holes_in(&hills()).is_err());

    let gone = pierced(Arc::new(hills().filled_like(1.0)));

    assert_eq!(gone.height_at(3.0, 4.0), None);
    assert!(gone.height_as_if_whole(3.0, 4.0).is_some());

    for id in all_tiles(&gone) {
        assert!(gone.is_all_open(id) && gone.cut(id).is_none());
        assert_eq!(gone.off_by(id), Ground::of(hills(), LAY, &[]).off_by(id));
    }
}

#[test]
fn what_is_felt_around_a_hole_is_what_is_drawn_there_and_the_height_asked_for_ends_at_its_rim() {
    let ground = pierced(opened(&MOUTHS));
    let felt = ground.pierced().expect("holes");
    let half = f64::from(HALF);

    let cells = felt.cells_left_out.len() as f64;
    let kept: f64 = felt
        .triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|corner| felt.corners[corner as usize] * half * 2.0);

            let [across, down] = [b - a, c - a];

            assert!(a.y >= 0.0 && down.cross(across).y < 0.0);

            (across.x * down.z - across.z * down.x).abs() * 0.5
        })
        .sum();
    let drawn: f64 = all_tiles(&ground)
        .into_iter()
        .filter(|id| id.level == 0)
        .flat_map(|id| triangles_of(&ground.cut(id).expect("a tile")))
        .map(|triangle| f64::from(area_from_above(&triangle)))
        .sum();
    let open = half * half * 4.0 - drawn;

    assert!((cells - kept - open).abs() < 0.5, "{cells} {kept} {open}");

    for mouth in MOUTHS {
        for turn in 0..32 {
            let toward = Vec2::from_angle(turn as f32 * 0.2);
            let height = |radius: f32| {
                let at = mouth.at + toward * radius;

                ground.height_at(at.x, at.y)
            };

            assert_eq!(height(mouth.radius - 0.15), None);
            assert!(height(mouth.radius + 0.15).is_some());
        }
    }
}

#[test]
fn a_stroke_opens_what_its_ring_goes_over_at_any_number_of_frames_and_closes_it_again() {
    let brush = Brush {
        radius: 7.0,
        softness: 0.9,
    };
    let [from, to] = [Vec2::new(60.0, 60.0), Vec2::new(150.0, 100.0)];

    let drawn = |over: Arc<Heights>, frames: u32, does: Does| {
        let mut stroke = Stroke::over(over, LAY.across, LAY.across);

        stroke.goes(from, 0.0, &brush, does);

        for frame in 1..=frames {
            let share = frame as f32 / frames as f32;

            stroke.goes(from.lerp(to, share), 1.0 / frames as f32, &brush, does);
        }

        Arc::clone(stroke.heights())
    };
    let black = Arc::new(hills().filled_like(0.0));

    let once = drawn(Arc::clone(&black), 60, Does::Opens);

    for (picture, frames) in [(&once, 60), (&drawn(Arc::clone(&black), 7, Does::Opens), 7)] {
        let ground = pierced(Arc::clone(picture));

        for x in 0..SAMPLES {
            for z in 0..SAMPLES {
                let at = Vec2::new(x as f32, z as f32);
                let along = to - from;

                let share = ((at - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                let inside = brush.radius - at.distance(from + along * share);

                if inside.abs() > 0.2 {
                    let is_open = ground.height_at(at.x - HALF, at.y - HALF).is_none();

                    assert_eq!(is_open, inside > 0.0, "{frames} {at} {inside}");
                }
            }
        }
    }

    let closed = drawn(once, 60, Does::Closes);

    assert!(pierced(closed).holes().is_none());
}

#[test]
fn nothing_grows_over_a_hole_and_as_much_as_ever_beside_it() {
    let whole = Ground::of(hills(), LAY, &[]);
    let ground = pierced(opened(&MOUTHS));
    let sowing = Sowing {
        a_square_metre: 2.0,
        sizes: [1.0, 1.0],
        leans: 0.0,
        sinks: 0.0,
        gathers: 0.0,
        number: 3,
        grows: Covering {
            flattest: 0.0,
            steepest: 90.0,
            lowest: None,
            highest: None,
            painted: None,
        },
    };
    let [least, most] = [Vec2::splat(-100.0), Vec2::splat(20.0)];

    let mut wanted = whole.grown_between(&sowing, least, most);

    wanted.retain(|grown| ground.height_at(grown.at.x, grown.at.z).is_some());

    let grown = ground.grown_between(&sowing, least, most);

    assert_eq!(grown, wanted);
    assert!(
        grown
            .iter()
            .all(|one| metres_inside(&MOUTHS, flat(one.at)) < 0.15)
    );
    assert!(grown.len() + 1000 < whole.grown_between(&sowing, least, most).len());

    let area = ground.grows_otherwise_in(&whole).expect("a place");

    assert!(area.touches(Area {
        least: [60, 60],
        most: [70, 70]
    }));
    assert_eq!(ground.grows_otherwise_in(&ground), None);
}

#[test]
fn a_hole_over_the_border_of_two_grounds_is_cut_alike_by_both() {
    let heights = hills();
    let mouth = |at: Vec2| Mouth { at, radius: 11.0 };

    let west = opened(&[mouth(Vec2::new(HALF - 3.0, 20.0)), MOUTHS[1]]);
    let east = opened(&[mouth(Vec2::new(-HALF - 3.0, 22.0))]);
    let nothing: Option<Arc<Heights>> = None;

    let beside = |right: i32, holes: Option<Arc<Heights>>| {
        Sides::from_each(|side| (side.toward() == [right, 0]).then(|| holes.clone()))
    };
    let together = [
        heights.holes_drawn_together(Some(&west), &beside(1, Some(Arc::clone(&east)))),
        heights.holes_drawn_together(Some(&east), &beside(-1, Some(Arc::clone(&west)))),
    ];
    let [left, right] = together.map(|picture| pierced(picture.expect("holes")));

    let rims = |ground: &Ground, edge: f32, level: u32| {
        let mut found: Vec<i64> = all_tiles(ground)
            .into_iter()
            .filter(|id| id.level == level)
            .flat_map(|id| corners_of(&ground.cut(id).expect("a tile")))
            .filter(|corner| (corner.position[0] - edge).abs() < 5e-3)
            .map(|corner| (corner.position[2] * 100.0).round() as i64)
            .filter(|along| along % 100 != 0)
            .collect();

        found.sort_unstable();
        found.dedup();
        found
    };

    for level in 0..=2 {
        let of_the_left = rims(&left, HALF, level);
        let of_the_right = rims(&right, -HALF, level);

        assert_eq!(of_the_left.len(), 2, "{level} {of_the_left:?}");

        for (one, other) in of_the_left.iter().zip(&of_the_right) {
            assert!((one - other).abs() <= 1, "{level} {one} {other}");
        }
    }

    let alone = heights.holes_drawn_together(Some(&west), &beside(1, nothing.clone()));
    let whole = heights.holes_drawn_together(None, &beside(-1, Some(west)));

    assert!(pierced(whole.expect("a picture")).holes().is_none());
    assert!(
        pierced(alone.expect("a picture"))
            .height_at(HALF, 20.0)
            .is_some()
    );
    assert!(
        heights
            .holes_drawn_together(None, &beside(1, nothing))
            .is_none()
    );
}
