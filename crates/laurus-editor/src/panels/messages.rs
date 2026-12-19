use egui::{RichText, ScrollArea, Ui};
use tracing::Level;

use crate::{log::Messages, look};

pub fn show(ui: &mut Ui, messages: &Messages) {
    let row = ui.text_style_height(&egui::TextStyle::Body);

    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} messages", messages.count())).color(look::QUIET));

        if ui.button("Clear").clicked() {
            messages.clear();
        }
    });

    ScrollArea::both()
        .auto_shrink(false)
        .stick_to_bottom(true)
        .show_rows(ui, row, messages.count(), |ui, rows| {
            for message in messages.among(rows) {
                let colour = match message.level {
                    Level::ERROR => look::WRONG,
                    Level::WARN => look::WARNING,
                    _ => look::TEXT,
                };
                let said = if message.times > 1 {
                    format!("{}  ×{}", message.said, message.times)
                } else {
                    message.said
                };

                ui.add(
                    egui::Label::new(RichText::new(said).color(colour))
                        .selectable(true)
                        .extend(),
                );
            }
        });
}
