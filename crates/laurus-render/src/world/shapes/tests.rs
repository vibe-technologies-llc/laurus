use glam::{DVec3, Mat3, Vec2, Vec3};
use laurus_core::{Group, Sphere, Stage};

use super::{MeshId, Placing, Watching};
use crate::{eye::Basis, stillness::Stillness};

const LOOKING_AHEAD: Basis = Basis {
    forward: Vec3::NEG_Z,
    right: Vec3::X,
    down: Vec3::NEG_Y,
    tangents: Vec2::new(1.0, 0.5),
};

fn from(eye: DVec3) -> Watching<'static> {
    Watching {
        basis: &LOOKING_AHEAD,
        eye,
        a_metre_away: 1e-3,
    }
}

fn stage(error: Option<f32>) -> Stage {
    Stage {
        corners: 0,
        covers: 0,
        groups: 0,
        clusters: 0,
        triangles: 0,
        brings: error.map(|error| Group {
            around: Sphere {
                centre: [0.0; 3],
                radius: 1.0,
            },
            error,
            clusters: 0,
        }),
    }
}

fn placed(turned: Mat3, at: DVec3) -> Placing {
    Placing {
        whose: 0,
        mesh: MeshId(0),
        turned,
        at,
        pose: None,
        stillness: Stillness::Moves,
    }
}

#[test]
fn the_stages_wanted_are_those_whose_error_would_show_and_more_the_nearer_and_the_larger() {
    let stages = [None, Some(0.1), Some(0.01), Some(0.001)].map(stage);
    let far_away = DVec3::X * 1e7;

    let wanted = |metres: f64, large: f32| {
        let (wanted, _) = from(far_away).wants(
            &placed(
                Mat3::from_diagonal(Vec3::splat(large)),
                far_away + DVec3::NEG_Z * metres,
            ),
            &stages,
        );

        wanted
    };

    assert_eq!(
        [102.0, 100.0, 12.0, 10.0, 3.0, 1.5, 0.5].map(|metres| wanted(metres, 1.0)),
        [1, 2, 2, 3, 3, 4, 4]
    );
    assert_eq!(wanted(102.0, 10.0), 3);
}

#[test]
fn a_stage_is_wanted_with_all_before_it_though_one_of_those_is_served_alone() {
    let stages = [None, Some(0.0), Some(0.1), Some(0.0)].map(stage);
    let near = placed(Mat3::IDENTITY, DVec3::NEG_Z * 10.0);

    assert_eq!(from(DVec3::ZERO).wants(&near, &stages).0, 3);
}

#[test]
fn how_far_off_a_shape_may_be_is_told_in_its_own_metres_and_never_as_nothing() {
    let stages = [None, Some(0.5)].map(stage);
    let off_by = |metres: f64, large: f32| {
        let turned = Mat3::from_diagonal(Vec3::splat(large));

        from(DVec3::ZERO)
            .wants(&placed(turned, DVec3::NEG_Z * metres), &stages)
            .1
    };
    let near = |found: f32, wanted: f32| (found - wanted).abs() < wanted * 1e-3;

    assert!(near(off_by(101.0, 1.0), 0.1));
    assert!(near(off_by(104.0, 4.0), 0.025));
    assert!(near(off_by(0.0, 1.0), 1e-3));
    assert!(off_by(1000.0, 1.0).is_infinite());
}

#[test]
fn a_ball_is_in_view_where_any_of_it_may_be_and_never_behind_or_beside() {
    let watching = from(DVec3::ZERO);

    let in_view = [
        (Vec3::NEG_Z * 5.0, 0.1),
        (Vec3::new(4.9, 0.0, -5.0), 0.1),
        (Vec3::new(5.1, 0.0, -5.0), 0.2),
        (Vec3::new(0.0, -2.6, -5.0), 0.2),
        (Vec3::Z * 0.5, 1.0),
    ];
    let out_of_view = [
        (Vec3::Z * 5.0, 1.0),
        (Vec3::new(5.5, 0.0, -5.0), 0.2),
        (Vec3::new(0.0, 2.8, -5.0), 0.2),
    ];

    for (away, radius) in in_view {
        assert!(watching.may_see_a_ball(away, radius), "{away} {radius}");
    }

    for (away, radius) in out_of_view {
        assert!(!watching.may_see_a_ball(away, radius), "{away} {radius}");
    }
}
