use std::collections::BTreeMap;

use glam::{DVec3, Vec3};
use laurus_physics::Ran;

use super::{Falling, Laid, Stands};

const GRAVITY: f64 = 9.81;

const FROM_A_SLUICE: Ran = Ran {
    cubic_metres_a_second: 1.2,
    metres_a_second: 3.0,
    toward: DVec3::NEG_Z,
    from: DVec3::new(4.0, 5.3, 2.0),
    wide: 1.1,
    lowest: 5.0,
    highest: 5.6,
    lands_at: Some(3.0),
    basins: [None; 2],
};

const FROM_A_HOLE: Ran = Ran {
    toward: DVec3::NEG_Y,
    from: DVec3::new(4.0, 5.0, 2.0),
    wide: 0.3,
    lowest: 5.0,
    highest: 5.0,
    ..FROM_A_SLUICE
};

fn place(corner: Vec3) -> [i32; 3] {
    (corner * 1e4).to_array().map(|part| part.round() as i32)
}

fn falling(ran: &Ran) -> Falling {
    Falling::of(ran, ran.lands_at.expect("it lands"), GRAVITY).expect("it falls")
}

fn triangles(laid: &Laid) -> Vec<[usize; 3]> {
    laid.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|corners| corners.map(|corner| corner as usize))
        .collect()
}

#[test]
fn water_that_falls_is_drawn_from_its_opening_to_where_its_speed_carries_it() {
    let falling = falling(&FROM_A_SLUICE);
    let laid = falling.as_laid();

    let stands = Stands::of(&FROM_A_SLUICE, &falling, &laid);

    let corners: Vec<DVec3> = laid
        .laid()
        .corners
        .iter()
        .map(|corner| stands.at + (stands.turned * Vec3::from(corner.position)).as_dvec3())
        .collect();
    let furthest = corners
        .iter()
        .filter(|at| at.y > 3.0)
        .map(|at| 2.0 - at.z)
        .fold(0.0, f64::max);
    let goes = 3.0 * (2.0 * 2.6 / GRAVITY).sqrt();
    let highest = corners.iter().map(|at| at.y).fold(0.0, f64::max);
    let widest = corners
        .iter()
        .map(|at| (at.x - 4.0).abs())
        .fold(0.0, f64::max);

    assert!((furthest - goes).abs() < 0.12, "{furthest} and not {goes}");
    assert!((highest - 5.6).abs() < 0.05, "{highest}");
    assert!((widest - 0.55).abs() < 1e-3, "{widest}");
    assert!(corners.iter().any(|at| at.y < 3.0));
}

#[test]
fn every_side_of_what_falls_faces_out_of_it() {
    for ran in [FROM_A_SLUICE, FROM_A_HOLE] {
        let laid = falling(&ran).laid();

        assert!(!laid.indices.is_empty());

        for corners in triangles(&laid) {
            let [a, b, c] = corners.map(|corner| Vec3::from(laid.corners[corner].position));

            let faces = (b - a).cross(c - a);
            let normals = corners
                .map(|corner| Vec3::from(laid.corners[corner].normal))
                .iter()
                .sum::<Vec3>();

            assert!(faces.length() < 1e-9 || faces.dot(normals) > 0.0);
        }
    }
}

#[test]
fn what_falls_is_open_only_where_it_begins_and_under_the_water_it_lands_in() {
    for ran in [FROM_A_SLUICE, FROM_A_HOLE] {
        let laid = falling(&ran).laid();
        let mut edges: BTreeMap<[[i32; 3]; 2], usize> = BTreeMap::new();

        for corners in triangles(&laid) {
            let [a, b, c] = corners.map(|corner| place(laid.corners[corner].position.into()));

            for mut edge in [[a, b], [b, c], [c, a]] {
                edge.sort_unstable();
                *edges.entry(edge).or_default() += 1;
            }
        }

        let open: Vec<_> = edges
            .iter()
            .filter(|(_, times)| **times == 1)
            .map(|([from, to], _)| from[1].max(to[1]))
            .collect();
        let lands = -(falling(&ran).falls * 1e4) as i32;

        assert!(!open.is_empty());
        assert!(
            open.iter().all(|high| *high < lands || *high >= 0),
            "{open:?}"
        );
    }
}

#[test]
fn a_shape_is_laid_anew_only_as_the_water_changes_by_much() {
    let as_it_runs = falling(&FROM_A_SLUICE);
    let a_little_less = falling(&Ran {
        lands_at: Some(3.02),
        metres_a_second: 2.98,
        ..FROM_A_SLUICE
    });
    let much_less = falling(&Ran {
        lands_at: Some(4.0),
        ..FROM_A_SLUICE
    });

    assert_eq!(as_it_runs.steps(), a_little_less.steps());
    assert_ne!(as_it_runs.steps(), much_less.steps());
}

#[test]
fn water_that_runs_into_water_as_high_falls_nowhere() {
    let drowned = Ran {
        lands_at: Some(5.6),
        ..FROM_A_SLUICE
    };

    assert_eq!(Falling::of(&drowned, 5.6, GRAVITY), None);
}
