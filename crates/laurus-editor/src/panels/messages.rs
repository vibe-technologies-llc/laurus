use egui::{Align, Label, Layout, RichText, ScrollArea, Ui, vec2};
use tracing::Level;

use crate::{log::Messages, look};

pub fn tone(level: Level) -> egui::Color32 {
    match level {
        Level::ERROR => look::WRONG,
        Level::WARN => look::WARNING,
        Level::INFO => look::ACCENT,
        _ => look::QUIET,
    }
}

pub fn show(ui: &mut Ui, messages: &Messages) {
    let count = messages.count();

    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{count} messages")).color(look::QUIET));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(count > 0, egui::Button::new("Clear"))
                .clicked()
            {
                messages.clear();
            }
        });
    });

    ui.separator();

    if count == 0 {
        look::empty(ui, "No messages", "Editor and game messages appear here");
        return;
    }

    ui.spacing_mut().item_spacing.y = look::TIGHT;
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
                    let level = RichText::new(message.level.as_str())
                        .monospace()
                        .color(tone(message.level));

                    ui.add_sized(vec2(look::CONTROL * 2.0, look::ROW), Label::new(level));
                    ui.add(
                        Label::new(said.replace('\n', " "))
                            .selectable(true)
                            .extend(),
                    );
                });
            }
        });
}
