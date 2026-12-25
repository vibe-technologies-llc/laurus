use glam::{DVec2, DVec3};
use laurus_navigation::{Able, LetsBy, Mesh, Passing, Stood, Stride};

use crate::shapes::{boxed, floor, laid, tiles};

const NEARLY: f64 = 0.3;
const RADIUS: f64 = 0.25;
const HEIGHT: f64 = 1.8;
const SPARE: f64 = 0.1;

fn a_corridor() -> Mesh {
    let shapes = [
        floor(32.0),
        boxed([8.0, 0.0, 4.0], [20.0, 2.0, 9.6]),
        boxed([8.0, 0.0, 10.4], [20.0, 2.0, 16.0]),
    ];

    laid(Stride::default(), &shapes, &tiles(2))
}

fn middle_at(x: f64) -> DVec3 {
    DVec3::new(x, 0.0, 10.0)
}

fn one_who_comes(from: f64, to: f64) -> Passing {
    let looks =
        (0..=((from - to) * 2.0) as u32).map(|look| middle_at(from - f64::from(look) / 2.0));

    Passing {
        at: middle_at(from),
        along: looks.clone().collect(),
        narrow: looks.filter(|at| (8.0..=20.0).contains(&at.x)).collect(),
        radius: RADIUS,
    }
}

#[test]
fn a_corridor_is_as_wide_as_a_walker_has_room_in_it_and_open_ground_as_one_looks() {
    let (mesh, able) = (a_corridor(), Able::default());

    let within = mesh.room_across(&able, middle_at(14.0), DVec2::X, 2.0);
    let before = mesh.room_across(&able, middle_at(4.0), DVec2::X, 2.0);

    assert!((within - (0.8 - 2.0 * RADIUS)).abs() < NEARLY, "{within}");
    assert!((before - 4.0).abs() < 1e-9, "{before}");
}

#[test]
fn who_lets_another_by_goes_back_out_of_a_corridor_and_off_the_others_way() {
    let (mesh, able) = (a_corridor(), Able::default());

    let passing = [one_who_comes(18.0, 2.0)];
    let lets_by = |stood| LetsBy {
        radius: RADIUS,
        height: HEIGHT,
        spare: SPARE,
        passing: &passing,
        stood,
    };

    let way = mesh
        .way_aside(&able, middle_at(11.0), &lets_by(&[]))
        .expect("there is room before it");
    let ends = way[way.len() - 1];

    assert!(ends.x < 8.0, "{ends}");
    assert!((ends.z - 10.0).abs() >= 2.0 * RADIUS, "{ends}");

    let taken = [Stood {
        at: ends,
        radius: RADIUS,
    }];
    let beside = mesh
        .way_aside(&able, middle_at(11.0), &lets_by(&taken))
        .expect("there is more room before it");

    assert!(beside[beside.len() - 1].distance(ends) >= 2.0 * RADIUS);
    assert!(!mesh.has_room_aside(&able, middle_at(11.0), &lets_by(&[])));
}

#[test]
fn nobody_goes_back_past_the_one_they_let_by() {
    let (mesh, able) = (a_corridor(), Able::default());
    let dead_end = boxed([7.0, 0.0, 4.0], [8.0, 2.0, 16.0]);

    let shut = laid(
        Stride::default(),
        &[
            floor(32.0),
            boxed([8.0, 0.0, 4.0], [20.0, 2.0, 9.6]),
            boxed([8.0, 0.0, 10.4], [20.0, 2.0, 16.0]),
            dead_end,
        ],
        &tiles(2),
    );
    let passing = [one_who_comes(18.0, 9.0)];
    let lets_by = LetsBy {
        radius: RADIUS,
        height: HEIGHT,
        spare: SPARE,
        passing: &passing,
        stood: &[],
    };

    assert!(mesh.way_aside(&able, middle_at(11.0), &lets_by).is_some());
    assert!(shut.way_aside(&able, middle_at(11.0), &lets_by).is_none());
}

#[test]
fn a_place_kept_off_is_gone_round_where_there_is_another_way() {
    let mesh = a_corridor();
    let keeps_off = Able {
        keeps_off: vec![middle_at(14.0)],
        ..Able::default()
    };
    let farthest_aside = |able: &Able| {
        mesh.way_of(able, middle_at(4.0), middle_at(24.0))
            .expect("a way")
            .points
            .iter()
            .map(|at| (at.z - 10.0).abs())
            .fold(0.0, f64::max)
    };

    assert!(farthest_aside(&Able::default()) < 0.5);
    assert!(farthest_aside(&keeps_off) > 5.0);
}
