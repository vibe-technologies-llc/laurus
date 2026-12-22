use egui::{Color32, Pos2, Rect, Response, Sense, Ui, Vec2, vec2};
use laurus_platform::{Control, Edge, Framing, Grip, Steer};

use crate::{bench::Ask, glyph::Icon, look};

pub const MINIMIZES: &str = "Minimize";
pub const MAXIMIZES: &str = "Maximize";
pub const RESTORES: &str = "Restore";
pub const CLOSES: &str = "Close";

const HELD_FROM_WITHIN: Grip = Grip {
    inside: 4.0,
    outside: 0.0,
    along_a_corner: 16.0,
};

pub fn edge_at(window: Vec2, at: Pos2) -> Option<Edge> {
    Edge::held_at(at.into(), window.into(), HELD_FROM_WITHIN)
}

pub fn moved_by(ui: &Ui, bar: Rect, framing: Framing) -> Option<Steer> {
    let held = ui.interact(
        bar,
        ui.scope_id().with("title bar"),
        Sense::CLICK | Sense::DRAG,
    );

    held.double_clicked()
        .then(|| framing.turned_over())
        .flatten()
        .or_else(|| held.drag_started().then_some(Steer::Move))
}

pub fn controls(ui: &Ui, top_right: Pos2, framing: Framing, asks: &mut Vec<Ask>) -> Option<Steer> {
    let mut steers = None;
    let mut left = top_right.x - framing.width_of_the_controls();

    for control in framing.controls().into_iter().flatten() {
        let rect = Rect::from_min_size(
            Pos2::new(left, top_right.y),
            vec2(look::WINDOW_CONTROL, look::BAR),
        );

        left += look::WINDOW_CONTROL;

        if !pressed(ui, rect, control).clicked() {
            continue;
        }

        steers = control.steers();

        if steers.is_none() {
            asks.push(Ask::Leave);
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
