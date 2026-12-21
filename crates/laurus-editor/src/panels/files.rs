use egui::{Align, ComboBox, Layout, ScrollArea, Sense, Ui, vec2};
use laurus_git::Kind as Changed;

use crate::{
    bench::{Ask, Bench},
    files::{Found, Kind},
    glyph::Icon,
    look::{self, Marked, ROW},
    panels::git,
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

        ui.spacing_mut().item_spacing.y = 0.0;

        look::head(ui, |ui| {
            let name = self.kind.named();

            if ui.available_width() >= FULL_FILTERS {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                for kind in Kind::ALL {
                    look::choice(ui, &mut self.kind, kind, kind.named());
                }
            } else {
                ComboBox::from_id_salt("kind")
                    .icon(look::chevron)
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        for kind in Kind::ALL {
                            look::choice(ui, &mut self.kind, kind, kind.named());
                        }
                    });
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if look::icon_button(ui, Icon::Refresh, "Look for files again")
                    .on_hover_text("Look for files again")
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
            look::head(ui, |ui| {
                look::search(ui, &mut self.sought, ui.available_width());
            });
        }

        look::rule(ui);

        let sought = self.sought.to_lowercase();
        let found = bench
            .files
            .of(self.kind)
            .filter(|found| sought.is_empty() || found.file.to_lowercase().contains(&sought))
            .cloned()
            .collect::<Vec<_>>();

        if found.is_empty() {
            look::quiet(
                ui,
                if sought.is_empty() {
                    "No files of this kind"
                } else {
                    "No matches"
                },
            );

            return None;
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

        look::band(ui, &response, Marked::Not);

        let icon = rect.left_center() + vec2(look::PAD + look::ICON * 0.5, 0.0);
        let mut file = rect.with_max_x(rect.right() - look::PAD);
        let changed = changed_in_git(bench, &found.file);

        if let Some(kind) = changed {
            let mark = rect
                .with_min_x(file.right() - look::ICON)
                .with_max_x(file.right());

            git::letter(ui, mark, kind);
            file.max.x = mark.left() - look::GAP;
        }

        found.kind.glyph().paint(ui.painter(), icon, look::QUIET);
        file.min.x = icon.x + look::ICON * 0.5 + look::GAP;

        if rect.width() >= PATH_BESIDE_FILE {
            let mut path = file;

            file.max.x = rect.left() + (rect.width() * 0.65).min(SEARCH_WIDTH * 1.5);
            path.min.x = file.right() + look::SPACE;
            look::name(ui, path, folder, look::DIM);
        }

        look::name(ui, file, name, look::TEXT);

        response.dnd_set_drag_payload(found.clone());

        let in_git = changed.map_or("", |kind| git::letter_of(kind).2);
        let response = response.on_hover_text(format!(
            "{}\nDouble-click or drag into the viewport to place\n{in_git}",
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

fn changed_in_git(bench: &Bench, file: &str) -> Option<Changed> {
    let beside = bench
        .document
        .as_ref()
        .map(|document| document.path().with_file_name("").join(file));
    let in_the_project = bench
        .project
        .as_ref()
        .map(|project| project.folder.join(file));

    [beside, in_the_project]
        .into_iter()
        .flatten()
        .find_map(|path| bench.versions.kind_of(&path))
}
