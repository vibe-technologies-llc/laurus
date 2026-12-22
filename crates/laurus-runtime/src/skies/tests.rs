use glam::Vec3;

use super::turned_clockwise;

#[test]
fn a_sun_in_a_picture_turns_clockwise_with_it() {
    let north = [0.0, 0.0, -1.0];
    let quarters = [Vec3::NEG_Z, Vec3::X, Vec3::Z, Vec3::NEG_X];

    for (nth, wanted) in (0..).zip(quarters) {
        let found = turned_clockwise(north, (90.0 * nth as f32).to_radians());

        assert!(found.distance(wanted) < 1e-6, "{found}, and not {wanted}");
    }

    assert_eq!(turned_clockwise([0.0, 1.0, 0.0], 1.0), Vec3::Y);
}
