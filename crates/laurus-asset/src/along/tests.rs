use std::{collections::BTreeSet, f64::consts::TAU, sync::atomic::AtomicU32};

use glam::{DVec3, Vec2, Vec3};
use laurus_core::{BYTES_OF_A_CORNER, spot_of_a_corner};

use super::{
    Drawn, Knot, MOST_IN_A_ROW, Outline, Skin, Spacing, Stands, Strip, Track, Way, row_along,
    runs::{Joined, runs_of},
};
use crate::{
    library::{Library, Made},
    tidied::place_of,
};

const WALL: [Vec2; 4] = [
    Vec2::new(-0.25, -0.2),
    Vec2::new(0.25, -0.2),
    Vec2::new(0.2, 1.2),
    Vec2::new(-0.2, 1.2),
];
const OF_THE_WALL: [[u32; 3]; 2] = [[0, 1, 2], [0, 2, 3]];
const WINDS: [DVec3; 6] = [
    DVec3::new(0.0, 0.0, 0.0),
    DVec3::new(20.0, 2.0, -3.0),
    DVec3::new(23.0, 3.0, -9.0),
    DVec3::new(18.0, 3.0, -14.0),
    DVec3::new(-10.0, -1.0, -15.0),
    DVec3::new(-60.0, 4.0, 10.0),
];
const SPACING: Spacing = Spacing {
    every: 2.0,
    aside: 0.0,
    above: 0.0,
    turned: 0.0,
    upright: true,
    turned_unevenly: 0.0,
    sized_unevenly: 0.0,
    number: 0,
    at_each_point: false,
};

fn knots(points: &[DVec3]) -> Vec<Knot> {
    points
        .iter()
        .map(|at| Knot {
            at: *at,
            rolled: 0.0,
        })
        .collect()
}

fn way(knots: &[Knot]) -> Way<'_> {
    Way {
        knots,
        closes: false,
        upright: false,
        longest: 4.0,
    }
}

fn through(points: &[DVec3]) -> Track {
    Track::through(&way(&knots(points))).expect("a track")
}

fn wall(aside: f32, covers: f32) -> Skin {
    let outline = Outline {
        corners: &WALL,
        triangles: &OF_THE_WALL,
    };

    Skin::of(&[outline], aside, covers, true)
}

fn round(sides: usize, radius: f32) -> Skin {
    let corners: Vec<Vec2> = (0..sides)
        .map(|side| Vec2::from_angle(side as f32 * std::f32::consts::TAU / sides as f32) * radius)
        .collect();
    let triangles: Vec<[u32; 3]> = (1..sides as u32 - 1)
        .map(|side| [0, side, side + 1])
        .collect();

    let outline = Outline {
        corners: &corners,
        triangles: &triangles,
    };

    Skin::of(&[outline], 0.0, 1.0, true)
}

fn edges_that_are_open(strip: &Strip) -> BTreeSet<[[i32; 3]; 2]> {
    let step = strip.grid.half / f32::from(i16::MAX);
    let mut open = BTreeSet::new();

    for triangle in strip.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|corner| {
            (Vec3::from(strip.corners[corner as usize].position) / step)
                .to_array()
                .map(|along| along.round() as i32)
        });

        for edge in [[a, b], [b, c], [c, a]] {
            if !open.remove(&[edge[1], edge[0]]) {
                open.insert(edge);
            }
        }
    }

    open
}

fn moved_by(open: BTreeSet<[[i32; 3]; 2]>, by: [i32; 3]) -> BTreeSet<[[i32; 3]; 2]> {
    open.into_iter()
        .map(|edge| edge.map(|end| [0, 1, 2].map(|axis| end[axis] + by[axis])))
        .collect()
}

#[test]
fn parts_meet_with_no_crack_and_leave_nothing_open_but_the_ends() {
    for (closes, upright) in [(false, false), (false, true), (true, false), (true, true)] {
        let knots = knots(&WINDS);
        let track = Track::through(&Way {
            closes,
            upright,
            ..way(&knots)
        })
        .expect("a track");

        let drawn = Drawn::of(track, wall(0.0, 1.0));
        let step = f64::from(drawn.strip(&drawn.parts[0]).grid.half) / f64::from(i16::MAX);

        assert!(drawn.parts.len() > 5);

        let mut open = BTreeSet::new();

        for part in &drawn.parts {
            let by = (part.middle / step)
                .to_array()
                .map(|along| along.round() as i32);

            for edge in moved_by(edges_that_are_open(&drawn.strip(part)), by) {
                if !open.remove(&[edge[1], edge[0]]) {
                    open.insert(edge);
                }
            }
        }

        assert!(open.is_empty(), "{closes} {upright} {open:?}");
    }
}

#[test]
fn a_part_keeps_where_it_meets_the_next_however_coarse_it_is_drawn() {
    let drawn = Drawn::of(through(&WINDS), round(24, 0.4));
    let part = drawn
        .parts
        .iter()
        .max_by_key(|part| drawn.strip(part).indices.len())
        .expect("a part");

    let strip = drawn.strip(part);
    let borders: BTreeSet<[i32; 3]> = edges_that_are_open(&strip).into_iter().flatten().collect();

    let model = strip.cooked().expect("a model");
    let mesh = &model.meshes[0];
    let (corners, _) = mesh.corners.as_chunks::<BYTES_OF_A_CORNER>();

    let coarsest: BTreeSet<[i32; 3]> = mesh
        .hierarchy
        .off_by_at_most(f32::MAX)
        .flat_map(|cluster| cluster.corners.to_vec())
        .map(|corner| place_of(&corners[corner as usize]).map(i32::from))
        .collect();

    assert_eq!(borders.len(), 48);
    assert!(borders.is_subset(&coarsest));
    assert!(
        mesh.hierarchy.triangles_at_the_coarsest() < mesh.triangles() as u64,
        "{} of {}",
        mesh.hierarchy.triangles_at_the_coarsest(),
        mesh.triangles()
    );
}

#[test]
fn a_frame_does_not_twist_over_a_loop() {
    let looped: Vec<DVec3> = [DVec3::new(-20.0, 0.0, 0.0)]
        .into_iter()
        .chain((0..=8).map(|eighth| {
            let turn = f64::from(eighth) / 8.0 * TAU;

            DVec3::new(
                turn.sin() * 5.0,
                5.0 - turn.cos() * 5.0,
                f64::from(eighth) * 0.1,
            )
        }))
        .chain([DVec3::new(20.0, 0.0, 0.8)])
        .collect();

    let track = through(&looped);
    let top = track
        .stations
        .iter()
        .max_by(|one, other| one.at.y.total_cmp(&other.at.y))
        .expect("a top");

    assert!(top.up.y < -0.95, "{top:?}");
    assert!(track.stations[0].up.y > 0.99);
    assert!(track.stations[track.stations.len() - 1].up.y > 0.95);

    for pair in track.stations.windows(2) {
        let bent = pair[0].leads.angle_between(pair[1].leads);
        let turned = pair[0].up.angle_between(pair[1].up);

        assert!(turned < bent + 0.03, "{turned} {bent}");
        assert!(pair[0].up.dot(pair[0].leads).abs() < 1e-9);
    }
}

#[test]
fn what_climbs_and_turns_a_corner_stays_level_across_wherever_it_is_not_steep() {
    let climbs = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(10.0, 0.5, 0.0),
        DVec3::new(14.0, 6.0, 0.0),
        DVec3::new(20.0, 7.0, -2.0),
        DVec3::new(20.0, 7.0, -14.0),
    ];

    let track = through(&climbs);

    for knot in &track.knots {
        let station = track.stations[*knot];

        assert!(station.side.y.abs() < 1e-6, "{station:?}");
        assert!(station.up.y > 0.0);
    }
}

#[test]
fn a_curve_that_closes_comes_back_to_the_very_frame_it_left_by() {
    let knots: Vec<Knot> = WINDS
        .iter()
        .enumerate()
        .map(|(number, at)| Knot {
            at: *at,
            rolled: number as f64 * 0.1,
        })
        .collect();

    let track = Track::through(&Way {
        closes: true,
        ..way(&knots)
    })
    .expect("a track");
    let [first, last] = [0, track.stations.len() - 1].map(|at| track.stations[at]);

    assert_eq!(first.at, last.at);
    assert_eq!(first.up, last.up);
    assert_eq!(first.side, last.side);

    for pair in track.stations.windows(2) {
        assert!(pair[0].up.angle_between(pair[1].up) < 0.3);
    }
}

#[test]
fn a_point_that_is_rolled_leans_what_is_drawn_to_its_right() {
    let mut knots = knots(&[DVec3::ZERO, DVec3::NEG_Z * 10.0, DVec3::NEG_Z * 20.0]);

    knots[1].rolled = 0.5;

    let track = Track::through(&way(&knots)).expect("a track");
    let [first, leans] = [0, track.knots[1]].map(|at| track.stations[at]);

    assert!(first.side.distance(DVec3::X) < 1e-9);
    assert!((leans.up.x - 0.5_f64.sin()).abs() < 1e-9, "{leans:?}");
}

#[test]
fn a_picture_is_as_large_at_every_bend_as_the_bend_leaves_it_and_no_run_is_off_by_much() {
    const COVERS: f32 = 0.5;
    const OFF_BY_ROUNDING: f64 = 1.0 / 16.0;

    let drawn = Drawn::of(through(&WINDS), wall(0.0, COVERS));
    let mut looked_at = 0;

    for part in &drawn.parts {
        let strip = drawn.strip(part);
        let tightest = drawn
            .track()
            .stations
            .iter()
            .filter_map(|station| station.bends)
            .map(|bend| bend.room)
            .fold(f64::INFINITY, f64::min);

        for triangle in strip.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|corner| strip.corners[corner as usize]);
            let place = |corner: laurus_core::Corner| Vec3::from(corner.position);

            for [one, other] in [[a, b], [b, c], [c, a]] {
                let along = f64::from((one.at[0] - other.at[0]).abs());

                if (one.at[1] - other.at[1]).abs() > 1e-4 || along < 0.05 {
                    continue;
                }

                let metres = f64::from(place(one).distance(place(other)));
                let covers = metres / along / f64::from(COVERS);
                let bound = OFF_BY_ROUNDING + 0.25 / tightest + 0.02;

                assert!((covers - 1.0).abs() < bound, "{covers} {bound}");

                looked_at += 1;
            }
        }
    }

    assert!(looked_at > 100);
}

#[test]
fn a_picture_stands_upright_and_reads_the_same_way_on_both_sides_of_a_wall() {
    let drawn = Drawn::of(through(&[DVec3::ZERO, DVec3::NEG_Z * 10.0]), wall(0.0, 1.0));
    let strip = drawn.strip(&drawn.parts[0]);

    for triangle in strip.indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|corner| strip.corners[corner as usize]);

        let [from, to, beyond] = [a, b, c].map(|corner| Vec3::from(corner.position));
        let [on, onto, over] = [a, b, c].map(|corner| Vec2::from(corner.at));

        let normal = (to - from).cross(beyond - from);

        assert!(normal.dot(Vec3::from(a.normal)) > 0.0, "faces out");
        assert!((onto - on).perp_dot(over - on) < 0.0, "is not mirrored");

        if Vec3::from(a.normal).x.abs() > 0.9 {
            let [low, high] = if from.y < to.y {
                [on, onto]
            } else {
                [onto, on]
            };

            assert!((from.y - to.y).abs() < 0.1 || low.y > high.y, "is upright");
        }
    }
}

#[test]
fn nothing_folds_over_where_a_bend_is_tighter_than_what_goes_round_it_is_wide() {
    let tight = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(10.0, 0.0, 0.0),
        DVec3::new(10.5, 0.0, -0.5),
        DVec3::new(10.0, 0.0, -1.0),
        DVec3::new(0.0, 0.0, -1.0),
    ];
    let wide = [
        Vec2::new(-3.0, 0.0),
        Vec2::new(3.0, 0.0),
        Vec2::new(3.0, 0.1),
        Vec2::new(-3.0, 0.1),
    ];

    let skin = Skin::of(
        &[Outline {
            corners: &wide,
            triangles: &OF_THE_WALL,
        }],
        0.0,
        1.0,
        true,
    );
    let drawn = Drawn::of(through(&tight), skin);

    for part in &drawn.parts {
        let strip = drawn.strip(part);

        for triangle in strip.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|corner| strip.corners[corner as usize]);

            let [from, to, beyond] = [a, b, c].map(|corner| Vec3::from(corner.position));

            let normal = (to - from).cross(beyond - from);

            assert!(
                normal.length() < 1e-4 || normal.normalize().dot(Vec3::from(a.normal)) > 0.0,
                "{a:?} {b:?} {c:?}"
            );
        }
    }
}

#[test]
fn moving_one_point_makes_only_the_parts_beside_it_again() {
    let far: Vec<DVec3> = (0..40)
        .map(|x| {
            DVec3::new(
                f64::from(x) * 30.0,
                f64::from(x % 3),
                f64::from(x % 5) * 4.0,
            )
        })
        .collect();
    let mut moved = far.clone();

    moved[20] += DVec3::new(1.0, 0.5, -2.0);

    let names = |points: &[DVec3]| -> BTreeSet<[u8; 32]> {
        Drawn::of(through(points), wall(0.0, 1.0))
            .parts
            .iter()
            .map(|part| part.name)
            .collect()
    };
    let [before, after] = [&far, &moved].map(|points| names(points));

    let anew = after.difference(&before).count();

    assert!((1..=24).contains(&anew), "{anew} of {}", after.len());
    assert_eq!(names(&far), before);
    assert!(before.len() > 38);
}

#[test]
fn whatever_a_curve_is_through_what_is_drawn_along_it_is_sound() {
    let twice = [DVec3::ZERO, DVec3::ZERO, DVec3::X, DVec3::X];
    let doubles_back = [DVec3::ZERO, DVec3::X * 5.0, DVec3::ZERO, DVec3::X * 5.0];
    let upward = [DVec3::ZERO, DVec3::Y * 5.0, DVec3::Y * 9.0];
    let odd = [DVec3::NAN, DVec3::ZERO, DVec3::INFINITY, DVec3::X * 1e300];
    let far = [DVec3::splat(-9e6), DVec3::splat(9e6), DVec3::X];
    let many: Vec<DVec3> = (0..5000)
        .map(|x| DVec3::new(f64::from(x) * 0.01, 0.0, f64::from(x % 2)))
        .collect();

    assert_eq!(Track::through(&way(&[])), None);
    assert_eq!(Track::through(&way(&knots(&[DVec3::X]))), None);
    assert_eq!(Track::through(&way(&knots(&[DVec3::X; 9]))), None);
    assert_eq!(Track::through(&way(&knots(&odd))), None);

    for points in [&twice[..], &doubles_back, &upward, &far, &many] {
        for (closes, upright) in [(false, false), (false, true), (true, false), (true, true)] {
            for skin in [
                wall(0.0, 1.0),
                wall(30.0, 1e-3),
                round(3, 1e-4),
                round(64, 1e3),
            ] {
                let knots = knots(points);
                let track = Track::through(&Way {
                    closes,
                    upright,
                    ..way(&knots)
                })
                .expect("a track");

                assert!(track.stations.len() <= 66_000);

                let drawn = Drawn::of(track, skin);

                for part in drawn.parts.iter().step_by(drawn.parts.len().div_ceil(8)) {
                    let strip = drawn.strip(part);

                    assert!(part.middle.is_finite() && part.reach.is_finite());
                    assert!(strip.corners.iter().all(|corner| {
                        corner
                            .position
                            .iter()
                            .chain(&corner.normal)
                            .chain(&corner.tangent)
                            .chain(&corner.at)
                            .all(|part| part.is_finite())
                            && corner
                                .position
                                .iter()
                                .all(|along| along.abs() <= strip.grid.half)
                    }));
                }

                if let Some(model) = drawn.strip(&drawn.parts[0]).cooked() {
                    assert!(model.meshes[0].triangles() > 0);
                }
            }
        }
    }
}

#[test]
fn a_profile_that_crosses_itself_is_drawn_as_it_says() {
    let crossed = [
        Vec2::new(0.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 1.0),
    ];
    let outline = Outline {
        corners: &crossed,
        triangles: &[],
    };

    let drawn = Drawn::of(through(&WINDS), Skin::of(&[outline], 0.0, 1.0, true));

    assert!(drawn.strip(&drawn.parts[0]).cooked().is_some());
    assert!(
        Drawn::of(through(&WINDS), Skin::of(&[], 0.0, 1.0, true))
            .parts
            .is_empty()
    );
}

#[test]
fn a_part_is_made_once_and_read_ever_after() {
    static COUNTER: AtomicU32 = AtomicU32::new(0);

    let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp")
        .join(format!("along-{}-{number}", std::process::id()));
    let library = Library::in_folder(&folder);

    let drawn = Drawn::of(through(&WINDS), wall(0.0, 1.0));
    let part = &drawn.parts[0];

    let first = library.part_along(&drawn, part, None).expect("a part");
    let again = library.part_along(&drawn, part, None).expect("a part");

    assert_eq!(first.made, Made::JustNow);
    assert_eq!(again.made, Made::Before);
    assert_eq!(first.it.model, again.it.model);
    assert_eq!(first.it.model.meshes[0].material, 0);

    std::fs::remove_dir_all(folder).expect("a folder to take away");
}

#[test]
fn stretches_too_short_for_a_whole_number_are_taken_together() {
    let lengths = [30.0, 1.0, 2.0, 40.0, 3.0, 3.0, 3.0, 1.0];

    assert_eq!(
        runs_of(&lengths, 1.0, Joined::UntilThereAre(8)),
        [0..3, 3..4, 4..8]
    );

    for few in [1..3, 1..4] {
        let runs = runs_of(&lengths[few.clone()], 1.0, Joined::UntilThereAre(8));

        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0], 0..few.len());
    }

    assert_eq!(runs_of(&lengths, 1.0, Joined::Never).len(), 8);
}

#[test]
fn a_row_stands_at_both_its_ends_and_evenly_between_and_turns_with_the_curve() {
    let track = through(&[DVec3::ZERO, DVec3::X * 21.0]);

    let row = row_along(&track, &SPACING, |_| None);

    assert_eq!(row.len(), 12);
    assert_eq!(row[0].stands, Stands::First);
    assert_eq!(row[11].stands, Stands::Last);
    assert!(row[11].at.distance(DVec3::X * 21.0) < 1e-9);

    for pair in row.windows(2) {
        assert!((pair[0].at.distance(pair[1].at) - 21.0 / 11.0).abs() < 1e-6);
        assert!((pair[0].turned * DVec3::X).distance(DVec3::X) < 1e-9);
    }

    let turns = row_along(&through(&WINDS), &SPACING, |_| None);

    assert!(
        turns.iter().all(|stood| {
            (stood.turned * DVec3::Y).distance(DVec3::Y) < 1e-9 && stood.size == 1.0
        })
    );
}

#[test]
fn a_row_that_leans_stands_on_the_slope_and_one_that_is_upright_plumb() {
    let slope = |at: DVec3| Some(at.with_y(at.x * 0.5));
    let track = through(&[DVec3::Y * 3.0, DVec3::new(20.0, 3.0, 0.0)]);
    let leaning = Spacing {
        upright: false,
        ..SPACING
    };

    let [plumb, leans] = [&SPACING, &leaning].map(|spacing| row_along(&track, spacing, slope));

    for (plumb, leans) in plumb.iter().zip(&leans) {
        assert!((plumb.at.y - plumb.at.x * 0.5).abs() < 1e-9);
        assert_eq!(plumb.at, leans.at);
        assert!((plumb.turned * DVec3::Y).distance(DVec3::Y) < 1e-9);
        assert!((leans.turned * DVec3::X).distance(DVec3::new(1.0, 0.5, 0.0).normalize()) < 1e-6);
    }
}

#[test]
fn a_million_of_a_row_are_no_more_than_may_stand_and_every_one_is_sound() {
    let track = through(&[DVec3::ZERO, DVec3::X * 1e6, DVec3::Z * 1e6]);
    let uneven = Spacing {
        every: 0.0,
        turned_unevenly: 3.0,
        sized_unevenly: 1.0,
        ..SPACING
    };

    let row = row_along(&track, &uneven, |_| None);

    assert!(row.len() > MOST_IN_A_ROW / 2 && row.len() <= MOST_IN_A_ROW);
    assert!(
        row.iter().all(|stood| {
            stood.at.is_finite() && stood.turned.is_normalized() && stood.size > 0.0
        })
    );
    assert_eq!(row_along(&track, &uneven, |_| None), row);
}

#[test]
fn every_point_is_stood_at_when_it_is_asked() {
    let track = through(&WINDS);
    let row = row_along(
        &track,
        &Spacing {
            at_each_point: true,
            ..SPACING
        },
        |_| None,
    );
    let at_points: Vec<DVec3> = row
        .iter()
        .filter(|stood| stood.stands != Stands::Along)
        .map(|stood| stood.at)
        .collect();

    assert_eq!(at_points.len(), WINDS.len());
    assert!(
        at_points
            .iter()
            .zip(WINDS)
            .all(|(at, point)| at.distance(point) < 1e-9)
    );
}

#[test]
fn a_cooked_part_says_where_its_picture_lies() {
    let drawn = Drawn::of(through(&WINDS), wall(0.0, 1.0));
    let model = drawn.strip(&drawn.parts[1]).cooked().expect("a model");
    let (corners, _) = model.meshes[0].corners.as_chunks::<BYTES_OF_A_CORNER>();

    let farthest = corners
        .iter()
        .flat_map(spot_of_a_corner)
        .map(f32::abs)
        .fold(0.0, f32::max);

    assert!((4.0..64.0).contains(&farthest), "{farthest}");
}
