use egui::{
    Color32, FontId, Mesh, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, lerp, pos2, vec2,
};

use crate::{glyph::Icon, look};

const PICTURED: f32 = 96.0;
const TOLD: f32 = 60.0;
const LINES_AWAY: u8 = 6;
const LINES_ACROSS: i8 = 9;
const SKY: f32 = 0.52;
const TIMES: u8 = 3;

fn ground(ui: &Ui, well: Rect) {
    let horizon = lerp(well.y_range(), SKY);
    let painter = ui.painter_at(well);
    let mut haze = Mesh::default();

    for (y, colour) in [
        (well.top(), look::INPUT),
        (horizon, look::CHOSEN),
        (horizon, look::PRESSED),
        (well.bottom(), look::INPUT),
    ] {
        haze.colored_vertex(pos2(well.left(), y), colour);
        haze.colored_vertex(pos2(well.right(), y), colour);
    }

    for first in [0, 4] {
        haze.add_triangle(first, first + 1, first + 2);
        haze.add_triangle(first + 1, first + 2, first + 3);
    }

    painter.add(Shape::mesh(haze));

    let line = look::hairline(ui.ctx(), look::CHOSEN);
    let depth = well.bottom() - horizon;

    for away in 1..=LINES_AWAY {
        let y = horizon + depth / f32::from(away);

        painter.hline(well.x_range(), y, line);
    }

    for across in -LINES_ACROSS..=LINES_ACROSS {
        let far = well.center().x + f32::from(across) * well.width() * 0.04;
        let near = well.center().x + f32::from(across) * well.width() * 0.24;

        painter.line_segment([pos2(far, horizon), pos2(near, well.bottom())], line);
    }
}

pub fn template(
    ui: &mut Ui,
    (width, is_chosen): (f32, bool),
    icon: Icon,
    name: &str,
    said: &str,
) -> Response {
    let behind = ui
        .stack()
        .iter()
        .map(|one| one.bg_color())
        .find(|colour| *colour != Color32::TRANSPARENT)
        .unwrap_or(look::PANEL);
    let (rect, response) = ui.allocate_exact_size(vec2(width, PICTURED + TOLD), Sense::click());
    let is_lit = response.hovered() || response.has_focus();

    let fill = if response.is_pointer_button_down_on() {
        look::PRESSED
    } else if is_lit {
        look::HOVERED
    } else {
        look::RAISED
    };

    ui.painter().rect_filled(rect, look::FLOATS, fill);

    let (well, told) = rect.split_top_bottom_at_y(rect.top() + PICTURED);

    ground(ui, well);
    look::rounds_off(ui.painter(), rect, f32::from(look::FLOATS.nw), behind);
    icon.paint_times(
        ui.painter(),
        well.center(),
        if is_lit { look::BRIGHT } else { look::TEXT },
        TIMES,
    );

    let inner = told.shrink2(vec2(look::SPACE, look::PAD));
    let (first, second) = inner.split_top_bottom_at_fraction(0.5);

    look::named_in(ui, first, name, look::TEXT, look::medium());
    look::said_in(
        ui,
        second,
        said,
        look::QUIET,
        FontId::proportional(look::SMALL_TYPE),
    );

    if is_chosen || response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            look::FLOATS,
            Stroke::new(2.0 * look::hair(ui.ctx()), look::ACCENT),
            StrokeKind::Inside,
        );
    }

    look::named(ui, &response, name);

    if response.gained_focus() {
        response.scroll_to_me(None);
    }

    response.on_hover_text(said)
}
