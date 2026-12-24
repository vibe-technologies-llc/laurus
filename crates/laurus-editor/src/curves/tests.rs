use laurus_scene::{Id, Place, Point, Row, Written};

use super::{curve_of, goes_on_after, lays_a_curve, points_of};
use crate::{document::Among, graphing::tests::Scratch};

const EMPTY: &str = "laurus = \"scene\"\nversion = 1\n";

fn a_row() -> Written {
    Written::default()
        .with(&Place {
            at: [10.0, 1.0, 0.0],
            bearing: 90.0,
            ..Place::default()
        })
        .with(&Row::default())
}

#[test]
fn what_is_laid_along_a_curve_is_added_with_two_points_and_undone_at_once() {
    let scratch = Scratch::new("curves-added");
    let mut document = scratch.opened(EMPTY);

    let before = document.scene().clone();
    let row = lays_a_curve(&mut document, "row", a_row()).expect("a row");
    let points = points_of(&document, &row);

    assert_eq!(points.len(), 2);
    assert!((points[0].1.distance(points[1].1) - 4.0).abs() < 1e-6);
    assert_eq!(curve_of(&document, &points[1].0), Some(row));

    document.undo();

    assert_eq!(document.scene(), &before);
}

#[test]
fn another_point_goes_on_from_the_last_or_halfway_to_the_next() {
    let scratch = Scratch::new("curves-go-on");
    let mut document = scratch.opened(EMPTY);

    let row = lays_a_curve(&mut document, "row", a_row()).expect("a row");
    let [first, last] = [0, 1].map(|at| points_of(&document, &row)[at].0.clone());

    let halfway = goes_on_after(&mut document, &first).expect("a point");
    let beyond = goes_on_after(&mut document, &row).expect("a point");

    let points = points_of(&document, &row);
    let named: Vec<&Id> = points.iter().map(|(id, _)| id).collect();
    let ranks: Vec<i32> = named
        .iter()
        .map(|id| {
            document.scene().entities[*id]
                .part::<Point>()
                .expect("a point")
                .rank
        })
        .collect();

    assert_eq!(named, [&first, &halfway, &last, &beyond]);
    assert!(ranks.is_sorted_by(|one, other| one < other), "{ranks:?}");
    assert!((points[1].1.distance(points[0].1) - 2.0).abs() < 2e-3);
    assert!((points[3].1.distance(points[2].1) - 4.0).abs() < 2e-3);
}

#[test]
fn nothing_but_a_curve_or_a_point_of_one_takes_another_point() {
    let scratch = Scratch::new("curves-alone");
    let mut document = scratch.opened(EMPTY);

    let alone = document
        .add(
            "alone",
            Written::default().with(&Point::default()),
            &Among::ByItsId,
        )
        .expect("an entity");

    assert_eq!(curve_of(&document, &alone), None);
    assert_eq!(goes_on_after(&mut document, &alone), None);
}
