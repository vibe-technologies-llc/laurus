use egui::{Align, Label, Layout, RichText, ScrollArea, Ui, vec2};
use tracing::Level;

use crate::{log::Messages, look};

pub fn tone(level: Level) -> egui::Color32 {
    match level {
        Level::ERROR => look::WRONG,
        Level::WARN => look::WARNING,
        Level::INFO => look::QUIET,
        _ => look::DIM,
    }
}

pub fn show(ui: &mut Ui, messages: &Messages) {
    const LEVEL: f32 = 40.0;

    let count = messages.count();

    ui.spacing_mut().item_spacing.y = 0.0;

    look::head(ui, |ui| {
        let said = match count {
            0 => "No messages".to_owned(),
            1 => "1 message".to_owned(),
            _ => format!("{count} messages"),
        };

        ui.label(RichText::new(said).color(look::QUIET));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(count > 0, egui::Button::new("Clear"))
                .clicked()
            {
                messages.clear();
            }
        });
    });
    look::rule(ui);

    if count == 0 {
        return;
    }

    ScrollArea::both()
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show_rows(ui, look::ROW, count, |ui, rows| {
            for message in messages.among(rows) {
                let said = if message.times > 1 {
                    format!("{}  ×{}", message.said, message.times)
                } else {
                    message.said
                };

                ui.horizontal(|ui| {
                    let level = RichText::new(message.level.as_str().to_lowercase())
                        .small()
                        .color(tone(message.level));

                    ui.set_height(look::ROW);
                    ui.add_space(look::PAD);
                    ui.add_sized(vec2(LEVEL, look::ROW), Label::new(level).halign(Align::Min));
                    ui.add(
                        Label::new(said.replace('\n', " "))
                            .selectable(true)
                            .extend(),
                    );
                });
            }
        });
}
