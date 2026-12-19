use egui::{RichText, ScrollArea, Sense, TextEdit, Ui, vec2};

use crate::{
    bench::{Ask, Bench},
    files::{Found, Kind},
    glyph, look,
};

const ROW: f32 = 20.0;

pub struct Files {
    kind: Kind,
    sought: String,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            kind: Kind::Model,
            sought: String::new(),
        }
    }
}

impl Files {
    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) -> Option<Found> {
        let mut to_place = None;

        ui.horizontal(|ui| {
            for kind in Kind::ALL {
                ui.selectable_value(&mut self.kind, kind, kind.named());
            }

            ui.separator();
            ui.add(
                TextEdit::singleline(&mut self.sought)
                    .hint_text("Search")
                    .desired_width(140.0),
            );

            if ui
                .button(glyph::AGAIN)
                .on_hover_text("Look for files again")
                .clicked()
            {
                bench.files.look_again();
            }
        });

        let sought = self.sought.to_lowercase();
        let found = bench
            .files
            .of(self.kind)
            .filter(|found| sought.is_empty() || found.file.to_lowercase().contains(&sought))
            .cloned()
            .collect::<Vec<_>>();

        if found.is_empty() {
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Nothing here. Files are looked for beside the scene and among the sources.",
                )
                .color(look::QUIET),
            );
        }

        ScrollArea::vertical()
            .auto_shrink(false)
            .show_rows(ui, ROW, found.len(), |ui, rows| {
                for found in &found[rows] {
                    self.row(ui, found, bench, &mut to_place);
                }
            });

        to_place
    }

    fn row(&self, ui: &mut Ui, found: &Found, bench: &mut Bench, to_place: &mut Option<Found>) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        let (folder, name) = found.file.rsplit_once('/').unwrap_or(("", &found.file));

        if response.hovered() {
            ui.painter().rect_filled(rect, 3.0, look::RAISED);
        }

        let font = egui::TextStyle::Body.resolve(ui.style());
        let middle = rect.left_center();
        let painter = ui.painter_at(rect);

        let named = painter.text(
            middle + vec2(24.0, 0.0),
            egui::Align2::LEFT_CENTER,
            name,
            font.clone(),
            look::TEXT,
        );

        painter.text(
            middle + vec2(5.0, 0.0),
            egui::Align2::LEFT_CENTER,
            found.kind.glyph(),
            font.clone(),
            look::ACCENT,
        );
        painter.text(
            named.right_center() + vec2(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            folder,
            font,
            look::QUIET,
        );

        response.dnd_set_drag_payload(found.clone());

        let response = response.on_hover_text("Drag it into the view, or click twice to place it");

        if response.double_clicked() {
            *to_place = Some(found.clone());
        }

        response.context_menu(|ui| {
            if ui.button("Place").clicked() {
                *to_place = Some(found.clone());
            }

            if found.kind == Kind::Scene
                && ui.button("Open").clicked()
                && let Some(document) = &bench.document
            {
                let path = document.path().with_file_name("").join(&found.file);

                bench.asks.push(Ask::OpenThis(path));
            }
        });
    }
}
