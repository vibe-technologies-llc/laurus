use std::{f64::consts::TAU, time::Instant};

use glam::{DVec3, Mat3};
use laurus_scene::Standing;

use super::{Boxed, Line, Nearest};

const ARMS_APART: f64 = 20.0;

fn line(points: &[[f64; 3]]) -> Line {
    Line::through(points.iter().copied().map(DVec3::from)).expect("a line")
}

fn box_of(size: [f64; 3]) -> Boxed {
    Boxed::about(&Standing::default(), size, false).expect("a box")
}

fn sampled(from: DVec3, to: DVec3) -> impl Iterator<Item = DVec3> {
    (0..=200).map(move |step| from.lerp(to, f64::from(step) / 200.0))
}

#[test]
fn a_box_is_heard_from_within_from_beside_and_off_a_corner() {
    let room = box_of([4.0, 2.0, 6.0]);
    let from = |ears: [f64; 3]| room.heard_by(DVec3::from(ears)).at;

    assert_eq!(from([1.0, 0.5, -2.0]), DVec3::new(1.0, 0.5, -2.0));
    assert!(from([10.0, 0.5, 1.0]).distance(DVec3::new(2.0, 0.5, 1.0)) < 1e-9);
    assert!(from([10.0, 9.0, -10.0]).distance(DVec3::new(2.0, 1.0, -3.0)) < 1e-9);
}

#[test]
fn a_box_is_turned_and_grown_with_its_entity_and_one_of_a_block_stands_on_its_place() {
    let turned = Standing {
        turned: Mat3::from_rotation_y(std::f32::consts::FRAC_PI_2)
            * Mat3::from_diagonal((2.0, 2.0, 2.0).into()),
        ..Standing::default()
    };
    let long = Boxed::about(&turned, [1.0, 1.0, 10.0], false).expect("a box");
    let stands = Boxed::about(&Standing::default(), [2.0, 4.0, 2.0], true).expect("a box");

    assert!(long.heard_by(DVec3::X * 30.0).at.distance(DVec3::X * 10.0) < 1e-4);
    assert!(stands.heard_by(DVec3::Y * 30.0).at.distance(DVec3::Y * 4.0) < 1e-9);
    assert!(stands.heard_by(DVec3::Y * -3.0).at.distance(DVec3::ZERO) < 1e-9);
}

#[test]
fn a_box_of_no_size_is_its_middle_and_one_that_is_no_number_is_no_box() {
    let flat = box_of([0.0; 3]);

    assert!(flat.heard_by(DVec3::ONE).at.distance(DVec3::ZERO) < 1e-12);
    assert!(Boxed::about(&Standing::default(), [f64::NAN, 1.0, 1.0], false).is_none());
    assert!(Boxed::about(&Standing::default(), [f64::INFINITY, 1.0, 1.0], false).is_none());
}

#[test]
fn a_curve_is_heard_from_beside_it_and_from_past_its_end() {
    let straight = Line::through(sampled(DVec3::ZERO, DVec3::X * 100.0)).expect("a line");

    let beside = straight.heard_by(DVec3::new(50.0, 0.0, 10.0));
    let past = straight.heard_by(DVec3::new(130.0, 0.0, 0.0));

    assert!(beside.at.distance(DVec3::X * 50.0) < 0.5, "{beside:?}");
    assert!(beside.spread < 0.1, "{beside:?}");
    assert!(past.at.distance(DVec3::X * 100.0) < 1e-6, "{past:?}");
    assert!(past.spread < 1e-6);
}

#[test]
fn in_the_middle_of_a_loop_it_is_all_around_and_no_farther() {
    let ring: Vec<DVec3> = (0..=360)
        .map(|degree| {
            let angle = TAU * f64::from(degree) / 360.0;

            DVec3::new(angle.cos(), 0.0, angle.sin()) * 30.0
        })
        .collect();
    let ring = Line::through(ring).expect("a ring");

    let Nearest { at, spread } = ring.heard_by(DVec3::ZERO);

    assert!((at.length() - 30.0).abs() < 0.01, "{at}");
    assert!(spread > 0.99, "{spread}");
}

#[test]
fn between_two_arms_it_goes_over_from_one_to_the_other_without_a_jump() {
    let arms = Line::through(
        sampled(DVec3::new(-100.0, 0.0, 0.0), DVec3::new(100.0, 0.0, 0.0)).chain(sampled(
            DVec3::new(100.0, 0.0, ARMS_APART),
            DVec3::new(-100.0, 0.0, ARMS_APART),
        )),
    )
    .expect("two arms");

    let steps = 2000;
    let heard: Vec<(DVec3, f32, f64)> = (0..=steps)
        .map(|step| {
            let across = ARMS_APART * 0.25 + ARMS_APART * 0.5 * f64::from(step) / f64::from(steps);
            let ears = DVec3::new(0.0, 0.0, across);
            let nearest = arms.heard_by(ears);

            let toward = (nearest.at - ears).normalize_or_zero();

            (
                toward * f64::from(1.0 - nearest.spread),
                nearest.spread,
                nearest.at.distance(ears),
            )
        })
        .collect();

    for pair in heard.windows(2) {
        let [(toward, spread, away), (next, spread_next, away_next)] = [pair[0], pair[1]];

        assert!(toward.distance(next) < 0.02, "{toward} {next}");
        assert!((spread - spread_next).abs() < 0.02);
        assert!((away - away_next).abs() < 0.01);
    }

    let [(_, at_the_middle, _), (_, at_the_side, _)] = [heard[heard.len() / 2], heard[0]];

    assert!(at_the_middle > 0.9, "{at_the_middle}");
    assert!(at_the_side < 0.1, "{at_the_side}");
}

#[test]
fn on_the_curve_itself_it_is_where_the_ears_are() {
    let straight = line(&[[0.0; 3], [10.0, 0.0, 0.0]]);

    let on = straight.heard_by(DVec3::X * 4.0);

    assert!(on.at.distance(DVec3::X * 4.0) < 1e-9, "{on:?}");
}

#[test]
fn a_line_of_one_point_or_of_points_on_one_another_is_that_point_and_one_of_none_is_nothing() {
    let alone = line(&[[3.0, 0.0, 0.0]]);
    let heaped = line(&[[3.0, 0.0, 0.0]; 40]);
    let broken = line(&[[3.0, 0.0, 0.0], [f64::NAN; 3], [3.0, f64::INFINITY, 0.0]]);

    for one in [&alone, &heaped, &broken] {
        let heard = one.heard_by(DVec3::ZERO);

        assert!(heard.at.distance(DVec3::X * 3.0) < 1e-9, "{heard:?}");
        assert!(heard.spread < 1e-6);
    }

    assert!(Line::through([]).is_none());
    assert!(Line::through([DVec3::splat(f64::NAN)]).is_none());
}

#[test]
fn what_finding_the_nearest_of_a_hundred_long_rivers_costs() {
    let rivers: Vec<Line> = (0..100)
        .map(|river| {
            let stations = (0..4096).map(|station| {
                let along = f64::from(station) * 1.5;

                DVec3::new(
                    along,
                    0.0,
                    f64::from(river) * 60.0 + 20.0 * (along / 80.0).sin(),
                )
            });

            Line::through(stations).expect("a river")
        })
        .collect();
    let frames = 100;

    let began = Instant::now();
    let mut farthest: f64 = 0.0;

    for frame in 0..frames {
        let ears = DVec3::new(f64::from(frame) * 30.0, 2.0, 1500.0);

        for river in &rivers {
            farthest = farthest.max(river.heard_by(ears).at.distance(ears));
        }
    }

    let a_frame = began.elapsed() / frames;

    println!("a frame of a hundred rivers of 6 km: {a_frame:?}");

    assert!(farthest > 1000.0);
}
