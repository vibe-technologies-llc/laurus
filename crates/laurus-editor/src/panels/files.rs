use egui::{Align, ComboBox, Layout, ScrollArea, Sense, Ui, vec2};

use crate::{
    bench::{Ask, Bench},
    files::{Found, Kind},
    glyph::Icon,
    look::{self, ROW},
};

const FULL_FILTERS: f32 = 550.0;
const SEARCH_WIDTH: f32 = 212.0;
const FILTERS_BESIDE_SEARCH: f32 = 240.0;
const PATH_BESIDE_FILE: f32 = 400.0;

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

        let slim = ui.available_width() < FILTERS_BESIDE_SEARCH;

        ui.horizontal(|ui| {
            let name = self.kind.named();
            let filters = |ui: &mut Ui| {
                for kind in Kind::ALL {
                    ui.selectable_value(&mut self.kind, kind, kind.named());
                }
            };

            if ui.available_width() >= FULL_FILTERS {
                ui.scope(filters);
            } else {
                ComboBox::from_id_salt("kind")
                    .selected_text(name)
                    .show_ui(ui, filters);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(Icon::Refresh.atom())
                    .on_hover_text("Refresh files")
                    .clicked()
                {
                    bench.files.look_again();
                }

                if !slim {
                    look::search(ui, &mut self.sought, ui.available_width().min(SEARCH_WIDTH));
                }
            });
        });

        if slim {
            look::search(ui, &mut self.sought, ui.available_width());
        }

        ui.separator();

        let sought = self.sought.to_lowercase();
        let found = bench
            .files
            .of(self.kind)
            .filter(|found| sought.is_empty() || found.file.to_lowercase().contains(&sought))
            .cloned()
            .collect::<Vec<_>>();

        if found.is_empty() {
            if sought.is_empty() {
                look::empty(
                    ui,
                    "No files in this category",
                    "Add files beside the scene or in the sources folder",
                );
            } else {
                look::empty(ui, "No matching files", "Try another name or category");
            }

            return None;
        }

        ui.spacing_mut().item_spacing.y = look::TIGHT;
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

        look::row(ui, &response, false);

        let icon = rect.left_center() + vec2(look::INDENT, 0.0);
        let mut file = rect.shrink(look::SMALL);

        found.kind.glyph().paint(ui.painter(), icon, look::ACCENT);
        file.min.x = icon.x + look::INDENT;

        if rect.width() >= PATH_BESIDE_FILE {
            let mut path = file;

            file.max.x = rect.left() + (rect.width() * 0.65).min(SEARCH_WIDTH * 1.5);
            path.min.x = file.right() + look::SPACE;
            look::name(ui, path, folder, look::QUIET);
        }

        look::name(ui, file, name, look::TEXT);

        response.dnd_set_drag_payload(found.clone());

        let response = response.on_hover_text(format!(
            "{}\nDrag into the viewport or double-click to place",
            found.file
        ));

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
