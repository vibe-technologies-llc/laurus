use glam::DVec3;

use super::{blade::holds, wash::Wash};

fn pushes(degrees: f64) -> f64 {
    let sine = degrees.to_radians().sin();

    holds(sine) * sine
}

fn a_wash() -> Wash {
    Wash::behind(DVec3::ZERO, DVec3::Z, 0.4, 3.0, 2.0)
}

#[test]
fn a_rudder_holds_more_the_further_it_is_over_until_it_stalls_and_then_less() {
    let held = [5.0, 10.0, 20.0, 24.0].map(pushes);

    assert!(held.is_sorted(), "{held:?}");
    assert!(pushes(37.0) < 0.65 * pushes(24.0), "{}", pushes(37.0));
    assert!((pushes(90.0) - 1.2).abs() < 1e-9);
}

#[test]
fn a_screw_leaves_the_water_behind_it_as_much_faster_as_its_thrust_asks() {
    let wash = a_wash();
    let added = wash.adds().z;
    let disc = std::f64::consts::PI * 0.04;

    let moved_a_second = disc * (3.0 + added / 2.0);

    assert!((moved_a_second * added - 2.0).abs() < 1e-9, "{added}");
}

#[test]
fn a_wash_covers_what_stands_in_it_behind_the_screw_and_nothing_beside_it_or_ahead() {
    let wash = a_wash();
    let covers = |at: [f64; 3], high: f64| {
        wash.covers(DVec3::from(at), DVec3::Y, high)
            .share_of_the_blade
    };

    assert!((covers([0.0, 0.0, 0.5], 0.4) - 1.0).abs() < 1e-9);
    assert!((covers([0.0, 0.0, 0.5], 0.8) - 0.5).abs() < 1e-9);
    assert!((covers([0.0, 0.2, 0.5], 0.4) - 0.5).abs() < 1e-9);
    assert!(covers([0.3, 0.0, 0.5], 0.4) <= 0.0);
    assert!(covers([0.0, 0.0, -0.5], 0.4) <= 0.0);
    assert!(covers([0.0, 0.0, 9.0], 0.4) <= 0.0);
}

#[test]
fn a_rudder_takes_no_more_of_a_wash_than_there_is_of_it() {
    let still = Wash::behind(DVec3::ZERO, DVec3::Z, 0.4, 0.0, 2.0);
    let met = |high: f64| still.covers(DVec3::Z, DVec3::Y, high).share_of_the_wash;

    assert!((still.most_it_pushes(1000.0, 1.0) - 2000.0).abs() < 1e-6);
    assert!((met(0.2) - 0.5).abs() < 1e-9);
    assert!((met(0.8) - 1.0).abs() < 1e-9);
}
