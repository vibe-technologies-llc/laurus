use egui::{Color32, Pos2, Rect, Response, Sense, Ui, Vec2, vec2};
use laurus_platform::{Edge, Framing, Steer};

use crate::{bench::Ask, glyph::Icon, look};

pub const MINIMIZES: &str = "Minimize";
pub const MAXIMIZES: &str = "Maximize";
pub const RESTORES: &str = "Restore";
pub const CLOSES: &str = "Close";

const HELD_BY_AN_EDGE: f32 = 4.0;
const HELD_BY_A_CORNER: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Near {
    Less,
    More,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn near(along: f32, length: f32, within: f32) -> Option<Near> {
    if along < within {
        Some(Near::Less)
    } else if along >= length - within {
        Some(Near::More)
    } else {
        None
    }
}

pub fn edge_at(window: Vec2, at: Pos2) -> Option<Edge> {
    let is_inside = Rect::from_min_size(Pos2::ZERO, window).contains(at);

    let across = near(at.x, window.x, HELD_BY_AN_EDGE);
    let down = near(at.y, window.y, HELD_BY_AN_EDGE);

    if !is_inside || (across.is_none() && down.is_none()) {
        return None;
    }

    let across = across.or_else(|| near(at.x, window.x, HELD_BY_A_CORNER));
    let down = down.or_else(|| near(at.y, window.y, HELD_BY_A_CORNER));

    match (across, down) {
        (Some(Near::Less), None) => Some(Edge::Left),
        (Some(Near::More), None) => Some(Edge::Right),
        (None, Some(Near::Less)) => Some(Edge::Top),
        (None, Some(Near::More)) => Some(Edge::Bottom),
        (Some(Near::Less), Some(Near::Less)) => Some(Edge::TopLeft),
        (Some(Near::More), Some(Near::Less)) => Some(Edge::TopRight),
        (Some(Near::Less), Some(Near::More)) => Some(Edge::BottomLeft),
        (Some(Near::More), Some(Near::More)) => Some(Edge::BottomRight),
        (None, None) => None,
    }
}

pub fn moved_by(ui: &Ui, bar: Rect, framing: Framing) -> Option<Steer> {
    let held = ui.interact(
        bar,
        ui.scope_id().with("title bar"),
        Sense::CLICK | Sense::DRAG,
    );

    if held.double_clicked() && framing.can_be_maximized {
        Some(if framing.is_maximized {
            Steer::Restore
        } else {
            Steer::Maximize
        })
    } else if held.drag_started() {
        Some(Steer::Move)
    } else {
        None
    }
}

const fn controls_of(framing: Framing) -> [Option<Control>; 3] {
    let maximizes = if framing.is_maximized {
        Control::Restore
    } else {
        Control::Maximize
    };

    [
        if framing.can_be_minimized {
            Some(Control::Minimize)
        } else {
            None
        },
        if framing.can_be_maximized {
            Some(maximizes)
        } else {
            None
        },
        Some(Control::Close),
    ]
}

pub fn width_of_the_controls(framing: Framing) -> f32 {
    let shown = controls_of(framing).iter().flatten().count();

    shown as f32 * look::WINDOW_CONTROL
}

pub fn controls(ui: &Ui, top_right: Pos2, framing: Framing, asks: &mut Vec<Ask>) -> Option<Steer> {
    let mut steers = None;
    let mut left = top_right.x - width_of_the_controls(framing);

    for control in controls_of(framing).into_iter().flatten() {
        let rect = Rect::from_min_size(
            Pos2::new(left, top_right.y),
            vec2(look::WINDOW_CONTROL, look::BAR),
        );

        left += look::WINDOW_CONTROL;

        if !pressed(ui, rect, control).clicked() {
            continue;
        }

        match control {
            Control::Minimize => steers = Some(Steer::Minimize),
            Control::Maximize => steers = Some(Steer::Maximize),
            Control::Restore => steers = Some(Steer::Restore),
            Control::Close => asks.push(Ask::Leave),
        }
    }

    steers
}

fn pressed(ui: &Ui, rect: Rect, control: Control) -> Response {
    let (icon, name) = match control {
        Control::Minimize => (Icon::Minimize, MINIMIZES),
        Control::Maximize => (Icon::Maximize, MAXIMIZES),
        Control::Restore => (Icon::Restore, RESTORES),
        Control::Close => (Icon::Close, CLOSES),
    };

    let response = ui
        .interact(rect, ui.scope_id().with(name), Sense::click())
        .on_hover_text(name);
    let is_down = response.is_pointer_button_down_on();
    let is_close = control == Control::Close;

    let (fill, colour) = match (is_close, is_down, response.hovered()) {
        (true, true, _) => (look::WRONG.gamma_multiply(0.8), look::UNDER_ALL),
        (true, false, true) => (look::WRONG, look::UNDER_ALL),
        (false, true, _) => (look::PRESSED, look::BRIGHT),
        (false, false, true) => (look::RAISED, look::BRIGHT),
        (_, false, false) => (Color32::TRANSPARENT, look::QUIET),
    };

    ui.painter().rect_filled(rect, 0.0, fill);
    icon.paint(ui.painter(), rect.center(), colour);
    look::named(ui, &response, name);

    response
}

#[cfg(test)]
mod tests {
    use egui::{Pos2, pos2, vec2};
    use laurus_platform::{Edge, Framing};

    use super::{
        Control, HELD_BY_A_CORNER, HELD_BY_AN_EDGE, controls_of, edge_at, width_of_the_controls,
    };
    use crate::look;

    const WINDOW: egui::Vec2 = vec2(1280.0, 720.0);

    fn at(x: f32, y: f32) -> Option<Edge> {
        edge_at(WINDOW, pos2(x, y))
    }

    #[test]
    fn each_edge_is_held_a_few_points_in_and_nothing_further() {
        let middle = WINDOW / 2.0;
        let inside = HELD_BY_AN_EDGE;

        assert_eq!(at(0.0, middle.y), Some(Edge::Left));
        assert_eq!(at(inside - 0.5, middle.y), Some(Edge::Left));
        assert_eq!(at(inside, middle.y), None);
        assert_eq!(at(WINDOW.x - 1.0, middle.y), Some(Edge::Right));
        assert_eq!(at(WINDOW.x - inside - 0.5, middle.y), None);
        assert_eq!(at(middle.x, 0.0), Some(Edge::Top));
        assert_eq!(at(middle.x, WINDOW.y - 1.0), Some(Edge::Bottom));
        assert_eq!(at(middle.x, middle.y), None);
    }

    #[test]
    fn a_corner_reaches_further_along_both_edges_it_joins() {
        let along = HELD_BY_A_CORNER - 1.0;

        assert_eq!(at(0.0, 0.0), Some(Edge::TopLeft));
        assert_eq!(at(0.0, along), Some(Edge::TopLeft));
        assert_eq!(at(along, 0.0), Some(Edge::TopLeft));
        assert_eq!(at(0.0, HELD_BY_A_CORNER), Some(Edge::Left));
        assert_eq!(at(WINDOW.x - 1.0, along), Some(Edge::TopRight));
        assert_eq!(at(WINDOW.x - along, 0.0), Some(Edge::TopRight));
        assert_eq!(at(1.0, WINDOW.y - along), Some(Edge::BottomLeft));
        assert_eq!(
            at(WINDOW.x - along, WINDOW.y - 1.0),
            Some(Edge::BottomRight)
        );
        assert_eq!(at(along, along), None);
    }

    #[test]
    fn a_point_outside_the_window_is_on_no_edge() {
        assert_eq!(at(-1.0, 100.0), None);
        assert_eq!(at(100.0, WINDOW.y + 1.0), None);
        assert_eq!(edge_at(WINDOW, Pos2::new(f32::NAN, 10.0)), None);
    }

    #[test]
    fn the_controls_offered_are_shown_and_the_close_always() {
        let maximized = Framing {
            is_maximized: true,
            ..Framing::default()
        };
        let bare = Framing {
            can_be_minimized: false,
            can_be_maximized: false,
            ..Framing::default()
        };

        assert_eq!(
            controls_of(Framing::default()),
            [
                Some(Control::Minimize),
                Some(Control::Maximize),
                Some(Control::Close)
            ]
        );
        assert_eq!(controls_of(maximized)[1], Some(Control::Restore));
        assert_eq!(controls_of(bare), [None, None, Some(Control::Close)]);
        assert!((width_of_the_controls(bare) - look::WINDOW_CONTROL).abs() < f32::EPSILON);
    }
}
