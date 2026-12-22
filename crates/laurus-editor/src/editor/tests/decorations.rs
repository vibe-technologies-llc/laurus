use std::time::Duration;

use egui::{Pos2, pos2};
use laurus_platform::{Button, Cursor, Decorations, Edge, Event, Framing, Press, Steer};

use super::{Driven, FRAME, button, moved};
use crate::decorations::{CLOSES, MAXIMIZES, MINIMIZES, RESTORES};

const A_WHILE: Duration = Duration::from_secs(1);
const ON_THE_BAR: Pos2 = pos2(540.0, 16.0);
const ON_THE_BOTTOM_EDGE: Pos2 = pos2(800.0, 898.0);
const IN_THE_TOP_RIGHT_CORNER: Pos2 = pos2(1598.0, 1.0);

impl Driven {
    fn steers(&mut self, frames: &[&[Event]]) -> Vec<Steer> {
        frames
            .iter()
            .filter_map(|events| self.frame(events).steers)
            .collect()
    }

    fn clicks_to_steer(&mut self, at: Pos2) -> Vec<Steer> {
        self.steers(&[
            &[moved(at)],
            &[button(Button::Left, Press::Pressed)],
            &[button(Button::Left, Press::Released)],
            &[],
        ])
    }

    fn named_at(&self, name: &str) -> Pos2 {
        self.finds(name)
            .unwrap_or_else(|| panic!("{name} is not among {:?}", self.said()))
    }
}

fn pressed() -> Event {
    button(Button::Left, Press::Pressed)
}

fn released() -> Event {
    button(Button::Left, Press::Released)
}

#[test]
fn the_title_bar_moves_the_window_and_a_double_click_on_it_maximizes_and_restores_it() {
    let Some(mut driven) = Driven::new("title-bar") else {
        return;
    };

    let dragged = driven.steers(&[
        &[moved(ON_THE_BAR)],
        &[pressed()],
        &[moved(ON_THE_BAR + egui::vec2(20.0, 0.0))],
        &[moved(ON_THE_BAR + egui::vec2(40.0, 0.0))],
        &[released()],
    ]);
    let double_click = [
        &[moved(ON_THE_BAR)][..],
        &[pressed()],
        &[released()],
        &[pressed()],
        &[released()],
        &[],
    ];
    let maximized = driven.steers(&double_click);

    driven.framing.is_maximized = true;
    driven.passes = A_WHILE;
    driven.frame(&[]);
    driven.passes = FRAME;

    let restored = driven.steers(&double_click);

    assert_eq!(dragged, [Steer::Move]);
    assert_eq!(maximized, [Steer::Maximize]);
    assert_eq!(restored, [Steer::Restore]);
}

#[test]
fn the_controls_at_the_end_of_the_bar_minimize_maximize_and_close_the_editor() {
    let Some(mut driven) = Driven::new("controls") else {
        return;
    };

    let minimize = driven.named_at(MINIMIZES);
    let minimized = driven.clicks_to_steer(minimize);
    let maximize = driven.named_at(MAXIMIZES);
    let maximized = driven.clicks_to_steer(maximize);

    driven.framing.is_maximized = true;
    driven.frame(&[]);

    let restore = driven.named_at(RESTORES);
    let restored = driven.clicks_to_steer(restore);

    assert_eq!(minimized, [Steer::Minimize]);
    assert_eq!(maximized, [Steer::Maximize]);
    assert_eq!(restored, [Steer::Restore]);
    assert!(driven.finds(MAXIMIZES).is_none());
    assert!(!driven.editor.leaves());

    let close = driven.named_at(CLOSES);

    driven.clicks_to_steer(close);

    assert!(driven.editor.leaves());
}

#[test]
fn a_control_the_compositor_does_not_offer_is_not_shown() {
    let Some(mut driven) = Driven::new("offered") else {
        return;
    };

    driven.framing.can_be_minimized = false;
    driven.frame(&[]);

    assert!(driven.finds(MINIMIZES).is_none());
    assert!(driven.finds(MAXIMIZES).is_some());
    assert!(driven.finds(CLOSES).is_some());
}

#[test]
fn an_edge_resizes_the_window_and_what_lies_under_it_hears_nothing_of_the_press() {
    let Some(mut driven) = Driven::new("edges") else {
        return;
    };

    let pointed = driven.frame(&[moved(ON_THE_BOTTOM_EDGE)]);
    let resized = driven.steers(&[&[pressed()], &[released()]]);
    let cornered = driven.frame(&[moved(IN_THE_TOP_RIGHT_CORNER)]);
    let from_the_corner = driven.steers(&[&[pressed()], &[released()]]);

    assert_eq!(pointed.cursor, Edge::Bottom.cursor());
    assert_eq!(resized, [Steer::Resize(Edge::Bottom)]);
    assert_eq!(cornered.cursor, Cursor::ResizeDownLeft);
    assert_eq!(from_the_corner, [Steer::Resize(Edge::TopRight)]);
    assert!(!driven.editor.leaves());

    driven.framing.is_maximized = true;

    let held = driven.frame(&[moved(ON_THE_BOTTOM_EDGE)]);
    let not_resized = driven.steers(&[&[pressed()], &[released()]]);

    assert_ne!(held.cursor, Edge::Bottom.cursor());
    assert!(not_resized.is_empty(), "{not_resized:?}");
}

#[test]
fn a_drag_begun_inside_the_window_is_not_taken_by_an_edge_it_comes_to() {
    let Some(mut driven) = Driven::new("dragged-to-an-edge") else {
        return;
    };

    let inside = pos2(ON_THE_BOTTOM_EDGE.x, ON_THE_BOTTOM_EDGE.y - 100.0);

    let steered = driven.steers(&[
        &[moved(inside)],
        &[pressed()],
        &[moved(ON_THE_BOTTOM_EDGE)],
        &[released()],
    ]);

    assert!(steered.is_empty(), "{steered:?}");
}

#[test]
fn where_the_compositor_draws_the_title_bar_the_editor_draws_none_of_it() {
    let Some(mut driven) = Driven::new("decorated") else {
        return;
    };

    driven.framing = Framing {
        decorations: Decorations::ByTheCompositor,
        ..Framing::default()
    };
    driven.frame(&[]);

    let pointed = driven.frame(&[moved(ON_THE_BOTTOM_EDGE)]);
    let steered = driven.steers(&[
        &[pressed()],
        &[released()],
        &[moved(ON_THE_BAR)],
        &[pressed()],
        &[moved(ON_THE_BAR + egui::vec2(40.0, 0.0))],
        &[released()],
        &[pressed()],
        &[released()],
    ]);

    assert!(steered.is_empty(), "{steered:?}");
    assert_ne!(pointed.cursor, Edge::Bottom.cursor());

    for name in [MINIMIZES, MAXIMIZES, RESTORES, CLOSES] {
        assert!(driven.finds(name).is_none(), "{name}");
    }
}
