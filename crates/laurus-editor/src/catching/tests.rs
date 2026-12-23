use glam::{DMat3, DVec3, Vec3};

use super::{Boxed, caught};

fn a_box(at: DVec3, half: DVec3, turned: f64) -> Boxed {
    let turned = DMat3::from_rotation_y(turned);

    Boxed::of(std::array::from_fn(|corner| {
        let side = |axis: usize| f64::from(corner as u32 >> axis & 1) * 2.0 - 1.0;

        at + turned * (DVec3::new(side(0), side(1), side(2)) * half)
    }))
}

fn is_near(one: DVec3, other: DVec3) -> bool {
    one.distance(other) < 1e-9
}

#[test]
fn a_corner_near_another_is_caught_by_it_whatever_the_heights_of_the_two() {
    let tall = a_box(DVec3::new(0.0, 1.0, 0.0), DVec3::new(0.5, 1.0, 0.5), 0.0);
    let low = a_box(
        DVec3::new(1.05, 0.25, 0.04),
        DVec3::new(0.5, 0.25, 0.5),
        0.0,
    );

    let caught = caught(&[low], &[tall], Vec3::Y, 0.1).expect("a corner");

    assert!(
        is_near(caught.by, DVec3::new(-0.05, 0.0, -0.04)),
        "{caught:?}"
    );
    assert!(
        tall.corners
            .iter()
            .any(|corner| is_near(*corner, caught.at))
    );
}

#[test]
fn away_from_every_corner_an_edge_catches_and_is_slid_along() {
    let long = a_box(DVec3::ZERO, DVec3::new(0.5, 0.5, 5.0), 0.0);

    for along in [-3.0, 0.7, 2.2] {
        let one = a_box(DVec3::new(1.06, 0.0, along), DVec3::splat(0.5), 0.0);

        let found = caught(&[one], &[long], Vec3::Y, 0.1).expect("an edge");
        let the_other_way = caught(&[long], &[one], Vec3::Y, 0.1).expect("an edge");

        assert!(is_near(found.by, DVec3::new(-0.06, 0.0, 0.0)), "{found:?}");
        assert!(is_near(the_other_way.by, DVec3::new(0.06, 0.0, 0.0)));
    }
}

#[test]
fn on_a_wall_what_is_beside_along_the_wall_catches_and_what_stands_off_it_does_not_pull_it_off() {
    let deep = a_box(DVec3::new(0.0, 0.0, 0.4), DVec3::new(0.5, 0.5, 0.4), 0.0);
    let thin = a_box(
        DVec3::new(0.03, 1.07, 0.05),
        DVec3::new(0.5, 0.5, 0.05),
        0.0,
    );

    let caught = caught(&[thin], &[deep], Vec3::Z, 0.1).expect("a corner");

    assert!(
        is_near(caught.by, DVec3::new(-0.03, -0.07, 0.0)),
        "{caught:?}"
    );
}

#[test]
fn what_is_farther_than_the_reach_or_on_another_floor_catches_nothing() {
    let one = a_box(DVec3::ZERO, DVec3::splat(0.5), 0.3);
    let far = a_box(DVec3::new(2.0, 0.0, 0.0), DVec3::splat(0.5), 0.0);
    let above = a_box(DVec3::new(0.02, 3.0, 0.0), DVec3::splat(0.5), 0.3);

    assert_eq!(caught(&[one], &[far, above], Vec3::Y, 0.1), None);
    assert_eq!(caught(&[one], &[], Vec3::Y, 0.1), None);
}
