use egui::{Align, ComboBox, Layout, Rect, ScrollArea, Sense, Ui, vec2};
use laurus_git::Kind as Changed;

use crate::{
    bench::{Ask, Bench},
    dragging::{Does, Load, Mark, Refused, Would, below_the_rows},
    files::{Found, Kind},
    filing::Moving,
    glyph::Icon,
    look::{self, Marked, ROW},
    panels::git,
};

const FULL_FILTERS: f32 = 550.0;
const SEARCH_WIDTH: f32 = 212.0;
const FILTERS_BESIDE_SEARCH: f32 = 240.0;
const PATH_BESIDE_FILE: f32 = 400.0;
const THE_TOP: &str = "the top of the project";
const THE_PROJECT: &str = "the project";
const PREFABS: &str = "scenes/";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    Folder { name: String, depth: usize },
    File { found: Found, depth: usize },
}

#[derive(Clone, Copy)]
enum Into<'a> {
    Folder(Option<&'a str>),
    BesideFile(&'a str),
}

type Checked = (Load, Option<String>, Result<Moving, Refused>);

pub struct Files {
    kind: Kind,
    sought: String,
    lines: Vec<Line>,
    made_of: Option<(u64, Kind, String)>,
    checked: Option<Checked>,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            kind: Kind::Model,
            sought: String::new(),
            lines: Vec::new(),
            made_of: None,
            checked: None,
        }
    }
}

fn folder_of(file: &str) -> Option<&str> {
    file.rsplit_once('/').map(|(folder, _)| folder)
}

fn lines_of(found: Vec<Found>, sought: &str) -> Vec<Line> {
    if !sought.is_empty() {
        return found
            .into_iter()
            .map(|found| Line::File { found, depth: 0 })
            .collect();
    }

    let mut found = found;

    found.sort_by(|one, other| {
        let key = |found: &Found| {
            let mut parts: Vec<(u8, String)> = found
                .file
                .split('/')
                .map(|part| (0, part.to_owned()))
                .collect();

            if let Some(last) = parts.last_mut() {
                last.0 = 1;
            }

            parts
        };

        key(one).cmp(&key(other))
    });

    let mut lines = Vec::new();
    let mut open: Vec<&str> = Vec::new();

    for found in &found {
        let folders: Vec<&str> = folder_of(&found.file)
            .map(|folder| folder.split('/').collect())
            .unwrap_or_default();
        let shared = open
            .iter()
            .zip(&folders)
            .take_while(|(one, other)| one == other)
            .count();

        open.truncate(shared);

        for (depth, folder) in folders.iter().enumerate().skip(shared) {
            open.push(folder);
            lines.push(Line::Folder {
                name: folders[..=depth].join("/"),
                depth,
            });
        }

        lines.push(Line::File {
            found: found.clone(),
            depth: folders.len(),
        });
    }

    lines
}

fn folder_beside(bench: &Bench, file: &str) -> Option<String> {
    let Ok(shelves) = bench.shelves() else {
        return folder_of(file).map(str::to_owned);
    };
    let path = shelves.path_of(file)?;
    let folder = path.parent()?;

    (folder != shelves.project).then(|| shelves.name_in_the_project(folder))
}

fn shown_as(into: Option<&str>, otherwise: &str) -> String {
    into.map_or_else(|| otherwise.to_owned(), |folder| format!("{folder}/"))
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
        let made_of = (bench.files.revision(), self.kind, sought.clone());

        if self.made_of.as_ref() != Some(&made_of) {
            let found = bench
                .files
                .of(self.kind)
                .filter(|found| sought.is_empty() || found.file.to_lowercase().contains(&sought))
                .cloned()
                .collect::<Vec<_>>();

            self.lines = lines_of(found, &sought);
            self.made_of = Some(made_of);
        }

        if bench.dragging.load().is_none() {
            self.checked = None;
        }

        if self.lines.is_empty() {
            look::quiet(
                ui,
                if sought.is_empty() {
                    "No files of this kind"
                } else {
                    "No matches"
                },
            );

            let rest = ui.allocate_response(ui.available_size(), Sense::hover());

            self.takes(ui, bench, rest.rect, Into::Folder(None));

            return None;
        }

        let lines = std::mem::take(&mut self.lines);

        let shown = ScrollArea::vertical().auto_shrink(false).show_rows(
            ui,
            ROW,
            lines.len(),
            |ui, rows| {
                for line in &lines[rows] {
                    match line {
                        Line::Folder { name, depth } => self.folder(ui, name, *depth, bench),

                        Line::File { found, depth } => {
                            self.row(ui, (found, *depth), bench, &mut to_place);
                        }
                    }
                }
            },
        );

        if let Some(rest) = below_the_rows(&shown) {
            self.takes(ui, bench, rest, Into::Folder(None));
        }

        self.lines = lines;

        to_place
    }

    fn would(&mut self, bench: &Bench, load: &Load, into: Option<&str>) -> Would {
        match load {
            Load::File(Found { file: name, .. }) | Load::Folder(name) => {
                let into = into.map(str::to_owned);
                let is_checked = self
                    .checked
                    .as_ref()
                    .is_some_and(|(was, at, _)| was == load && *at == into);

                if !is_checked {
                    let moving = bench.would_move(name, into.as_deref());

                    self.checked = Some((load.clone(), into.clone(), moving));
                }

                match self.checked.as_ref().map(|(.., moving)| moving) {
                    Some(Ok(_)) => Would::Do(Does::MovesInto(shown_as(into.as_deref(), THE_TOP))),
                    Some(Err(refused)) => Would::Not(refused.clone()),
                    None => Would::Not(Refused::NoScene),
                }
            }

            Load::Entities(ids) => match bench.would_make_a_prefab(ids, into) {
                Ok(_) => Would::Do(Does::MakesAPrefabIn(shown_as(into, PREFABS))),
                Err(refused) => Would::Not(refused),
            },

            Load::Pack { name, .. } => match (&bench.project, &bench.document) {
                (None, _) => Would::Not(Refused::NoProject),
                (_, None) => Would::Not(Refused::NoScene),

                (Some(_), Some(document)) if document.packs().contains(name) => {
                    Would::Not(Refused::IsUsed(name.clone()))
                }

                (Some(_), Some(_)) => Would::Do(Does::AddsThePack(name.clone())),
            },

            Load::Outside(_) => match bench.shelves().and_then(|shelves| shelves.folder(into)) {
                Ok(_) => Would::Do(Does::CopiesInto(shown_as(into, THE_PROJECT))),
                Err(refused) => Would::Not(refused),
            },
        }
    }

    fn takes(&mut self, ui: &Ui, bench: &mut Bench, rect: Rect, into: Into<'_>) {
        let Some(load) = bench.dragging.over(ui, rect).cloned() else {
            return;
        };
        let into = match into {
            Into::Folder(folder) => folder.map(str::to_owned),
            Into::BesideFile(file) => folder_beside(bench, file),
        };

        let would = self.would(bench, &load, into.as_deref());

        let Some(load) = bench.dragging.aims(ui, Mark::Around(rect), would) else {
            return;
        };

        match load {
            Load::File(_) | Load::Folder(_) => {
                if let Some((.., Ok(moving))) = self.checked.take() {
                    bench.moves(&moving);
                }
            }

            Load::Entities(ids) => bench.makes_a_prefab(&ids, into.as_deref()),
            Load::Pack { path, .. } => bench.adds_a_pack(&path),
            Load::Outside(files) => bench.brings_into_a_folder(files, into),
        }
    }

    fn folder(&mut self, ui: &mut Ui, name: &str, depth: usize, bench: &mut Bench) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        let starts = rect.left() + look::PAD + depth as f32 * look::INDENT;

        let icon = rect.left_center() + vec2(starts - rect.left() + look::ICON * 0.5, 0.0);
        let named = rect
            .with_min_x(icon.x + look::ICON * 0.5 + look::GAP)
            .with_max_x(rect.right() - look::PAD);
        let last = name.rsplit('/').next().unwrap_or(name);

        look::band(ui, &response, Marked::Not);
        Icon::Folder.paint(ui.painter(), icon, look::QUIET);
        look::name(ui, named, &format!("{last}/"), look::TEXT);

        response.dnd_set_drag_payload(Load::Folder(name.to_owned()));
        response.on_hover_text(format!("{name}/\nDrag into another folder to move it"));

        self.takes(ui, bench, rect, Into::Folder(Some(name)));
    }

    fn row(
        &mut self,
        ui: &mut Ui,
        (found, depth): (&Found, usize),
        bench: &mut Bench,
        to_place: &mut Option<Found>,
    ) {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        let (folder, name) = found.file.rsplit_once('/').unwrap_or(("", &found.file));
        let is_flat = !self.sought.is_empty();

        look::band(ui, &response, Marked::Not);

        let indent = if is_flat {
            0.0
        } else {
            depth as f32 * look::INDENT
        };
        let icon = rect.left_center() + vec2(look::PAD + indent + look::ICON * 0.5, 0.0);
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

        if is_flat && rect.width() >= PATH_BESIDE_FILE {
            let mut path = file;

            file.max.x = rect.left() + (rect.width() * 0.65).min(SEARCH_WIDTH * 1.5);
            path.min.x = file.right() + look::SPACE;
            look::name(ui, path, folder, look::DIM);
        }

        look::name(ui, file, name, look::TEXT);

        response.dnd_set_drag_payload(Load::File(found.clone()));

        let in_git = changed.map_or("", |kind| git::letter_of(kind).2);
        let opens = if found.kind == Kind::Script {
            "\nRight-click to open it in the Scripts pane"
        } else {
            ""
        };
        let response = response.on_hover_text(format!(
            "{}\nDouble-click or drag into the viewport to place{opens}\n{in_git}",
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

            if found.kind == Kind::Script && ui.button("Open").clicked() {
                bench.asks.push(Ask::OpenScript(found.file.clone()));
            }
        });

        self.takes(ui, bench, rect, Into::BesideFile(&found.file));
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
