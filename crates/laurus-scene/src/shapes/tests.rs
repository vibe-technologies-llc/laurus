use std::f32::consts::PI;

use glam::Vec2;

use super::{
    Cut, MOST_CORNERS, MOST_CORNERS_OF_A_PROFILE, MOST_POINTS, area_twice, corners_of,
    corners_written,
};
use crate::{
    error::{Error, Result},
    parts::{FlatShape, Profile},
};

fn of(form: &str) -> FlatShape {
    FlatShape {
        form: form.to_owned(),
        ..FlatShape::default()
    }
}

fn through(form: &str, points: &str) -> FlatShape {
    FlatShape {
        points: points.to_owned(),
        ..of(form)
    }
}

fn cut(shape: &FlatShape) -> Cut {
    let cut = shape.cut().expect("it makes sense");

    for corners in &cut.triangles {
        let [a, b, c] = corners.map(|corner| cut.points[corner as usize]);

        assert!((b - a).perp_dot(c - b) >= -1e-6, "{a} {b} {c}");
    }

    cut
}

fn covered(cut: &Cut) -> f32 {
    cut.triangles
        .iter()
        .map(|corners| {
            let [a, b, c] = corners.map(|corner| cut.points[corner as usize]);

            (b - a).perp_dot(c - a) / 2.0
        })
        .sum()
}

fn enclosed(cut: &Cut) -> f32 {
    cut.sides().map(|[from, to]| from.perp_dot(to) / 2.0).sum()
}

fn nearly(one: f32, other: f32) -> bool {
    (one - other).abs() <= 2e-3 * other.abs().max(1.0)
}

#[test]
fn every_form_covers_what_it_should_and_is_ringed_by_its_edge() {
    let rounded = FlatShape {
        wide: 4.0,
        high: 2.0,
        round: 0.5,
        ..of("rectangle")
    };
    let disc = FlatShape {
        wide: 4.0,
        high: 2.0,
        ..of("disc")
    };
    let arrow = through("polygon", "0 0, 4 2, 0 4, 1 2");
    let turned_the_other_way = through("polygon", "1 2, 0 4, 4 2, 0 0");
    let line = FlatShape {
        width: 0.5,
        ..through("line", "0 0, 4 0, 4 4")
    };
    let round_line = FlatShape {
        width: 0.5,
        round: 1.0,
        ..through("line", "0 0, 4 0")
    };
    let ring = FlatShape {
        width: 0.5,
        ..through("line", "0 0, 4 0, 4 4, 0 4, 0 0")
    };

    for (shape, area) in [
        (of("rectangle"), 1.0),
        (rounded, 8.0 - (4.0 - PI) * 0.25),
        (disc, 2.0 * PI),
        (arrow, 6.0),
        (turned_the_other_way, 6.0),
        (line, 4.0),
        (round_line, 2.0 + PI / 16.0),
        (ring, 8.0),
    ] {
        let cut = cut(&shape);

        assert!(nearly(covered(&cut), area), "{shape:?} {}", covered(&cut));
        assert!(nearly(enclosed(&cut), area), "{shape:?} {}", enclosed(&cut));
    }
}

#[test]
fn a_corner_is_rounded_no_further_than_half_the_shorter_side_beside_it() {
    let pill = FlatShape {
        wide: 4.0,
        high: 1.0,
        round: 50.0,
        ..of("rectangle")
    };

    let cut = cut(&pill);
    let [least, most] = cut.bounds().expect("it has points");

    assert!(nearly(covered(&cut), 3.0 + PI / 4.0));
    assert!(least.distance(Vec2::new(-2.0, -0.5)) < 1e-3);
    assert!(most.distance(Vec2::new(2.0, 0.5)) < 1e-3);
}

#[test]
fn what_has_too_few_corners_to_be_anything_is_nothing() {
    for shape in [
        through("polygon", ""),
        through("polygon", "0 0, 1 1"),
        through("polygon", "0 0, 1 1, 2 2"),
        through("line", "1 1"),
        through("line", "1 1, 1 1"),
    ] {
        assert_eq!(cut(&shape), Cut::default(), "{shape:?}");
    }
}

#[test]
fn corners_are_read_as_they_are_written_and_what_is_no_corner_is_refused() {
    let corners = corners_of(" 0 0, 2.5 -1,\n1e2 3 ,").expect("corners");

    assert_eq!(
        corners,
        [[0.0, 0.0], [2.5, -1.0], [100.0, 3.0]].map(Vec2::from)
    );
    assert_eq!(corners_of(&corners_written(&corners)).ok(), Some(corners));

    for wrong in ["1", "1 2 3", "a 2", "nan 0", "inf 0", "1e9 0"] {
        assert!(
            matches!(corners_of(wrong), Err(Error::NotACorner { text }) if text == wrong),
            "{wrong}"
        );
    }

    assert!(matches!(
        corners_of(&"0 0,".repeat(MOST_CORNERS + 1)),
        Err(Error::TooManyCorners { most: MOST_CORNERS })
    ));
}

#[test]
fn a_shape_of_as_many_corners_as_there_may_be_is_cut_with_no_more_points_than_it_may_have() {
    let star = |corner: usize| {
        let far = if corner.is_multiple_of(2) { 10.0 } else { 6.0 };

        Vec2::from_angle(corner as f32 / MOST_CORNERS as f32 * 2.0 * PI) * far
    };
    let corners: Vec<Vec2> = (0..MOST_CORNERS).map(star).collect();

    for form in ["polygon", "line"] {
        let shape = FlatShape {
            round: 0.01,
            ..through(form, &corners_written(&corners))
        };

        assert!(cut(&shape).points.len() <= MOST_POINTS + 64, "{form}");
    }
}

fn outlines(points: &str) -> Result<Vec<Cut>> {
    Profile {
        points: points.to_owned(),
        ..Profile::default()
    }
    .outlines()
}

#[test]
fn a_profile_is_as_many_outlines_as_its_text_parts_all_wound_one_way() {
    let cuts = outlines("0 0, 1 0, 1 1; 3 0, 3 1, 2 1, 2 0;").expect("two outlines");

    assert_eq!(cuts.len(), 2);
    assert_eq!(cuts[1].points.len(), 4);
    assert!(cuts.iter().all(|cut| area_twice(&cut.points) > 0.0));
    assert_eq!(cuts[1].triangles.len(), 2);
}

#[test]
fn a_profile_that_says_no_corners_is_a_round_of_its_radius() {
    let round = Profile {
        radius: 0.5,
        sides: 12,
        ..Profile::default()
    };

    let cuts = round.outlines().expect("a round");

    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].points.len(), 12);
    assert_eq!(cuts[0].triangles.len(), 10);
    assert!(
        cuts[0]
            .points
            .iter()
            .all(|corner| (corner.length() - 0.5).abs() < 1e-6)
    );
    assert!(area_twice(&cuts[0].points) > 0.0);
}

#[test]
fn a_profile_that_makes_no_sense_is_told_and_one_that_crosses_itself_is_drawn() {
    let many = vec!["0 0, 1 0, 1 1, 0 1"; MOST_CORNERS_OF_A_PROFILE / 4 + 1].join(";");

    assert!(matches!(
        outlines("0 0, 1 1"),
        Err(Error::TooFewCorners { .. })
    ));
    assert!(matches!(
        outlines("0 0, 0 0, 0 0"),
        Err(Error::TooFewCorners { .. })
    ));
    assert!(matches!(outlines(&many), Err(Error::TooManyCorners { .. })));
    assert!(outlines("0 0, 1").is_err());
    assert!(outlines("0 0, 1 1, 1 0, 0 1").is_ok());
}
