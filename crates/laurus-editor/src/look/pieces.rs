use egui::{
    Align, Color32, DragValue, FontId, Frame, InnerResponse, Layout, Margin, Rect, Response,
    RichText, Role, Sense, Shape, Ui, UiBuilder, WidgetInfo, epaint::RectShape, pos2, vec2,
};

use super::{
    BODY, BORDER, BRIGHT, CHOSEN, CONTROL, FLOATS, GLASS, HOVERED, ICON, INPUT, NESTED, PAD, QUIET,
    RAISED, ROUND, SMALL, SMALL_TYPE, TEXT, TIGHT, UNDER_ALL, hairline, medium, named,
    number_as_it_is, ring,
};
use crate::glyph::Icon;

const SWITCH: egui::Vec2 = vec2(28.0, 16.0);
const KNOB: f32 = 12.0;
const OFFER: f32 = 40.0;
const SEGMENT: f32 = CONTROL - 2.0 * TIGHT;

pub fn eyebrow(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size(SMALL_TYPE)
        .family(medium())
        .color(QUIET)
}

pub fn card() -> Frame {
    Frame::new()
        .fill(RAISED)
        .corner_radius(FLOATS)
        .inner_margin(Margin::same(PAD as i8))
}

pub fn floating(ui: &Ui) -> Frame {
    Frame::new()
        .fill(GLASS)
        .stroke(hairline(ui.ctx(), BORDER))
        .corner_radius(FLOATS)
        .inner_margin(Margin::same(SMALL as i8))
}

pub fn segments<Shown>(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    Frame::new()
        .fill(INPUT)
        .corner_radius(ROUND)
        .inner_margin(Margin::same(TIGHT as i8))
        .show(ui, |ui| {
            let spacing = ui.spacing_mut();

            spacing.item_spacing.x = TIGHT;
            spacing.interact_size.y = SEGMENT;
            spacing.button_padding.y = 0.0;

            let widgets = &mut ui.visuals_mut().widgets;

            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.corner_radius = NESTED;
            }

            shows(ui)
        })
        .inner
}

pub fn switch(ui: &mut Ui, current: &mut bool, name: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(SWITCH.x, CONTROL), Sense::click());

    if response.clicked() {
        *current = !*current;
        response.mark_changed();
    }

    let is_on = *current;

    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), is_on, name));

    #[cfg(test)]
    super::keeps_the_name(ui, name, response.rect);

    let slid = ui.ctx().animate_bool_responsive(response.id, is_on);
    let track = Rect::from_center_size(rect.center(), SWITCH);
    let lifted = response.hovered() || response.is_pointer_button_down_on();
    let round = SWITCH.y * 0.5;

    let off = if lifted { BORDER } else { CHOSEN };
    let on = if lifted { BRIGHT } else { TEXT };
    let edge = (SWITCH.y - KNOB) * 0.5 + KNOB * 0.5;
    let knob = pos2(
        egui::lerp(track.left() + edge..=track.right() - edge, slid),
        track.center().y,
    );

    ui.painter()
        .rect_filled(track, round, off.lerp_to_gamma(on, slid));
    ui.painter()
        .circle_filled(knob, KNOB * 0.5, QUIET.lerp_to_gamma(UNDER_ALL, slid));
    ring(ui, &response, track.expand(TIGHT));

    response
}

pub fn number_between(
    ui: &mut Ui,
    width: f32,
    [zero, stands]: [f32; 2],
    field: DragValue<'_>,
) -> Response {
    let [behind, filled, marked] = [(); 3].map(|()| ui.painter().add(Shape::Noop));
    let response = ui
        .scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;

            for state in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                state.weak_bg_fill = Color32::TRANSPARENT;
            }

            number_as_it_is(ui, width, field)
        })
        .inner;
    let rect = response.rect;

    ui.painter()
        .set(behind, RectShape::filled(rect, ROUND, INPUT));

    if response.has_focus() {
        return response;
    }

    let [from, to] = [zero.min(stands), zero.max(stands)];

    if to > from {
        let share = Rect::from_x_y_ranges(
            rect.left() + rect.width() * from..=rect.left() + rect.width() * to,
            rect.y_range(),
        );
        let fill = if response.hovered() || response.dragged() {
            CHOSEN
        } else {
            RAISED
        };

        ui.painter()
            .set(filled, RectShape::filled(share, ROUND, fill));
    }

    if zero > 0.0 && zero < 1.0 {
        let at = rect.left() + rect.width() * zero;
        let line = [pos2(at, rect.top()), pos2(at, rect.bottom())];

        ui.painter().set(
            marked,
            Shape::line_segment(line, hairline(ui.ctx(), BORDER)),
        );
    }

    response
}

pub fn over_the_view<Shown>(
    ui: &mut Ui,
    name: &str,
    within: Rect,
    is_at_the_right: bool,
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> InnerResponse<Shown> {
    let id = ui.scope_id().with(name);
    let before = ui.data(|data| data.get_temp::<Rect>(id));

    if let Some(before) = before {
        ui.interact(before, id, Sense::CLICK | Sense::DRAG);
    }

    let layout = if is_at_the_right {
        Layout::right_to_left(Align::Min)
    } else {
        Layout::left_to_right(Align::Min)
    };
    let shown = ui
        .scope_builder(UiBuilder::new().max_rect(within).layout(layout), |ui| {
            floating(ui).show(ui, shows)
        })
        .inner;

    ui.data_mut(|data| data.insert_temp(id, shown.response.rect));

    shown
}

pub fn wide_beside_each_other(ui: &Ui, said: impl Iterator<Item = String>) -> f32 {
    let padding = 2.0 * ui.spacing().button_padding.x + TIGHT;
    let wide: f32 = said
        .map(|said| {
            let words = ui
                .painter()
                .layout_no_wrap(said, FontId::new(BODY, medium()), TEXT);

            words.size().x + padding
        })
        .sum();

    wide + 2.0 * TIGHT
}

pub fn fit_beside_each_other(ui: &Ui, said: impl Iterator<Item = String>) -> bool {
    wide_beside_each_other(ui, said) <= ui.available_width()
}

pub fn icon_seen_when(ui: &mut Ui, within: Rect, said: (Icon, &str), is_seen: bool) -> Response {
    shows_an_icon(ui, within, said, (is_seen, Sense::click()))
}

pub fn icon_within_a_stop(
    ui: &mut Ui,
    within: Rect,
    said: (Icon, &str),
    is_seen: bool,
) -> Response {
    shows_an_icon(ui, within, said, (is_seen, Sense::CLICK))
}

fn shows_an_icon(
    ui: &mut Ui,
    within: Rect,
    (icon, name): (Icon, &str),
    (is_seen, sense): (bool, Sense),
) -> Response {
    let response = ui.interact(within, ui.make_persistent_id(name), sense);

    if response.hovered() {
        ui.painter().rect_filled(within, ROUND, HOVERED);
    }

    if is_seen || response.hovered() || response.has_focus() {
        let colour = if response.hovered() { BRIGHT } else { QUIET };

        icon.paint(ui.painter(), within.center(), colour);
    }

    ring(ui, &response, within);
    named(ui, &response, name);

    response
}

pub struct Offered<'a> {
    pub icon: Icon,
    pub title: &'a str,
    pub line: &'a str,
    pub is_first: bool,
}

pub fn offer(ui: &mut Ui, offered: &Offered<'_>) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), OFFER), Sense::click());
    let lifted = response.hovered() || response.has_focus();
    let icon_at = pos2(rect.left() + PAD + ICON * 0.5, rect.center().y);

    let words = rect
        .with_min_x(icon_at.x + ICON * 0.5 + PAD)
        .with_max_x(rect.right() - PAD);
    let half = words.height() * 0.5;

    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), offered.title));

    if lifted || offered.is_first {
        ui.painter()
            .rect_filled(rect, ROUND, if lifted { CHOSEN } else { HOVERED });
    }

    offered
        .icon
        .paint(ui.painter(), icon_at, if lifted { BRIGHT } else { QUIET });
    super::named_in(
        ui,
        words.with_max_y(words.top() + half + TIGHT),
        offered.title,
        if lifted { BRIGHT } else { TEXT },
        medium(),
    );
    super::said_in(
        ui,
        words.with_min_y(words.top() + half),
        offered.line,
        QUIET,
        FontId::proportional(SMALL_TYPE),
    );
    ring(ui, &response, rect);

    response
}
