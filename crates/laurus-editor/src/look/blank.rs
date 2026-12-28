use egui::{Align, Label, Layout, RichText, ScrollArea, Ui, UiBuilder, vec2};

use super::{DIM, GAP, HEADING, ICON, INDENT, PAD, QUIET, SMALL, TEXT, medium};
use crate::glyph::Icon;

const WIDEST: f32 = 360.0;
const LEAST_FOR_AN_ICON: f32 = 168.0;
const OF_THE_ROOM_ABOVE: f32 = 0.42;
const TIMES: u8 = 2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Blank<'a> {
    pub icon: Option<Icon>,
    pub title: &'a str,
    pub line: &'a str,
}

pub fn blank<Shown>(ui: &mut Ui, blank: Blank<'_>, does: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    let room = ui.available_rect_before_wrap();
    let known = ui.scope_id().with(("blank", blank.title));

    let high = ui
        .data(|data| data.get_temp::<f32>(known))
        .unwrap_or(room.height() * 0.5);
    let within = room
        .shrink2(vec2(INDENT, PAD))
        .with_min_y(room.top() + ((room.height() - high) * OF_THE_ROOM_ABOVE).max(PAD))
        .intersect(ui.clip_rect());

    let shown = ui.scope_builder(
        UiBuilder::new()
            .max_rect(within)
            .layout(Layout::top_down(Align::Center)),
        |ui| {
            ScrollArea::vertical()
                .id_salt(("blank-scroll", blank.title))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let wide = ui.available_width().min(WIDEST);

                    ui.set_min_width(wide);
                    ui.set_max_width(wide);
                    ui.set_width(wide);
                    ui.spacing_mut().item_spacing = vec2(GAP, SMALL);

                    if let Some(icon) = blank.icon.filter(|_| room.height() >= LEAST_FOR_AN_ICON) {
                        let size = ICON * f32::from(TIMES);
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(size, size), egui::Sense::hover());

                        icon.paint_times(ui.painter(), rect.center(), DIM, TIMES);
                        ui.add_space(SMALL);
                    }

                    if !blank.title.is_empty() {
                        ui.add(
                            Label::new(
                                RichText::new(blank.title)
                                    .size(HEADING)
                                    .family(medium())
                                    .color(TEXT),
                            )
                            .wrap(),
                        );
                    }

                    if !blank.line.is_empty() {
                        ui.add(Label::new(RichText::new(blank.line).color(QUIET)).wrap());
                    }

                    ui.add_space(SMALL);
                    does(ui)
                })
                .inner
        },
    );
    let took = shown.response.rect.height();

    if (took - high).abs() > 0.5 {
        ui.data_mut(|data| data.insert_temp(known, took));
        ui.ctx().request_repaint();
    }

    shown.inner
}

pub fn nothing(ui: &mut Ui, icon: Icon, title: &str, line: &str) {
    let told = Blank {
        icon: Some(icon),
        title,
        line,
    };

    blank(ui, told, |_| ());
}
