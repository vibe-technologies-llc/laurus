use egui::{Rect, pos2};
use glam::{DVec2, DVec3, Mat3, Quat, Vec3};
use laurus_render::{Exposure, Flat, Grading, Lens, Shutter, View};
use laurus_runtime::InThePlane;

use super::{Following, Steady};
use crate::{camera::Camera, handles::Change};

const A_QUARTER_OF_A_DEGREE: f32 = 0.0044;

fn steady() -> Steady {
    Steady {
        upmost: Vec3::Y,
        facing: Vec3::Y,
        turn: Quat::IDENTITY,
    }
}

fn leaning(from_up: f32, around: f32) -> Vec3 {
    Quat::from_rotation_y(around) * Quat::from_rotation_z(from_up) * Vec3::Y
}

#[test]
fn what_is_turned_to_a_surface_stands_along_its_normal_and_back_on_level_ground() {
    let facing = leaning(0.6, 1.1);
    let mut steady = steady();

    steady.turns_onto(facing, false);

    assert!((steady.turn * Vec3::Y).abs_diff_eq(facing, 1e-5));

    steady.turns_onto(Vec3::Y, false);

    assert_eq!(steady.turn, Quat::IDENTITY);
}

#[test]
fn a_normal_that_changes_a_little_never_spins_what_is_turned_to_it() {
    let mut steady = steady();

    steady.turns_onto(leaning(1.5, 0.0), false);

    for step in 1..400_u16 {
        let before = steady.turn;
        let wobble = f32::from(step % 2) * A_QUARTER_OF_A_DEGREE;

        steady.turns_onto(leaning(1.5 + wobble, wobble), false);

        assert!(before.angle_between(steady.turn) < 3.0 * A_QUARTER_OF_A_DEGREE);
    }

    assert!((steady.turn * Vec3::Y).abs_diff_eq(steady.facing, 1e-4));
}

#[test]
fn in_the_plane_the_turn_depends_on_the_side_under_it_and_not_on_the_way_there() {
    let slope = Vec3::new(-1.0, 1.0, 0.0).normalize();
    let mut straight = steady();
    let mut round = steady();

    straight.turns_onto(slope, true);
    round.turns_onto(Vec3::X, true);
    round.turns_onto(Vec3::NEG_Y, true);
    round.turns_onto(slope, true);

    assert!(straight.turn.abs_diff_eq(round.turn, 1e-6));
    assert!((round.turn * Vec3::Y).abs_diff_eq(slope, 1e-5));
}

fn a_flat_camera() -> Camera {
    Camera::of(
        &View {
            position: DVec3::new(0.0, 0.0, 100.0),
            toward: Vec3::NEG_Z,
            up: Vec3::Y,
            vertical_field: 1.0,
            exposure: Exposure::Metered { brighter: 0.0 },
            white: None,
            flat: Some(Flat { high: 16.0 }),
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        },
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0)),
    )
}

fn a_box_over(outline: [DVec2; 2], turns: bool) -> Following {
    let corners = [-0.5, 0.5]
        .into_iter()
        .flat_map(|x| [-0.5, 0.5].map(|y| DVec3::new(x, 5.0 + y, 0.0)))
        .collect();

    Following {
        plane: Some(vec![InThePlane {
            solid: Vec::new(),
            one_way: vec![outline],
        }]),
        steady: turns.then(steady),
        things: Vec::new(),
        dragged: Vec::new(),
        corners,
        others: Vec::new(),
        looked: Vec::new(),
        heard_at: None,
        landed: None,
        let_go: None,
        waited: 0,
    }
}

fn dragged_to(following: &mut Following, pointed: DVec3) -> (DVec3, Mat3) {
    let camera = a_flat_camera();
    let at = camera.shows(pointed).expect("in sight");
    let from = DVec3::new(0.0, 5.0, 0.0);

    assert!(following.lands_in_the_plane(&camera, at));

    let dragged = following.change(from, &camera).expect("a side under it");
    let Change::Moved(by) = dragged.change else {
        panic!("it is moved");
    };

    (from + by, Mat3::from_quat(dragged.turn))
}

#[test]
fn along_surfaces_in_the_plane_lays_the_box_against_the_side_under_the_pointer() {
    let floor = [DVec2::new(-6.0, 0.0), DVec2::new(6.0, 0.0)];
    let mut following = a_box_over(floor, false);

    let (stands, turned) = dragged_to(&mut following, DVec3::new(2.0, 0.8, 0.0));

    assert!(
        stands.abs_diff_eq(DVec3::new(2.0, 0.5, 0.0), 1e-3),
        "{stands}"
    );
    assert_eq!(turned, Mat3::IDENTITY);
}

#[test]
fn turned_to_what_it_lies_on_a_box_dragged_onto_a_slope_leans_with_it() {
    let slope = [DVec2::new(-4.0, -4.0), DVec2::new(4.0, 4.0)];
    let mut following = a_box_over(slope, true);

    let (stands, turned) = dragged_to(&mut following, DVec3::new(-0.2, 0.2, 0.0));
    let out = DVec3::new(-1.0, 1.0, 0.0).normalize();

    assert!((turned * Vec3::Y).abs_diff_eq(out.as_vec3(), 1e-4));
    assert!((stands.dot(out) - 0.5).abs() < 1e-3, "{stands}");
}
