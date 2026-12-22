use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use egui::{
    Align, Align2, ComboBox, FontId, Layout, Modifiers, Rect, Response, ScrollArea, Sense, Slider,
    StrokeKind, TextStyle, TextWrapMode, Ui, WidgetText, emath::GuiRounding as _, pos2, vec2,
};
use laurus_git::Kind as Changed;
use laurus_runtime::Gpu;

use crate::{
    bench::{Ask, Bench},
    dragging::{Does, Load, Mark, Refused, Would, below_the_rows},
    files::{Found, Kind},
    filing::Moving,
    glyph::Icon,
    look::{self, Marked, ROW},
    panels::git,
    pictured::{Look, Pictured},
};

const FULL_FILTERS: f32 = 704.0;
const ROOM_FOR_A_SIZE: f32 = 864.0;
const SEARCH_WIDTH: f32 = 212.0;
const NARROWEST_SEARCH: f32 = 96.0;
const SEARCH_SHARE: f32 = 0.4;
const PATH_BESIDE_FILE: f32 = 400.0;
const SLIDER_WIDTH: f32 = 96.0;
const THE_TOP: &str = "the top of the project";
const THE_PROJECT: &str = "the project";
const PREFABS: &str = "scenes/";
const ALL_KINDS: &str = "All";
const OPENS_AFTER: f64 = 0.6;
const SMALLEST_TILE: f32 = 64.0;
const LARGEST_TILE: f32 = 160.0;
const FIRST_TILE: f32 = 80.0;
const STEP_OF_A_TILE: f32 = 4.0;
const SHARE_OF_AN_ICON: f32 = 0.67;
const LARGEST_ICON: u8 = 4;
pub const SHOWS_TILES: &str = "Show as tiles";
pub const SHOWS_ROWS: &str = "Show as a list";
pub const TILE_SIZE: &str = "Size of the tiles";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Tiles,
    Rows,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Item {
    Folder(String),
    File(Found),
}

impl Item {
    fn key(&self) -> String {
        match self {
            Self::Folder(name) => format!("{name}/"),
            Self::File(found) => found.file.clone(),
        }
    }

    fn name(&self) -> &str {
        let whole = match self {
            Self::Folder(name) => name,
            Self::File(found) => &found.file,
        };

        whole.rsplit('/').next().unwrap_or(whole)
    }

    const fn icon(&self) -> Icon {
        match self {
            Self::Folder(_) => Icon::Folder,
            Self::File(found) => found.kind.glyph(),
        }
    }
}

#[derive(Clone, Copy)]
enum Into<'a> {
    Folder(Option<&'a str>),
    BesideFile(&'a str),
}

type Checked = (Load, Option<String>, Result<Moving, Refused>);
type MadeOf = (u64, Option<Kind>, String, Option<String>);

pub struct Files {
    kind: Option<Kind>,
    sought: String,
    within: Option<String>,
    seen: Seen,
    wanted: f32,
    items: Vec<Item>,
    made_of: Option<MadeOf>,
    chosen: BTreeSet<String>,
    anchor: Option<String>,
    foremost: Option<String>,
    lingers: Option<(Option<String>, f64)>,
    checked: Option<Checked>,
    pictured: Pictured,
    paths: BTreeMap<String, Option<PathBuf>>,
    #[cfg(test)]
    pub drawn_as: BTreeMap<String, Look>,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            kind: None,
            sought: String::new(),
            within: None,
            seen: Seen::Tiles,
            wanted: FIRST_TILE,
            items: Vec::new(),
            made_of: None,
            chosen: BTreeSet::new(),
            anchor: None,
            foremost: None,
            lingers: None,
            checked: None,
            pictured: Pictured::default(),
            paths: BTreeMap::new(),
            #[cfg(test)]
            drawn_as: BTreeMap::new(),
        }
    }
}

fn folder_of(file: &str) -> Option<&str> {
    file.rsplit_once('/').map(|(folder, _)| folder)
}

fn by_name(item: &Item) -> (bool, String, String) {
    (
        matches!(item, Item::File(_)),
        item.name().to_lowercase(),
        item.key(),
    )
}

fn items_of<'a>(
    found: impl Iterator<Item = &'a Found>,
    within: Option<&str>,
    sought: &str,
) -> Vec<Item> {
    let mut items: Vec<Item> = if sought.is_empty() {
        let prefix = within
            .map(|folder| format!("{folder}/"))
            .unwrap_or_default();
        let mut folders = BTreeSet::new();
        let mut files = Vec::new();

        for found in found {
            let Some(rest) = found.file.strip_prefix(&prefix) else {
                continue;
            };

            match rest.split_once('/') {
                Some((folder, _)) => {
                    folders.insert(format!("{prefix}{folder}"));
                }

                None => files.push(Item::File(found.clone())),
            }
        }

        folders.into_iter().map(Item::Folder).chain(files).collect()
    } else {
        found
            .filter(|found| found.file.to_lowercase().contains(sought))
            .cloned()
            .map(Item::File)
            .collect()
    };

    items.sort_by_cached_key(by_name);
    items
}

fn holds_any<'a>(mut found: impl Iterator<Item = &'a Found>, folder: &str) -> bool {
    let prefix = format!("{folder}/");

    found.any(|found| found.file.starts_with(&prefix))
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

fn the_top(bench: &Bench) -> String {
    let named = |path: &std::path::Path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
    };

    bench
        .project
        .as_ref()
        .and_then(|project| named(&project.folder))
        .or_else(|| {
            bench
                .document
                .as_ref()
                .and_then(|document| named(document.path().parent()?))
        })
        .unwrap_or_else(|| "Files".to_owned())
}

pub fn tile_across(width: f32, wanted: f32) -> (usize, f32) {
    let room = width.max(SMALLEST_TILE);
    let columns = ((room + look::GAP) / (wanted + look::GAP)).floor().max(1.0);

    let across = ((room + look::GAP) / columns - look::GAP) / STEP_OF_A_TILE;

    (columns as usize, across.floor().max(1.0) * STEP_OF_A_TILE)
}

fn centred_name(ui: &Ui, rect: Rect, text: &str, colour: egui::Color32) {
    let galley = WidgetText::from(text).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        rect.width().max(0.0),
        TextStyle::Body,
    );
    let start = Align2::CENTER_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;

    ui.painter_at(rect).galley(start, galley, colour);
}

impl Files {
    #[cfg(test)]
    pub fn chosen(&self) -> Vec<&str> {
        self.chosen.iter().map(String::as_str).collect()
    }

    #[cfg(test)]
    pub const fn pictured(&mut self) -> &mut Pictured {
        &mut self.pictured
    }

    pub fn lent(&mut self, gpu: &Gpu, library: &Path) {
        self.pictured.lent(gpu, library);
    }

    pub fn is_picturing(&self) -> bool {
        self.pictured.is_waiting()
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) -> Option<Found> {
        let mut to_place = None;

        self.pictured.hears(ui.ctx());

        #[cfg(test)]
        self.drawn_as.clear();

        ui.spacing_mut().item_spacing.y = 0.0;

        self.choices(ui, bench);

        let mut lingers = self.path_and_search(ui, bench);

        look::rule(ui);

        let sought = self.sought.to_lowercase();
        let found = || {
            bench
                .files
                .all()
                .filter(|found| self.kind.is_none_or(|kind| found.kind == kind))
        };

        while let Some(folder) = self.within.clone()
            && !holds_any(found(), &folder)
        {
            self.within = folder_of(&folder).map(str::to_owned);
        }

        let made_of = (
            bench.files.revision(),
            self.kind,
            sought.clone(),
            self.within.clone(),
        );

        if self.made_of.as_ref() != Some(&made_of) {
            self.items = items_of(found(), self.within.as_deref(), &sought);
            self.made_of = Some(made_of);
            self.paths.clear();

            let keys: BTreeSet<String> = self.items.iter().map(Item::key).collect();

            self.chosen.retain(|key| keys.contains(key));
        }

        if bench.dragging.load().is_none() {
            self.checked = None;
            self.lingers = None;
        }

        let within = self.within.clone();

        if self.items.is_empty() {
            look::quiet(
                ui,
                if sought.is_empty() {
                    "No files of this kind"
                } else {
                    "No matches"
                },
            );

            let rest = ui.allocate_response(ui.available_size(), Sense::click());

            self.takes(ui, bench, rest.rect, Into::Folder(within.as_deref()));

            return None;
        }

        let items = std::mem::take(&mut self.items);

        let shown = match self.seen {
            Seen::Tiles => {
                let (columns, across) =
                    tile_across(ui.available_width() - 2.0 * look::PAD, self.wanted);
                let rows = items.len().div_ceil(columns);

                ScrollArea::vertical().auto_shrink(false).show_rows(
                    ui,
                    across + look::GAP,
                    rows,
                    |ui, rows| {
                        for row in rows {
                            let (strip, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), across + look::GAP),
                                Sense::hover(),
                            );

                            for (column, item) in items
                                .iter()
                                .enumerate()
                                .skip(row * columns)
                                .take(columns)
                                .map(|(at, item)| (at % columns, item))
                            {
                                let left =
                                    strip.left() + look::PAD + column as f32 * (across + look::GAP);
                                let rect = Rect::from_min_size(
                                    egui::pos2(left, strip.top() + look::GAP),
                                    vec2(across, across),
                                );

                                let held = self.item(ui, rect, item, &items, bench, &mut to_place);

                                if held.is_some() {
                                    lingers = held;
                                }
                            }
                        }
                    },
                )
            }

            Seen::Rows => ScrollArea::vertical().auto_shrink(false).show_rows(
                ui,
                ROW,
                items.len(),
                |ui, rows| {
                    for item in &items[rows] {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());

                        let held = self.item(ui, rect, item, &items, bench, &mut to_place);

                        if held.is_some() {
                            lingers = held;
                        }
                    }
                },
            ),
        };

        if let Some(rest) = below_the_rows(&shown) {
            let room = ui.interact(rest, ui.make_persistent_id("room"), Sense::click());

            if room.clicked() {
                self.chosen.clear();
                self.anchor = None;
                self.foremost = None;
            }

            self.takes(ui, bench, rest, Into::Folder(within.as_deref()));
        }

        self.items = items;
        self.lingers_over(ui, lingers);

        to_place
    }

    fn choices(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let wide = ui.available_width();

        look::head(ui, |ui| {
            if wide >= FULL_FILTERS {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                look::choice(ui, &mut self.kind, None, ALL_KINDS);

                for kind in Kind::ALL {
                    look::choice(ui, &mut self.kind, Some(kind), kind.named());
                }
            } else {
                ComboBox::from_id_salt("kind")
                    .icon(look::chevron)
                    .selected_text(self.kind.map_or(ALL_KINDS, Kind::named))
                    .show_ui(ui, |ui| {
                        look::choice(ui, &mut self.kind, None, ALL_KINDS);

                        for kind in Kind::ALL {
                            look::choice(ui, &mut self.kind, Some(kind), kind.named());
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

                ui.add_space(look::SMALL);

                for (seen, icon, name) in [
                    (Seen::Rows, Icon::List, SHOWS_ROWS),
                    (Seen::Tiles, Icon::Grid, SHOWS_TILES),
                ] {
                    if look::icon_toggle(ui, icon, name, self.seen == seen)
                        .on_hover_text(name)
                        .clicked()
                    {
                        self.seen = seen;
                    }
                }

                if self.seen == Seen::Tiles && wide >= ROOM_FOR_A_SIZE {
                    ui.add_space(look::SMALL);
                    ui.spacing_mut().slider_width = SLIDER_WIDTH;

                    let size = look::slider(
                        ui,
                        Slider::new(&mut self.wanted, SMALLEST_TILE..=LARGEST_TILE)
                            .step_by(f64::from(STEP_OF_A_TILE))
                            .show_value(false),
                    )
                    .on_hover_text(TILE_SIZE);

                    look::named_as(ui, &size, egui::Role::Slider, TILE_SIZE);
                }
            });
        });
    }

    fn path_and_search(&mut self, ui: &mut Ui, bench: &mut Bench) -> Option<Option<String>> {
        let top = the_top(bench);
        let mut went = None;
        let mut lingers = None;

        look::head(ui, |ui| {
            let room = ui.available_width();
            let search = (room * SEARCH_SHARE).clamp(NARROWEST_SEARCH.min(room), SEARCH_WIDTH);

            let path_room = (room - search - look::GAP).max(0.0);

            let mut crumbs: Vec<(Option<String>, String)> = vec![(None, top)];
            let mut whole = String::new();

            for part in self.within.iter().flat_map(|folder| folder.split('/')) {
                if !whole.is_empty() {
                    whole.push('/');
                }

                whole.push_str(part);
                crumbs.push((Some(whole.clone()), part.to_owned()));
            }

            ui.allocate_ui_with_layout(
                vec2(path_room, look::CONTROL),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                    ui.spacing_mut().item_spacing.x = 0.0;

                    let widths: Vec<f32> = crumbs
                        .iter()
                        .enumerate()
                        .map(|(at, (_, said))| crumb_width(ui, said, at == 0))
                        .collect();
                    let mut first = 1;

                    while first + 1 < crumbs.len()
                        && widths[0] + widths[first..].iter().sum::<f32>() > path_room
                    {
                        first += 1;
                    }

                    let last = crumbs.len() - 1;
                    let shown = std::iter::once(0).chain(first..crumbs.len());

                    for at in shown {
                        if at > 0 {
                            let (gap, _) = ui.allocate_exact_size(
                                vec2(look::ICON, look::CONTROL),
                                Sense::hover(),
                            );

                            Icon::Closed.paint(ui.painter(), gap.center(), look::DIM);
                        }

                        let (folder, said) = &crumbs[at];
                        let leads = at == first && first > 1;

                        let said = if leads { "…" } else { said.as_str() };
                        let crumb = crumb(ui, said, at == 0, at == last);

                        if crumb.clicked() {
                            went = Some(folder.clone());
                        }

                        if bench.dragging.over(ui, crumb.rect).is_some() {
                            lingers = Some(folder.clone());
                        }

                        self.takes(ui, bench, crumb.rect, Into::Folder(folder.as_deref()));
                    }
                },
            );

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                look::search(ui, &mut self.sought, search);
            });
        });

        if let Some(folder) = went {
            self.opens(folder);
        }

        lingers
    }

    fn opens(&mut self, folder: Option<String>) {
        self.within = folder;
        self.sought.clear();
        self.chosen.clear();
        self.anchor = None;
        self.foremost = None;
    }

    fn lingers_over(&mut self, ui: &Ui, lingers: Option<Option<String>>) {
        let now = ui.input(|input| input.time);

        self.lingers = match (lingers, self.lingers.take()) {
            (Some(folder), _) if folder == self.within => None,

            (Some(folder), Some((was, since))) if folder == was => {
                if now - since >= OPENS_AFTER {
                    self.opens(folder);

                    None
                } else {
                    ui.ctx().request_repaint();

                    Some((folder, since))
                }
            }

            (Some(folder), _) => {
                ui.ctx().request_repaint();

                Some((folder, now))
            }

            (None, _) => None,
        };
    }

    fn chooses(&mut self, ui: &Ui, item: &Item, items: &[Item]) {
        let key = item.key();
        let modifiers = ui.input(|input| input.modifiers);
        let at = |key: &str| items.iter().position(|item| item.key() == key);

        match (modifiers, self.anchor.as_deref().and_then(at), at(&key)) {
            (Modifiers { shift: true, .. }, Some(from), Some(to)) => {
                let (from, to) = (from.min(to), from.max(to));

                if !modifiers.command {
                    self.chosen.clear();
                }

                self.chosen.extend(items[from..=to].iter().map(Item::key));
            }

            (Modifiers { command: true, .. }, ..) => {
                if !self.chosen.remove(&key) {
                    self.chosen.insert(key.clone());
                }

                self.anchor = Some(key.clone());
            }

            _ => {
                self.chosen = BTreeSet::from([key.clone()]);
                self.anchor = Some(key.clone());
            }
        }

        self.foremost = self.chosen.contains(&key).then_some(key);
    }

    fn item(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        item: &Item,
        items: &[Item],
        bench: &mut Bench,
        to_place: &mut Option<Found>,
    ) -> Option<Option<String>> {
        let key = item.key();
        let response = ui.interact(
            rect,
            ui.make_persistent_id(("file", &key)),
            Sense::click_and_drag(),
        );
        let marked = match (
            self.chosen.contains(&key),
            self.foremost.as_ref() == Some(&key),
        ) {
            (true, true) => Marked::Foremost,
            (true, false) => Marked::Chosen,
            (false, _) => Marked::Not,
        };
        let changed = match item {
            Item::File(found) => changed_in_git(bench, &found.file),
            Item::Folder(_) => None,
        };

        let seen_as = match (self.seen, item) {
            (Seen::Tiles, Item::File(found)) => self.look_of(ui, bench, found),
            _ => Look::Icon,
        };

        match self.seen {
            Seen::Tiles => {
                tile(
                    ui,
                    &response,
                    &Tile {
                        icon: item.icon(),
                        name: item.name(),
                        marked,
                        seen_as,
                    },
                );

                if let Some(kind) = changed {
                    let mark = Rect::from_min_size(
                        rect.right_top() + vec2(-look::ICON - look::SMALL, look::SMALL),
                        vec2(look::ICON, look::ICON),
                    );

                    git::letter(ui, mark, kind);
                }
            }

            Seen::Rows => self.row(ui, &response, item, marked, changed),
        }

        if response.clicked() {
            self.chooses(ui, item, items);
        }

        match item {
            Item::Folder(name) => {
                response.dnd_set_drag_payload(Load::Folder(name.clone()));

                let response = response.on_hover_text(format!(
                    "{name}/\nDouble-click to open it, drag into another folder to move it"
                ));
                let mut opens = response.double_clicked();

                response.context_menu(|ui| {
                    if ui.button((Icon::Folder.atom(), "Open")).clicked() {
                        opens = true;
                    }
                });

                if opens {
                    self.opens(Some(name.clone()));
                }

                let lingered = bench
                    .dragging
                    .over(ui, rect)
                    .is_some()
                    .then(|| Some(name.clone()));

                self.takes(ui, bench, rect, Into::Folder(Some(name)));

                lingered
            }

            Item::File(found) => {
                response.dnd_set_drag_payload(Load::File(found.clone()));

                let in_git = changed.map_or("", |kind| git::letter_of(kind).2);
                let does = match found.kind {
                    Kind::Font => "Drag onto the font of words to set it",

                    Kind::Script => {
                        "Double-click or drag into the viewport to place\n\
                         Right-click to open it in the Scripts pane"
                    }

                    _ => "Double-click or drag into the viewport to place",
                };
                let unshown = match seen_as {
                    Look::Unpictured(why) => format!("\nIts picture is not shown: {why}"),
                    Look::Icon | Look::Picture { .. } => String::new(),
                };
                let response =
                    response.on_hover_text(format!("{}\n{does}{unshown}\n{in_git}", found.file));

                if response.double_clicked() && found.kind.stands_in_a_scene() {
                    *to_place = Some(found.clone());
                }

                context_menu_of(&response, found, bench, to_place);
                self.takes(ui, bench, rect, Into::BesideFile(&found.file));

                None
            }
        }
    }

    fn look_of(&mut self, ui: &Ui, bench: &Bench, found: &Found) -> Look {
        if !matches!(found.kind, Kind::Picture | Kind::Model | Kind::Video) {
            return Look::Icon;
        }

        let path = self
            .paths
            .entry(found.file.clone())
            .or_insert_with(|| bench.files.path_of(found))
            .clone();
        let Some(path) = path else {
            return Look::Icon;
        };

        let seen_as = self
            .pictured
            .look(ui.input(|input| input.time), &path, found.kind);

        #[cfg(test)]
        self.drawn_as.insert(found.file.clone(), seen_as);

        seen_as
    }

    fn row(
        &self,
        ui: &Ui,
        response: &Response,
        item: &Item,
        marked: Marked,
        changed: Option<Changed>,
    ) {
        let rect = response.rect;
        let icon = rect.left_center() + vec2(look::PAD + look::ICON * 0.5, 0.0);

        let mut named = rect
            .with_min_x(icon.x + look::ICON * 0.5 + look::GAP)
            .with_max_x(rect.right() - look::PAD);

        look::band(ui, response, marked);
        item.icon().paint(ui.painter(), icon, look::QUIET);

        if let Some(kind) = changed {
            let mark = named.with_min_x(named.right() - look::ICON);

            git::letter(ui, mark, kind);
            named.max.x = mark.left() - look::GAP;
        }

        if let Item::File(found) = item
            && !self.sought.is_empty()
            && rect.width() >= PATH_BESIDE_FILE
            && let Some(folder) = folder_of(&found.file)
        {
            let mut path = named;

            named.max.x = rect.left() + (rect.width() * 0.65).min(SEARCH_WIDTH * 1.5);
            path.min.x = named.right() + look::SPACE;
            look::name(ui, path, folder, look::DIM);
        }

        look::name(ui, named, item.name(), look::TEXT);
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

            Load::Outside(files)
                if !files.is_empty() && files.iter().all(|file| Kind::of(file).is_none()) =>
            {
                Would::Not(Refused::OfNoKind)
            }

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

            Load::Entities(of) => bench.asks.push(Ask::MakeAPrefab { of, into }),
            Load::Pack { path, .. } => bench.adds_a_pack(&path),
            Load::Outside(files) => bench.brings_into_a_folder(files, into),
        }
    }
}

fn crumb_width(ui: &Ui, said: &str, is_the_top: bool) -> f32 {
    let words = ui
        .painter()
        .layout_no_wrap(
            said.to_owned(),
            FontId::new(look::BODY, look::medium()),
            look::TEXT,
        )
        .size()
        .x;
    let icon = if is_the_top {
        look::ICON + look::GAP
    } else {
        0.0
    };

    look::ICON + icon + words + 2.0 * look::SMALL
}

fn crumb(ui: &mut Ui, said: &str, is_the_top: bool, is_last: bool) -> Response {
    let wide = crumb_width(ui, said, is_the_top) - look::ICON;
    let room = ui.available_width().max(0.0);

    let (rect, response) =
        ui.allocate_exact_size(vec2(wide.min(room), look::CONTROL), Sense::click());
    let lifted = response.hovered() || response.is_pointer_button_down_on();
    let colour = if is_last || lifted {
        look::TEXT
    } else {
        look::QUIET
    };
    let mut words = rect.shrink2(vec2(look::SMALL, 0.0));

    if lifted {
        ui.painter().rect_filled(rect, look::ROUND, look::RAISED);
    }

    if is_the_top {
        let at = words.left_center() + vec2(look::ICON * 0.5, 0.0);

        Icon::Folder.paint(ui.painter(), at, look::QUIET);
        words.min.x += look::ICON + look::GAP;
    }

    let response = if look::named_in(ui, words, said, colour, look::medium()) {
        response.on_hover_text(said)
    } else {
        response
    };

    look::ring(ui, &response, rect);
    look::named(ui, &response, said);

    response
}

fn fitted(ui: &Ui, room: Rect, texture: egui::TextureId, size: egui::Vec2) {
    let times = (room.width() / size.x).min(room.height() / size.y);

    let rect =
        Rect::from_center_size(room.center(), size * times).round_to_pixels(ui.pixels_per_point());

    ui.painter().image(
        texture,
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        egui::Color32::WHITE,
    );
}

pub struct Tile<'a> {
    pub icon: Icon,
    pub name: &'a str,
    pub marked: Marked,
    pub seen_as: Look,
}

pub fn tile(ui: &Ui, response: &Response, tile: &Tile<'_>) {
    let Tile {
        icon,
        name,
        marked,
        seen_as,
    } = *tile;
    let rect = response.rect;
    let lifted = response.hovered() || response.is_pointer_button_down_on();

    let fill = match (marked != Marked::Not, lifted) {
        (true, true) => look::HOVERED.lerp_to_gamma(look::CHOSEN, 0.5),
        (true, false) => look::CHOSEN,
        (false, true) => look::RAISED,
        (false, false) => egui::Color32::TRANSPARENT,
    };
    let named = Rect::from_min_max(
        egui::pos2(rect.left() + look::SMALL, rect.bottom() - ROW - look::SMALL),
        egui::pos2(rect.right() - look::SMALL, rect.bottom() - look::SMALL),
    );

    let picture = Rect::from_min_max(
        rect.left_top() + vec2(look::SMALL, look::SMALL),
        egui::pos2(rect.right() - look::SMALL, named.top()),
    );
    let times = (picture.width().min(picture.height()) * SHARE_OF_AN_ICON / look::ICON)
        .floor()
        .clamp(1.0, f32::from(LARGEST_ICON)) as u8;
    let (tone, words) = match (marked, lifted) {
        (Marked::Not, false) => (look::QUIET, look::TEXT),
        _ => (look::TEXT, look::BRIGHT),
    };

    ui.painter().rect_filled(rect, look::ROUND, fill);

    if marked == Marked::Foremost {
        ui.painter().rect_stroke(
            rect,
            look::ROUND,
            look::hairline(ui.ctx(), look::ACCENT),
            StrokeKind::Inside,
        );
    }

    ui.painter().rect_filled(picture, look::ROUND, look::INPUT);

    match seen_as {
        Look::Picture { texture, size } => fitted(ui, picture.shrink(look::SMALL), texture, size),

        Look::Icon | Look::Unpictured(_) => {
            icon.paint_times(ui.painter(), picture.center(), tone, times);
        }
    }

    centred_name(ui, named, name, words);

    look::ring(ui, response, rect);
}

fn context_menu_of(
    response: &Response,
    found: &Found,
    bench: &mut Bench,
    to_place: &mut Option<Found>,
) {
    response.context_menu(|ui| {
        if found.kind.stands_in_a_scene() && ui.button((Icon::Place.atom(), "Place")).clicked() {
            *to_place = Some(found.clone());
        }

        if found.kind == Kind::Scene
            && ui.button((Icon::Scene.atom(), "Open")).clicked()
            && let Some(document) = &bench.document
        {
            let path = document.path().with_file_name("").join(&found.file);

            bench.asks.push(Ask::OpenThis(path));
        }

        if found.kind == Kind::Script && ui.button((Icon::Script.atom(), "Open")).clicked() {
            bench.asks.push(Ask::OpenScript(found.file.clone()));
        }
    });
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

#[cfg(test)]
mod tests {
    use super::{Item, STEP_OF_A_TILE, items_of, tile_across};
    use crate::files::{Found, Kind};

    fn found(file: &str) -> Found {
        Found {
            kind: Kind::Model,
            file: file.to_owned(),
        }
    }

    #[test]
    fn a_folder_shows_its_folders_first_and_then_its_files_by_name() {
        let all = ["b/x.glb", "Zed.glb", "a/y.glb", "a/c/z.glb", "apple.glb"].map(found);

        let top = items_of(all.iter(), None, "");
        let inside = items_of(all.iter(), Some("a"), "");
        let sought = items_of(all.iter(), Some("a"), "z");

        assert_eq!(
            top,
            [
                Item::Folder("a".to_owned()),
                Item::Folder("b".to_owned()),
                Item::File(found("apple.glb")),
                Item::File(found("Zed.glb")),
            ]
        );
        assert_eq!(
            inside,
            [Item::Folder("a/c".to_owned()), Item::File(found("a/y.glb")),]
        );
        assert_eq!(
            sought,
            [Item::File(found("a/c/z.glb")), Item::File(found("Zed.glb"))]
        );
    }

    #[test]
    fn tiles_fill_the_width_in_whole_steps_and_never_overflow_it() {
        for width in [40.0, 64.0, 200.0, 333.3, 777.0, 1600.0] {
            for wanted in [64.0, 96.0, 160.0] {
                let (columns, across) = tile_across(width, wanted);

                let used = columns as f32 * across + (columns - 1) as f32 * crate::look::GAP;

                assert!(columns >= 1);
                assert_eq!(across % STEP_OF_A_TILE, 0.0, "{width} {wanted}");
                assert!(used <= width.max(64.0) + 1e-3, "{width} {wanted}");
            }
        }
    }
}
