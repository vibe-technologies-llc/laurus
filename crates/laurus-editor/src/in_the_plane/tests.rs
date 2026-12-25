use glam::{DVec2, DVec3, Mat3, Quat};
use laurus_runtime::InThePlane;
use laurus_scene::Standing;

use super::{Bearer, Cut, Side, around_a_box, let_down, nearest};
use crate::setting_down::{Falling, Fell, Leans};

const FLOOR: u32 = 100;
const PLATFORM: u32 = 101;

fn rectangle(middle: DVec2, half: DVec2) -> Vec<Side> {
    around_a_box(&[(middle - half).extend(0.0), (middle + half).extend(0.0)])
}

fn a_box(thing: u32, at: DVec2, half: DVec2) -> Cut {
    Cut {
        falling: Falling {
            stands: Standing {
                at: at.extend(0.0),
                ..Standing::default()
            },
            things: vec![thing],
            corners: Vec::new(),
        },
        sides: rectangle(at, half),
    }
}

fn solid(thing: u32, sides: Vec<Side>) -> Bearer {
    Bearer {
        thing,
        outline: InThePlane {
            solid: sides,
            one_way: Vec::new(),
        },
    }
}

fn floor() -> Bearer {
    solid(
        FLOOR,
        rectangle(DVec2::new(0.0, -1.0), DVec2::new(10.0, 1.0)),
    )
}

fn stands(fell: Fell) -> DVec3 {
    match fell {
        Fell::ToWhereItStands(standing) => standing.at,
        Fell::Nowhere => DVec3::NAN,
    }
}

#[test]
fn a_box_falls_down_the_plane_onto_the_floor_under_it() {
    let cuts = [a_box(1, DVec2::new(2.0, 5.0), DVec2::splat(0.5))];

    let fell = let_down(&cuts, &[floor()], Leans::AsItStands);

    assert!(stands(fell[0]).abs_diff_eq(DVec3::new(2.0, 0.5, 0.0), 1e-9));
}

#[test]
fn what_has_nothing_under_it_stays_and_a_wall_beside_it_bears_nothing() {
    let wall = solid(FLOOR, rectangle(DVec2::new(1.0, 0.0), DVec2::new(0.5, 3.0)));
    let cuts = [a_box(1, DVec2::new(0.0, 5.0), DVec2::splat(0.5))];

    let fell = let_down(&cuts, &[wall], Leans::AsItStands);

    assert_eq!(fell, [Fell::Nowhere]);
}

#[test]
fn chosen_ones_stacked_fall_together_and_stay_stacked() {
    let cuts = [
        a_box(1, DVec2::new(0.0, 7.0), DVec2::splat(0.5)),
        a_box(2, DVec2::new(0.0, 3.0), DVec2::splat(0.5)),
    ];
    let bearers = [
        floor(),
        solid(1, cuts[0].sides.clone()),
        solid(2, cuts[1].sides.clone()),
    ];

    let fell = let_down(&cuts, &bearers, Leans::AsItStands);

    assert!((stands(fell[1]).y - 0.5).abs() < 1e-9);
    assert!((stands(fell[0]).y - 1.5).abs() < 1e-9);
}

#[test]
fn a_platform_bears_what_is_above_it_and_not_what_is_below_it() {
    let platform = Bearer {
        thing: PLATFORM,
        outline: InThePlane {
            solid: Vec::new(),
            one_way: vec![[DVec2::new(-3.0, 2.0), DVec2::new(3.0, 2.0)]],
        },
    };
    let bearers = [floor(), platform];
    let above = [a_box(1, DVec2::new(0.0, 6.0), DVec2::splat(0.5))];
    let below = [a_box(1, DVec2::new(0.0, 1.4), DVec2::splat(0.5))];

    let from_above = let_down(&above, &bearers, Leans::AsItStands);
    let from_below = let_down(&below, &bearers, Leans::AsItStands);

    assert!((stands(from_above[0]).y - 2.5).abs() < 1e-9);
    assert!((stands(from_below[0]).y - 0.5).abs() < 1e-9);
}

#[test]
fn what_is_sunk_into_the_floor_is_not_dropped_through_it() {
    let cuts = [a_box(1, DVec2::new(0.0, 0.2), DVec2::splat(0.5))];

    let fell = let_down(&cuts, &[floor()], Leans::AsItStands);

    assert!(stands(fell[0]).abs_diff_eq(DVec3::new(0.0, 0.2, 0.0), 1e-9));
}

#[test]
fn set_down_on_the_slope_a_box_is_turned_to_it_and_let_down_again() {
    let slope = vec![
        [DVec2::new(-4.0, -4.0), DVec2::new(4.0, -4.0)],
        [DVec2::new(4.0, -4.0), DVec2::new(4.0, 4.0)],
        [DVec2::new(4.0, 4.0), DVec2::new(-4.0, -4.0)],
    ];
    let cuts = [a_box(1, DVec2::new(0.0, 5.0), DVec2::splat(0.5))];

    let fell = let_down(&cuts, &[solid(FLOOR, slope)], Leans::WithTheSlope);

    let Fell::ToWhereItStands(standing) = fell[0] else {
        panic!("it lies on the slope");
    };
    let turned = Mat3::from_quat(Quat::from_rotation_z(45_f32.to_radians()));

    assert!(standing.turned.abs_diff_eq(turned, 1e-4));
    assert!(standing.at.y < 2.0 && standing.at.y > 0.0);
}

#[test]
fn the_nearest_side_faces_out_of_what_it_bounds() {
    let floor = floor().outline;

    let above = nearest([&floor], DVec2::new(3.0, 1.0)).expect("a side");
    let within = nearest([&floor], DVec2::new(3.0, -0.2)).expect("a side");
    let beside = nearest([&floor], DVec2::new(12.0, -1.0)).expect("a side");

    assert!(above.on.abs_diff_eq(DVec2::new(3.0, 0.0), 1e-9));
    assert!(above.out.abs_diff_eq(DVec2::Y, 1e-9));
    assert!(within.out.abs_diff_eq(DVec2::Y, 1e-9));
    assert!(beside.out.abs_diff_eq(DVec2::X, 1e-9));
}

#[test]
fn what_is_sunk_a_little_is_lifted_onto_the_floor() {
    let cuts = [a_box(1, DVec2::new(0.0, 0.495), DVec2::splat(0.5))];

    let fell = let_down(&cuts, &[floor()], Leans::AsItStands);

    assert!((stands(fell[0]).y - 0.5).abs() < 1e-9);
}
