use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::FRAC_PI_2,
    sync::Arc,
};

use glam::{DVec3, Vec3};
use laurus_core::{Corner, Grid};

use super::{
    Abreast, Lies, MOST_LENGTHS, MOST_TRIANGLES_OF_A_MOULDED_PART, Moulded, Stock, Unmoulded,
};
use crate::{
    along::{Draws, Knot, Strip, Track, Way},
    model::{Material, Model, Placing},
};

const LONG: f32 = 2.0;
const HIGH: f32 = 0.4;
const HALF_WIDE: f32 = 0.1;

fn face(strip: &mut Strip, corners: [Vec3; 4], normal: Vec3) {
    let first = strip.corners.len() as u32;
    let along = (corners[1] - corners[0]).normalize();

    for (position, at) in corners
        .into_iter()
        .zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
    {
        strip.corners.push(Corner {
            position: position.to_array(),
            normal: normal.to_array(),
            tangent: along.extend(1.0).to_array(),
            at,
        });
    }

    strip.takes([first, first + 1, first + 2]);
    strip.takes([first, first + 2, first + 3]);
}

fn box_of(half_wide: f32, has_ends: bool) -> Model {
    let mut strip = Strip {
        grid: Grid {
            centre: [0.0; 3],
            half: 4.0,
        },
        corners: Vec::new(),
        indices: Vec::new(),
        material: 0,
        besides: Default::default(),
    };
    let at = |x: f32, y: f32, z: f32| Vec3::new(x * LONG, y * HIGH, z * half_wide);

    face(
        &mut strip,
        [
            at(0., 1., 1.),
            at(1., 1., 1.),
            at(1., 1., -1.),
            at(0., 1., -1.),
        ],
        Vec3::Y,
    );
    face(
        &mut strip,
        [
            at(0., 0., -1.),
            at(1., 0., -1.),
            at(1., 0., 1.),
            at(0., 0., 1.),
        ],
        Vec3::NEG_Y,
    );
    face(
        &mut strip,
        [
            at(0., 0., 1.),
            at(1., 0., 1.),
            at(1., 1., 1.),
            at(0., 1., 1.),
        ],
        Vec3::Z,
    );
    face(
        &mut strip,
        [
            at(1., 0., -1.),
            at(0., 0., -1.),
            at(0., 1., -1.),
            at(1., 1., -1.),
        ],
        Vec3::NEG_Z,
    );

    if has_ends {
        face(
            &mut strip,
            [
                at(0., 0., -1.),
                at(0., 0., 1.),
                at(0., 1., 1.),
                at(0., 1., -1.),
            ],
            Vec3::NEG_X,
        );
        face(
            &mut strip,
            [
                at(1., 0., 1.),
                at(1., 0., -1.),
                at(1., 1., -1.),
                at(1., 1., 1.),
            ],
            Vec3::X,
        );
    }

    strip.cooked().expect("a model")
}

fn stock(model: &Model) -> Arc<Stock> {
    Arc::new(Stock::of(model, 0).expect("stock"))
}

fn through(points: &[DVec3], closes: bool) -> Track {
    let knots: Vec<Knot> = points
        .iter()
        .map(|at| Knot {
            at: *at,
            rolled: 0.0,
        })
        .collect();

    Track::through(&Way {
        knots: &knots,
        closes,
        upright: true,
        longest: 1.0,
    })
    .expect("a track")
}

fn moulded(points: &[DVec3], closes: bool, stock: Arc<Stock>) -> Moulded {
    Moulded::of(
        through(points, closes),
        stock,
        Lies {
            aside: 0.0,
            long: None,
        },
    )
}

fn triangles_of(moulded: &Moulded) -> Vec<[(DVec3, Vec3); 3]> {
    moulded
        .parts
        .iter()
        .flat_map(|part| {
            moulded.strips(part).into_iter().flat_map(|strip| {
                let step = f64::from(strip.grid.half) / f64::from(i16::MAX);
                let origin = (part.middle / step).round();

                strip
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|triangle| {
                        triangle.map(|corner| {
                            let corner = &strip.corners[corner as usize];
                            let at = (Vec3::from(corner.position).as_dvec3() / step).round();

                            ((at + origin) * step, Vec3::from(corner.normal))
                        })
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect()
}

fn area(triangles: &[[(DVec3, Vec3); 3]]) -> f64 {
    triangles
        .iter()
        .map(|[a, b, c]| (b.0 - a.0).cross(c.0 - a.0).length() / 2.0)
        .sum()
}

fn open_edges(triangles: &[[(DVec3, Vec3); 3]]) -> Vec<[[i64; 3]; 2]> {
    let mut edges: BTreeMap<[[i64; 3]; 2], i32> = BTreeMap::new();

    for triangle in triangles {
        let [a, b, c] =
            triangle.map(|(at, _)| (at * 1e7).to_array().map(|part| part.round() as i64));

        for [from, to] in [[a, b], [b, c], [c, a]] {
            if from <= to {
                *edges.entry([from, to]).or_default() += 1;
            } else {
                *edges.entry([to, from]).or_default() -= 1;
            }
        }
    }

    edges
        .into_iter()
        .filter_map(|(edge, count)| (count != 0).then_some(edge))
        .collect()
}

fn faces_out(triangles: &[[(DVec3, Vec3); 3]]) -> bool {
    triangles.iter().all(|[a, b, c]| {
        let out = (b.0 - a.0).cross(c.0 - a.0);

        out.length() < 1e-6 || out.normalize().as_vec3().dot(a.1 + b.1 + c.1) > 0.0
    })
}

fn distance_to(at: DVec3, [from, to]: [DVec3; 2]) -> f64 {
    let way = to - from;
    let share = ((at - from).dot(way) / way.length_squared()).clamp(0.0, 1.0);

    at.distance(from + way * share)
}

fn bent() -> Vec<DVec3> {
    vec![
        DVec3::ZERO,
        DVec3::new(9.0, 0.0, 0.0),
        DVec3::new(15.0, 2.0, -6.0),
        DVec3::new(15.0, 3.0, -16.0),
    ]
}

fn ring() -> Vec<DVec3> {
    (0..4)
        .map(|quarter| {
            let turn = f64::from(quarter) * FRAC_PI_2;

            DVec3::new(turn.cos() * 12.0, 0.0, turn.sin() * 12.0)
        })
        .collect()
}

#[test]
fn along_a_straight_line_it_has_the_surface_of_so_many_boxes_in_a_row() {
    let straight = [DVec3::ZERO, DVec3::new(6.0, 0.0, 0.0)];

    let laid = moulded(&straight, false, stock(&box_of(HALF_WIDE, true)));
    let triangles = triangles_of(&laid);
    let corners = || triangles.iter().flatten().map(|(at, _)| *at);

    let one = f64::from(2.0 * (LONG * HIGH + LONG * 2.0 * HALF_WIDE + HIGH * 2.0 * HALF_WIDE));
    let least = corners().fold(DVec3::INFINITY, DVec3::min);
    let most = corners().fold(DVec3::NEG_INFINITY, DVec3::max);

    assert!(
        (area(&triangles) - one * 3.0).abs() < 1e-2,
        "{}",
        area(&triangles)
    );
    assert!(
        least.abs_diff_eq(DVec3::new(0.0, 0.0, -0.1), 1e-3),
        "{least}"
    );
    assert!(most.abs_diff_eq(DVec3::new(6.0, 0.4, 0.1), 1e-3), "{most}");
    assert!(faces_out(&triangles));
    assert!(open_edges(&triangles).is_empty());
}

#[test]
fn an_open_tube_bent_along_a_curve_is_open_at_its_two_ends_alone() {
    let tube = stock(&box_of(HALF_WIDE, false));

    for (points, closes, open) in [(bent(), false, 8), (ring(), true, 0)] {
        let laid = moulded(&points, closes, Arc::clone(&tube));
        let triangles = triangles_of(&laid);

        let length: f64 = laid
            .track
            .stations
            .windows(2)
            .map(|pair| pair[0].at.distance(pair[1].at))
            .sum();
        let around = f64::from(2.0 * (HIGH + 2.0 * HALF_WIDE));

        assert_eq!(open_edges(&triangles).len(), open, "closes {closes}");
        assert!(faces_out(&triangles));
        assert!(
            (area(&triangles) / (around * length) - 1.0).abs() < 0.02,
            "{} of {}",
            area(&triangles),
            around * length
        );
    }
}

#[test]
fn a_long_triangle_is_cut_at_the_stations_and_follows_the_curve() {
    let laid = moulded(&ring(), true, stock(&box_of(HALF_WIDE, true)));
    let triangles = triangles_of(&laid);

    let lengths = (laid.stretches.iter().map(|one| one.lengths).sum::<u64>()) as usize;
    let across = f64::from(HIGH.hypot(HALF_WIDE));
    let off = triangles
        .iter()
        .flatten()
        .map(|(at, _)| {
            laid.track
                .stations
                .windows(2)
                .map(|pair| distance_to(*at, [pair[0].at, pair[1].at]))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max);

    assert!(triangles.len() > 12 * lengths * 2, "{}", triangles.len());
    assert!(off < across + 0.05, "{off}");
}

#[test]
fn what_a_model_wears_and_where_its_pictures_fall_are_kept() {
    let mut model = box_of(HALF_WIDE, true);

    let mut second = model.meshes[0].clone();

    second.material = 1;
    model.materials.push(Material::PLAIN);
    model.meshes.push(second);
    model.placings.push(Placing {
        mesh: 1,
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        ..model.placings[0]
    });

    let laid = moulded(&bent(), false, stock(&model));
    let strips = laid.strips(&laid.parts[0]);

    let worn: BTreeSet<u32> = strips.iter().map(|strip| strip.material).collect();
    let spots = strips
        .iter()
        .flat_map(|strip| &strip.corners)
        .map(|corner| corner.at);

    assert_eq!(worn, BTreeSet::from([0, 1]));
    assert_eq!(laid.materials(&laid.parts[0]).len(), 2);
    assert!(
        spots
            .into_iter()
            .flatten()
            .all(|at| (-1e-3..=1.001).contains(&at))
    );
}

#[test]
fn a_point_that_is_moved_leaves_the_names_of_the_parts_far_from_it() {
    let points = |end: f64| {
        let mut points: Vec<DVec3> = (0..6)
            .map(|number| DVec3::new(f64::from(number) * 40.0, 0.0, 0.0))
            .collect();

        points[5].z = end;

        points
    };
    let tube = stock(&box_of(HALF_WIDE, true));

    let names = |end: f64| {
        moulded(&points(end), false, Arc::clone(&tube))
            .parts
            .iter()
            .map(|part| part.name)
            .collect::<Vec<_>>()
    };

    let [before, again, after] = [names(0.0), names(0.0), names(7.0)];

    assert_eq!(before, again);
    assert_eq!(before[..3], after[..3]);
    assert_ne!(before.last(), after.last());
}

#[test]
fn a_bend_tighter_than_the_model_is_wide_does_not_fold_it() {
    let corner = [
        DVec3::ZERO,
        DVec3::new(10.0, 0.0, 0.0),
        DVec3::new(11.0, 0.0, -1.0),
        DVec3::new(11.0, 0.0, -11.0),
    ];

    let laid = moulded(&corner, false, stock(&box_of(3.0, true)));
    let triangles = triangles_of(&laid);
    let folded = triangles
        .iter()
        .filter(|[a, b, c]| {
            a.1.y > 0.9 && b.1.y > 0.9 && c.1.y > 0.9 && (b.0 - a.0).cross(c.0 - a.0).y < -1e-3
        })
        .count();

    assert_eq!(folded, 0);
}

#[test]
fn turned_by_a_quarter_its_width_lies_along_the_curve() {
    let straight = [DVec3::ZERO, DVec3::new(6.0, 0.0, 0.0)];
    let turned = Stock::of(&box_of(HALF_WIDE, true), 1).expect("stock");

    let laid = moulded(&straight, false, Arc::new(turned));

    assert_eq!(laid.stretches[0].lengths, 30);
}

#[test]
fn a_curve_longer_than_may_be_laid_says_how_much_it_left_out() {
    let straight = [DVec3::ZERO, DVec3::new(1000.0, 0.0, 0.0)];

    let laid = Moulded::of(
        through(&straight, false),
        stock(&box_of(HALF_WIDE, true)),
        Lies {
            aside: 0.0,
            long: Some(0.01),
        },
    );

    assert_eq!(laid.left_out(), 100_000 - MOST_LENGTHS);
}

#[test]
fn a_model_that_cannot_be_bent_says_why() {
    let nothing = Model::default();
    let mut flat = box_of(HALF_WIDE, true);
    let mut heavy = box_of(HALF_WIDE, true);

    flat.placings[0].rows[0] = [0.0; 4];
    heavy.placings = vec![heavy.placings[0]; MOST_TRIANGLES_OF_A_MOULDED_PART / 12 + 1];

    assert_eq!(Stock::of(&nothing, 0), Err(Unmoulded::NoTriangles));
    assert_eq!(Stock::of(&flat, 0), Err(Unmoulded::NoLength));
    assert!(matches!(
        Stock::of(&heavy, 0),
        Err(Unmoulded::TooHeavy { .. })
    ));
}

#[test]
fn a_part_is_cooked_wearing_what_the_model_wears_beside_parts_drawn_out() {
    let laid = Arc::new(moulded(&bent(), false, stock(&box_of(HALF_WIDE, true))));
    let abreast = Abreast::of(Arc::clone(&laid) as _, Arc::clone(&laid));

    let model = laid.cooked(&laid.parts[0]).expect("a model");

    assert_eq!(model.materials.len(), 1);
    assert!(model.meshes[0].hierarchy.triangles_at_the_coarsest() > 0);
    assert_eq!(abreast.parts().len(), laid.parts.len() * 2);
}
