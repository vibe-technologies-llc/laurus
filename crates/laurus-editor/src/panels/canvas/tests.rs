use egui::{Rect, pos2};

use super::{ACROSS_A_GRID, BOX, Canvas, DOWN_A_GRID, MARGIN, MOST_FITTED_ZOOM, laid_out};

const TWO_STATES: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(376.0, 40.0),
};
const TALL: Rect = Rect {
    min: pos2(10.0, 20.0),
    max: pos2(510.0, 1020.0),
};
const TALLER: Rect = Rect {
    min: pos2(10.0, 20.0),
    max: pos2(610.0, 1220.0),
};

fn extent(canvas: &Canvas, bounds: Rect) -> Rect {
    Rect::from_min_max(
        canvas.box_at(bounds.min.into()).min,
        canvas.box_at((bounds.max - BOX).into()).max,
    )
}

#[test]
fn a_graph_of_two_states_fills_the_width_of_a_tall_canvas_and_stands_in_its_middle() {
    let mut canvas = Canvas::default();

    canvas.frames(TALL, TWO_STATES);

    let drawn = extent(&canvas, TWO_STATES);

    assert!((drawn.width() - (TALL.width() - MARGIN * 2.0)).abs() < 0.01);
    assert!((drawn.center().y - TALL.center().y).abs() < 0.01);
    assert!(canvas.zoom > 1.0);
}

#[test]
fn a_graph_is_never_drawn_larger_than_the_most_it_is_fitted_to() {
    let mut canvas = Canvas::default();

    canvas.frames(TALLER, Rect::from_min_size(pos2(0.0, 0.0), BOX));

    assert_eq!(canvas.zoom, MOST_FITTED_ZOOM);
}

#[test]
fn a_graph_follows_the_canvas_as_it_is_resized_until_the_person_zooms() {
    let mut canvas = Canvas::default();

    canvas.frames(TALL, TWO_STATES);
    canvas.frames(TALLER, TWO_STATES);

    let drawn = extent(&canvas, TWO_STATES);

    assert!((drawn.width() - (TALLER.width() - MARGIN * 2.0)).abs() < 0.01);

    canvas.zoomed_by(TALLER.center(), 100.0);

    let zoom = canvas.zoom;
    let pan = canvas.pan;

    canvas.frames(TALL, TWO_STATES);

    assert_eq!(canvas.zoom, zoom);
    assert_eq!(canvas.pan, pan);
}

#[test]
fn a_graph_the_person_set_is_framed_again_when_the_canvas_is_forgotten() {
    let mut canvas = Canvas::default();

    canvas.frames(TALL, TWO_STATES);
    canvas.zoomed_by(TALL.center(), -200.0);

    assert!(!canvas.is_following);

    let mut forgotten = Canvas::default();

    forgotten.frames(TALL, TWO_STATES);

    assert_ne!(canvas.zoom, forgotten.zoom);
    assert!(forgotten.is_following);
}

#[test]
fn boxes_without_places_are_laid_on_a_grid_below_those_that_have_one() {
    assert_eq!(laid_out(&[None, None]), [[0.0, 0.0], [ACROSS_A_GRID, 0.0]]);

    let laid = laid_out(&[None, Some([300.0, 120.0]), None]);
    let below = 120.0 + DOWN_A_GRID;

    assert_eq!(laid, [[0.0, below], [300.0, 120.0], [ACROSS_A_GRID, below]]);
    assert_eq!(laid_out(&[None; 5])[4], [0.0, DOWN_A_GRID]);
}
