use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

mod folders;
mod tile;

use egui::{
    Align, Button, Color32, ComboBox, FontId, Layout, Modifiers, Rect, Response, Role, ScrollArea,
    Sense, Slider, Ui, UiBuilder, Vec2, vec2,
};
use folders::{Did, Folders};
use laurus_asset::Field;
use laurus_git::{Kind as Changed, Lock};
use laurus_runtime::Gpu;
use laurus_scene::EVERY_SLOT;
pub use tile::{Tile, across as tile_across, shows_a_picture, size as size_of_a_tile, tile};

use crate::{
    aloud::{self, End, Laid, Shown, Thing},
    bench::{Ask, Bench},
    dragging::{Does, Load, Mark, Refused, Would, below_the_rows},
    figuring::is_a_figure,
    files::{Found, Kind, OfTheGame},
    filing::Moving,
    glyph::Icon,
    hub::picture_of_a_scene,
    look::{self, Blank, Marked, ROW},
    making_files::Begun,
    one_for_another::REPLACES_IT,
    panels::{
        free::SETS_THE_SKY, git, inspector::material::OPENS_ITS_NODES, locks,
        nodes::MAKES_ONE_OF_NODES, spoken::what_voices_it_has,
    },
    pictured::{Look, Pictured},
};

const ROOM_FOR_ONE_HEAD: f32 = 520.0;
const ROOM_FOR_HOW_SEEN: f32 = 200.0;
const ROOM_FOR_A_SEARCH: f32 = 288.0;
const ROOM_FOR_A_SIZE: f32 = 760.0;
const ROOM_FOR_THE_FOLDERS: f32 = 560.0;
const FOLDERS: f32 = 208.0;
const SEARCH_WIDTH: f32 = 212.0;
const NARROWEST_SEARCH: f32 = 96.0;
const SEARCH_SHARE: f32 = 0.24;
const PATH_BESIDE_FILE: f32 = 400.0;
const SLIDER_WIDTH: f32 = 72.0;
const NAMED: &str = "Files here";
const MOVES_INTO: &str = "Move into";
const THE_TOP: &str = "the top of the project";
const THE_PROJECT: &str = "the project";
const PREFABS: &str = "scenes/";
const BRINGS_THEM_IN: &str = "Drop files anywhere on this pane to bring them into the project";
const ALL_KINDS: &str = "All kinds";
const OPENS_AFTER: f64 = 0.6;
const LOOKS_FOR_A_PICTURE_EVERY: f64 = 1.0;
const SMALLEST_TILE: f32 = 64.0;
const LARGEST_TILE: f32 = 192.0;
const FIRST_TILE: f32 = 104.0;
const STEP_OF_A_TILE: f32 = 4.0;
pub const SHOWS_TILES: &str = "Show as tiles";
pub const SHOWS_ROWS: &str = "Show as a list";
pub const TILE_SIZE: &str = "Size of the tiles";
pub const MAKES_A_MATERIAL: &str = "New material";
pub const MAKES_AN_EFFECT: &str = "New effect";
pub const MAKES_A_STORY: &str = "New story";
pub const SAYS_WHAT_IS_ASKED: &str = "As it is brought in…";
pub const MAKES_ONE_OF_IT: &str = "Make a material of it";
pub const MAKES_A_FIGURE_OF_IT: &str = "New figure of its parts";
pub const MAKES_ONE_AFTER_IT: &str = "Make one after it";
pub const IS_WORN_BY_THE_CHOSEN: &str = "Put it on what is selected";
pub const HOLDS_IT_WHOLE: &str = "Change it whole";
pub const OF_THE_GAME: &str = "the game's, read and never written";
pub const CHANGED_BY_THE_MOD: &str = "the game's, changed by this mod";
pub const DELETES_IT: &str = "Delete…";
pub const RENAMES_IT: &str = "Rename…";
pub const DOUBLES_IT: &str = "Duplicate";
pub const SHOWS_IT_IN_THE_FILES: &str = "Show in the desktop's files";
pub const STANDS_IN: &str = "the model has a clip of that name";
pub const SAYS_WHAT_NAMES_IT: &str = "What names it";
pub const KIND_SHOWN: &str = "Kind of file shown";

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
type Lingered = Option<Option<String>>;
type MadeOf = (u64, Option<Kind>, String, Option<String>);

struct PictureOf {
    path: PathBuf,
    is_there: bool,
    looked_at: f64,
}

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
    is_pressed: bool,
    checked: Option<Checked>,
    pictured: Pictured,
    paths: BTreeMap<String, Option<PictureOf>>,
    folders: Folders,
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
            is_pressed: false,
            checked: None,
            pictured: Pictured::default(),
            paths: BTreeMap::new(),
            folders: Folders::default(),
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

impl Files {
    #[cfg(test)]
    pub fn chosen(&self) -> Vec<&str> {
        self.chosen.iter().map(String::as_str).collect()
    }

    #[cfg(test)]
    pub fn holds_a_picture_of(&self, path: &Path) -> bool {
        self.pictured.holds(path)
    }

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
        #[cfg(test)]
        self.drawn_as.clear();

        ui.spacing_mut().item_spacing.y = 0.0;

        let mut lingers = self.heads(ui, bench);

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
            self.folders
                .are_of(bench.files.revision(), bench.files.all());

            let keys: BTreeSet<String> = self.items.iter().map(Item::key).collect();

            self.chosen.retain(|key| keys.contains(key));
        }

        if bench.dragging.load().is_none() {
            self.checked = None;
            self.lingers = None;
        }

        let room = ui.available_rect_before_wrap();

        if room.width() < ROOM_FOR_THE_FOLDERS {
            return self.inside(ui, bench, lingers);
        }

        let beside = room.with_max_x(room.left() + FOLDERS);
        let inside = room.with_min_x(beside.right() + look::GAP);

        let held = ui
            .scope_builder(UiBuilder::new().max_rect(beside), |ui| {
                self.beside(ui, bench)
            })
            .inner;

        if held.is_some() {
            lingers = held;
        }

        ui.scope_builder(UiBuilder::new().max_rect(inside), |ui| {
            self.inside(ui, bench, lingers)
        })
        .inner
    }

    fn beside(&mut self, ui: &mut Ui, bench: &mut Bench) -> Lingered {
        let mut folders = std::mem::take(&mut self.folders);
        let within = self.within.clone();
        let mut lingers = None;

        let did = folders.show(ui, &the_top(bench), within.as_deref(), |ui, row| {
            if bench.dragging.over(ui, row.rect).is_some() {
                lingers = Some(row.folder.map(str::to_owned));
            }

            self.takes(ui, bench, row.rect, Into::Folder(row.folder));
        });

        self.folders = folders;

        if let Did::Opened(folder) = did {
            self.opens(folder);
        }

        lingers
    }

    fn inside(&mut self, ui: &mut Ui, bench: &mut Bench, mut lingers: Lingered) -> Option<Found> {
        let within = self.within.clone();
        let mut to_place = None;

        if self.items.is_empty() {
            let room = ui.available_rect_before_wrap();
            let (title, line) = match (self.sought.is_empty(), self.kind) {
                (false, _) => ("No matches", "No file here has that in its name"),
                (true, Some(_)) => ("No files of this kind", BRINGS_THEM_IN),
                (true, None) => ("No files yet", BRINGS_THEM_IN),
            };

            look::blank(
                ui,
                Blank {
                    icon: Some(self.kind.map_or(Icon::Folder, Kind::glyph)),
                    title,
                    line,
                },
                |_| (),
            );

            self.takes(ui, bench, room, Into::Folder(within.as_deref()));

            return None;
        }

        let items = std::mem::take(&mut self.items);

        let shown = match self.seen {
            Seen::Tiles => {
                let (columns, across) =
                    tile_across(ui.available_width() - 2.0 * look::PAD, self.wanted);
                let rows = items.len().div_ceil(columns);
                let size = tile::size(across);
                let high = size.y + look::TIGHT;

                ScrollArea::vertical()
                    .auto_shrink(false)
                    .show_rows(ui, high, rows, |ui, rows| {
                        let laid = Laid {
                            first: Rect::from_min_size(
                                ui.max_rect().min + vec2(look::PAD, -(rows.start as f32) * high),
                                size,
                            ),
                            columns,
                            across: across + look::GAP,
                            down: high,
                        };

                        self.steps(ui, &items, (&laid, rows.start), bench, &mut to_place);

                        for row in rows {
                            let (strip, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), high),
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
                                let rect = Rect::from_min_size(egui::pos2(left, strip.top()), size);

                                let held = self.item(ui, rect, item, &items, bench, &mut to_place);

                                if held.is_some() {
                                    lingers = held;
                                }
                            }
                        }
                    })
            }

            Seen::Rows => ScrollArea::vertical().auto_shrink(false).show_rows(
                ui,
                ROW,
                items.len(),
                |ui, rows| {
                    let first = ui
                        .max_rect()
                        .translate(vec2(0.0, -(rows.start as f32) * ROW));
                    let laid = Laid {
                        first: first.with_max_y(first.top() + ROW),
                        columns: 1,
                        across: 0.0,
                        down: ROW,
                    };

                    self.steps(ui, &items, (&laid, rows.start), bench, &mut to_place);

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
            let room = ui.interact(rest, ui.make_persistent_id("room"), Sense::CLICK);

            if room.clicked() {
                self.chosen.clear();
                self.anchor = None;
                self.foremost = None;
            }

            room.context_menu(|ui| makes_in(ui, bench, within.as_deref()));
            self.takes(ui, bench, rest, Into::Folder(within.as_deref()));
        }

        self.items = items;
        self.lingers_over(ui, lingers);

        to_place
    }

    fn heads(&mut self, ui: &mut Ui, bench: &mut Bench) -> Lingered {
        let wide = ui.available_width();
        let mut lingers = None;

        if wide >= ROOM_FOR_ONE_HEAD {
            look::head(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    looks_again(ui, bench);
                    self.how_seen(ui, wide);
                    self.kinds(ui);

                    let search = (wide * SEARCH_SHARE).clamp(NARROWEST_SEARCH, SEARCH_WIDTH);

                    look::search(ui, &mut self.sought, search);
                    lingers = self.path(ui, bench);
                });
            });
        } else {
            look::head(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    looks_again(ui, bench);
                    lingers = self.path(ui, bench);
                });
            });

            let is_narrow = wide < ROOM_FOR_A_SEARCH;
            let has_room = wide >= ROOM_FOR_HOW_SEEN;

            look::head(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if has_room {
                        self.how_seen(ui, wide);
                    }

                    self.kinds(ui);

                    if !is_narrow {
                        let search = ui.available_width();

                        look::search(ui, &mut self.sought, search);
                    }
                });
            });

            if is_narrow {
                look::head(ui, |ui| {
                    let search = ui.available_width();

                    look::search(ui, &mut self.sought, search);
                });
            }
        }

        lingers
    }

    fn how_seen(&mut self, ui: &mut Ui, wide: f32) {
        look::segments(ui, |ui| {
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
        });

        if self.seen == Seen::Tiles && wide >= ROOM_FOR_A_SIZE {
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
    }

    fn kinds(&mut self, ui: &mut Ui) {
        let said = self.kind.map_or(ALL_KINDS, Kind::named);
        let of_all_kinds = (Kind::ALL.len() + 1) as f32 * (look::ROW + look::SMALL);
        let room = ui.ctx().content_rect().height() - look::BAR - look::STATUS;

        let menu = ComboBox::from_id_salt("kind")
            .icon(look::chevron)
            .width(0.0)
            .height(of_all_kinds.min(room))
            .selected_text(said)
            .show_ui(ui, |ui| {
                look::choice(ui, &mut self.kind, None, ALL_KINDS);

                for kind in Kind::ALL {
                    look::choice(
                        ui,
                        &mut self.kind,
                        Some(kind),
                        (kind.glyph().atom(), kind.named()),
                    );
                }
            });

        look::named_as(ui, &menu.response, egui::Role::ComboBox, KIND_SHOWN);
    }

    fn path(&mut self, ui: &mut Ui, bench: &mut Bench) -> Lingered {
        let mut went = None;
        let mut lingers = None;
        let mut crumbs: Vec<(Option<String>, String)> = vec![(None, the_top(bench))];
        let mut whole = String::new();

        for part in self.within.iter().flat_map(|folder| folder.split('/')) {
            if !whole.is_empty() {
                whole.push('/');
            }

            whole.push_str(part);
            crumbs.push((Some(whole.clone()), part.to_owned()));
        }

        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            let room = ui.available_width();
            let widths: Vec<f32> = crumbs
                .iter()
                .enumerate()
                .map(|(at, (_, said))| crumb_width(ui, said, at == 0))
                .collect();
            let last = crumbs.len() - 1;
            let mut first = 1;

            while first < last && widths[0] + widths[first..].iter().sum::<f32>() > room {
                first += 1;
            }

            let is_bare = last > 0 && widths[0] + widths[last] > room;

            for at in std::iter::once(0).chain(first..crumbs.len()) {
                if at > 0 {
                    let (gap, _) =
                        ui.allocate_exact_size(vec2(look::ICON, look::CONTROL), Sense::hover());

                    Icon::Closed.paint(ui.painter(), gap.center(), look::DIM);
                }

                let (folder, said) = &crumbs[at];
                let leads = at == first && first > 1 && at < last;

                let crumb = crumb(
                    ui,
                    &Crumb {
                        said: if leads { "…" } else { said },
                        is_the_top: at == 0,
                        is_last: at == last,
                        is_bare: at == 0 && is_bare,
                    },
                );

                if crumb.clicked() {
                    went = Some(folder.clone());
                }

                if bench.dragging.over(ui, crumb.rect).is_some() {
                    lingers = Some(folder.clone());
                }

                self.takes(ui, bench, crumb.rect, Into::Folder(folder.as_deref()));
            }
        });

        if let Some(folder) = went {
            self.opens(folder);
        }

        lingers
    }

    pub fn reveals(&mut self, file: &str) {
        self.kind = None;
        self.opens(folder_of(file).map(str::to_owned));
        self.chosen = BTreeSet::from([file.to_owned()]);
        self.anchor = Some(file.to_owned());
        self.foremost = Some(file.to_owned());
    }

    fn opens(&mut self, folder: Option<String>) {
        if let Some(folder) = &folder {
            self.folders.opens_down_to(folder);
        }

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

    fn steps(
        &mut self,
        ui: &Ui,
        items: &[Item],
        (laid, seen): (&Laid, usize),
        bench: &mut Bench,
        to_place: &mut Option<Found>,
    ) {
        let within = ui.clip_rect();
        let stop = aloud::stop(ui, within, "items", NAMED);
        let count = items.len();
        let now = self
            .foremost
            .as_ref()
            .and_then(|foremost| items.iter().position(|item| item.key() == *foremost));

        if std::mem::take(&mut self.is_pressed) {
            aloud::is_pressed_into(&stop);
        }

        aloud::ring(ui, &stop, within);

        if stop.has_focus() {
            bench.files_worked_in = self
                .foremost
                .as_deref()
                .map(|key| self.chosen_with(key))
                .unwrap_or_default();
        }

        let told = aloud::things(
            ui,
            &stop,
            now.as_ref(),
            aloud::about(count, now, seen * laid.columns).map(|at| Thing {
                of: at,
                shown: Shown::At(laid.at(at).intersect(within)),
                is: Role::Button,
                name: told_of(bench, &items[at]),
                is_chosen: self.chosen.contains(&items[at].key()),
            }),
        );

        aloud::stands_at(ui, &stop, now.map(|now| laid.at(now)));

        let pressed = aloud::pressed(ui, &stop);
        let is_adding = pressed.adds.are_any();

        let steps = if is_adding {
            pressed.adds
        } else {
            pressed.goes
        };
        let by = steps.right + steps.down * laid.columns as i32 + pressed.pages * laid.a_page(ui);
        let goes = match pressed.ends_at {
            Some(End::First) => aloud::after(count, Some(0), 0),
            Some(End::Last) => aloud::after(count, None, -1),
            None if by != 0 => aloud::after(count, now, by),
            None => None,
        };

        if let Some(to) = told.or(goes) {
            let held = if is_adding {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };

            self.chooses(held, &items[to], items);
            ui.scroll_to_rect(laid.at(to), None);
        }

        if pressed.goes_up
            && let Some(folder) = self.within.clone()
        {
            self.opens(folder_of(&folder).map(str::to_owned));

            return;
        }

        match now.map(|now| &items[now]).filter(|_| pressed.opens) {
            Some(Item::Folder(folder)) => self.opens(Some(folder.clone())),

            Some(Item::File(found)) if found.kind.goes_there_when_pressed() => {
                *to_place = Some(found.clone());
            }

            Some(Item::File(found)) if found.kind == Kind::Material => {
                bench.asks.push(Ask::OpenMaterial(found.file.clone()));
            }

            Some(Item::File(found)) if found.kind == Kind::Effect => {
                bench.asks.push(Ask::OpenNodes(found.file.clone()));
            }

            Some(Item::File(found)) if found.kind == Kind::Story => {
                bench.asks.push(Ask::OpenStory(found.file.clone()));
            }

            Some(Item::File(found)) if found.kind == Kind::Clip => {
                bench.asks.push(Ask::OpenClip(found.file.clone()));
            }

            Some(Item::File(found)) if found.kind == Kind::Values => {
                bench.asks.push(Ask::OpenShared(Some(found.file.clone())));
            }

            Some(Item::File(found)) if found.kind == Kind::Shader => {
                bench.asks.push(Ask::OpenScript(found.file.clone()));
            }

            _ => {}
        }
    }

    fn chooses(&mut self, modifiers: Modifiers, item: &Item, items: &[Item]) {
        let key = item.key();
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
            Sense::CLICK | Sense::DRAG,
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

        let lock = match item {
            Item::File(found) => lock_in_git(bench, &found.file),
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
                        is_dim: is_of_the_game_alone(bench, item),
                        icon: item.icon(),
                        name: item.name(),
                        marked,
                        seen_as,
                        fills: matches!(
                            item,
                            Item::File(found) if matches!(
                                found.kind,
                                Kind::Scene | Kind::Video | Kind::Sky
                            )
                        ),
                    },
                );

                if let Some(kind) = changed {
                    let mark = Rect::from_min_size(
                        rect.right_top() + vec2(-look::ICON - look::SMALL, look::SMALL),
                        vec2(look::ICON, look::ICON),
                    );

                    git::letter(ui, mark, kind);
                }

                if let Some(lock) = lock {
                    let mark = Rect::from_min_size(
                        rect.left_top() + Vec2::splat(look::SMALL),
                        Vec2::splat(look::ICON),
                    );

                    ui.painter().rect_filled(mark, look::NESTED, look::GLASS);
                    locks::mark(ui, mark, lock);
                }
            }

            Seen::Rows => {
                let tone = if is_of_the_game_alone(bench, item) {
                    look::DIM
                } else {
                    look::TEXT
                };

                self.row(ui, &response, (item, tone), marked, (changed, lock));
            }
        }

        self.is_pressed |= response.clicked() || response.drag_started();

        if response.clicked() {
            self.chooses(ui.input(|input| input.modifiers), item, items);
        }

        match item {
            Item::Folder(name) => {
                response.dnd_set_drag_payload(Load::Folder(name.clone()));

                let response = response.on_hover_ui(|ui| {
                    ui.label(format!(
                        "{name}/\nDouble-click to open it, drag into another folder to move it"
                    ));
                });
                let mut opens = response.double_clicked();

                response.context_menu(|ui| {
                    if ui.button((Icon::Folder.atom(), "Open")).clicked() {
                        opens = true;
                    }

                    makes_in(ui, bench, Some(name));

                    if !bench.files.is_a_folder_of_the_game_alone(name) {
                        self.moves_into(ui, bench, name);
                    }

                    shows_in_the_files(ui, bench, name);
                    self.goes_or_stays(ui, bench, &key);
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
                let unreadable = unreadable_said(bench, &found.file);

                if unreadable.is_some() {
                    let mark = Rect::from_min_size(
                        rect.right_bottom() - Vec2::splat(look::ICON + look::SMALL),
                        Vec2::splat(look::ICON),
                    );

                    ui.painter()
                        .circle_filled(mark.center(), look::ICON * 0.25, look::WRONG);
                }

                response.dnd_set_drag_payload(Load::File(found.clone()));

                let in_git = changed.map_or("", |kind| git::letter_of(kind).2);
                let locked = lock.map(locks::whose).unwrap_or_default();
                let does = match found.kind {
                    Kind::Font => "Drag onto the font of words to set it",
                    Kind::Sky => "Double-click or drag into the viewport to set it as the sky",
                    Kind::Material => "Click to change it, drag onto a model to have it worn",
                    Kind::Values => "Click to change what every material reads",
                    Kind::Story => "Double-click to open it in the Story pane",
                    Kind::Clip => "Double-click to open it in the Clips pane",

                    Kind::Effect => "Double-click to change it, drag into the viewport to place it",

                    Kind::Shader => {
                        "Double-click to open it, drag onto the code of a material to have it worked out by it"
                    }

                    Kind::Script => {
                        "Double-click or drag into the viewport to place\n\
                         Right-click to open it in the Scripts pane"
                    }

                    _ => "Double-click or drag into the viewport to place",
                };
                let response = response.on_hover_ui(|ui| {
                    let unshown = match seen_as {
                        Look::Unpictured(why) => format!("\nIts picture is not shown: {why}"),
                        Look::Icon | Look::Picture { .. } => String::new(),
                    };

                    let voices = bench
                        .files
                        .voices_of(&found.file)
                        .map(|voices| format!("\n{}", what_voices_it_has(voices)))
                        .unwrap_or_default();

                    let stands_in = stands_in_said(bench, &found.file)
                        .map(|said| format!("\n{said}"))
                        .unwrap_or_default();

                    let of_the_game = of_the_game_said(bench, &found.file)
                        .map(|said| format!("\n{said}"))
                        .unwrap_or_default();

                    let unreadable = unreadable
                        .as_ref()
                        .map(|said| format!("\n{said}"))
                        .unwrap_or_default();

                    ui.label(format!(
                        "{}{unreadable}{of_the_game}{voices}{stands_in}\n{does}{unshown}\n{in_git}\n{locked}",
                        found.file
                    ));
                });

                if response.double_clicked() && found.kind.goes_there_when_pressed() {
                    *to_place = Some(found.clone());
                }

                if response.double_clicked() && found.kind == Kind::Effect {
                    bench.asks.push(Ask::OpenNodes(found.file.clone()));
                }

                if response.double_clicked() && found.kind == Kind::Story {
                    bench.asks.push(Ask::OpenStory(found.file.clone()));
                }

                if response.double_clicked() && found.kind == Kind::Clip {
                    bench.asks.push(Ask::OpenClip(found.file.clone()));
                }

                if response.double_clicked() && found.kind == Kind::Shader {
                    bench.asks.push(Ask::OpenScript(found.file.clone()));
                }

                if found.kind == Kind::Values && response.clicked() {
                    bench.asks.push(Ask::OpenShared(Some(found.file.clone())));
                }

                if found.kind == Kind::Material {
                    let is_alone = !ui.input(|input| input.modifiers.any());

                    if response.double_clicked() {
                        bench.asks.push(Ask::OpenMaterial(found.file.clone()));
                    } else if response.clicked() && is_alone {
                        bench.opens_a_material(&found.file);
                    }
                }

                self.context_menu_of(&response, found, bench, to_place);
                self.takes(ui, bench, rect, Into::BesideFile(&found.file));

                None
            }
        }
    }

    fn moves_into(&self, ui: &mut Ui, bench: &mut Bench, name: &str) {
        if bench.shelves().is_err() {
            return;
        }

        let stands_in = folder_of(name);
        let mut into = None;

        look::icon_submenu(ui, Icon::Folder, MOVES_INTO, |ui| {
            look::long_menu(ui, |ui| {
                let folders = std::iter::once(None).chain(self.folders.named().map(Some));

                for folder in folders.filter(|folder| *folder != stands_in) {
                    let said = folder.map_or_else(|| the_top(bench), str::to_owned);

                    if ui.button(said).clicked() {
                        into = Some(folder.map(str::to_owned));
                    }
                }
            });
        });

        let Some(into) = into else {
            return;
        };

        match bench.would_move(name, into.as_deref()) {
            Ok(moving) => bench.moves(&moving),
            Err(refused) => tracing::warn!("{refused}"),
        }
    }

    fn chosen_with(&self, key: &str) -> Vec<String> {
        let whole = |key: &str| key.trim_end_matches('/').to_owned();

        if self.chosen.contains(key) {
            self.chosen.iter().map(|key| whole(key)).collect()
        } else {
            vec![whole(key)]
        }
    }

    fn goes_or_stays(&self, ui: &mut Ui, bench: &mut Bench, key: &str) {
        if bench.shelves().is_err() {
            return;
        }

        ui.separator();

        if ui
            .button((Icon::Search.atom(), SAYS_WHAT_NAMES_IT))
            .clicked()
        {
            bench.asks.push(Ask::WhoNames(self.chosen_with(key)));
        }

        let is_all_of_the_game = self.chosen_with(key).iter().all(|name| {
            bench.files.is_of_the_game(name).is_some()
                || (key.ends_with('/') && bench.files.is_a_folder_of_the_game_alone(name))
        });

        if is_all_of_the_game {
            return;
        }

        let deletes = Button::new((Icon::Delete.atom(), DELETES_IT)).shortcut_text("Del");

        if ui.add(deletes).clicked() {
            bench.asks.push(Ask::Delete(self.chosen_with(key)));
        }
    }

    fn context_menu_of(
        &self,
        response: &Response,
        found: &Found,
        bench: &mut Bench,
        to_place: &mut Option<Found>,
    ) {
        response.context_menu(|ui| {
            if found.kind.stands_in_a_scene() && ui.button((Icon::Place.atom(), "Place")).clicked()
            {
                *to_place = Some(found.clone());
            }

            if found.kind == Kind::Sky
                && ui
                    .button((Kind::Sky.glyph().atom(), SETS_THE_SKY))
                    .clicked()
            {
                *to_place = Some(found.clone());
            }

            if found.kind == Kind::Scene
                && ui.button((Icon::Scene.atom(), "Open")).clicked()
                && let Some(document) = &bench.document
            {
                let path = document.path().with_file_name("").join(&found.file);

                bench.asks.push(Ask::OpenThis(path));
            }

            if found.kind.is_written_here() && ui.button((Icon::Script.atom(), "Open")).clicked() {
                bench.asks.push(Ask::OpenScript(found.file.clone()));
            }

            asks_of(ui, bench, found);
            makes_from(ui, bench, found);
            replaces_in_the_scene(ui, bench, found);

            let is_of_the_game = bench.files.is_of_the_game(&found.file).is_some();

            if is_of_the_game
                && ui
                    .button((Icon::Copy.atom(), HOLDS_IT_WHOLE))
                    .on_hover_text("Copies all of it into the mod, over the game's own")
                    .clicked()
            {
                bench.asks.push(Ask::HoldWhole(found.file.clone()));
            }

            if found.kind != Kind::Clip && !is_of_the_game {
                self.moves_into(ui, bench, &found.file);
            }

            if let Some(file) = places_of(bench, &found.file)
                .find(|path| path.is_file())
                .and_then(|path| bench.versions.file_of(&path))
            {
                locks::of_a_file(ui, &bench.versions, &file, &mut bench.asks);
            }

            let doubles = Button::new((Icon::Duplicate.atom(), DOUBLES_IT)).shortcut_text("Ctrl+D");

            if bench.shelves().is_ok() && ui.add(doubles).clicked() {
                bench.asks.push(Ask::Duplicate(vec![found.file.clone()]));
            }

            shows_in_the_files(ui, bench, &found.file);
            self.goes_or_stays(ui, bench, &found.file);
        });
    }

    fn path_of_the_look(&mut self, now: f64, bench: &Bench, found: &Found) -> Option<PathBuf> {
        let sought = self
            .paths
            .entry(found.file.clone())
            .or_insert_with(|| {
                let path = bench.files.path_of(found)?;

                Some(match found.kind {
                    Kind::Scene => PictureOf {
                        path: picture_of_a_scene(&bench.folders.settings, &path),
                        is_there: false,
                        looked_at: f64::NEG_INFINITY,
                    },

                    _ => PictureOf {
                        path,
                        is_there: true,
                        looked_at: now,
                    },
                })
            })
            .as_mut()?;

        if !sought.is_there && now - sought.looked_at >= LOOKS_FOR_A_PICTURE_EVERY {
            sought.is_there = sought.path.is_file();
            sought.looked_at = now;
        }

        sought.is_there.then(|| sought.path.clone())
    }

    fn look_of(&mut self, ui: &Ui, bench: &Bench, found: &Found) -> Look {
        if !matches!(
            found.kind,
            Kind::Scene | Kind::Picture | Kind::Model | Kind::Video | Kind::Sky | Kind::Material
        ) {
            return Look::Icon;
        }

        let now = ui.input(|input| input.time);

        let Some(path) = self.path_of_the_look(now, bench, found) else {
            return Look::Icon;
        };

        let seen_as = match found.kind {
            Kind::Scene => self.pictured.look(now, &path, Kind::Picture),

            Kind::Material => {
                let worn = (found.file.as_str(), || bench.where_scripts_are());

                self.pictured.look_of_a_material(now, &path, worn)
            }

            kind => self.pictured.look(now, &path, kind),
        };

        #[cfg(test)]
        self.drawn_as.insert(found.file.clone(), seen_as);

        seen_as
    }

    fn row(
        &self,
        ui: &Ui,
        response: &Response,
        (item, tone): (&Item, Color32),
        marked: Marked,
        (changed, lock): (Option<Changed>, Option<&Lock>),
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

        if let Some(lock) = lock {
            let mark = named.with_min_x(named.right() - look::ICON);

            locks::mark(ui, mark, lock);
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

        look::name(ui, named, item.name(), tone);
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

fn makes_in(ui: &mut Ui, bench: &mut Bench, folder: Option<&str>) {
    let button = egui::Button::new((Icon::Ball.atom(), MAKES_A_MATERIAL));

    if ui
        .add_enabled(bench.shelves().is_ok(), button)
        .on_disabled_hover_text("Open a project to keep materials in")
        .clicked()
    {
        bench.makes_a_plain_material(folder);
    }

    let button = egui::Button::new((Icon::Hierarchy.atom(), MAKES_ONE_OF_NODES));

    if ui
        .add_enabled(bench.shelves().is_ok(), button)
        .on_disabled_hover_text("Open a project to keep materials in")
        .clicked()
    {
        bench.makes_a_material_of_nodes(folder);
    }

    let button = egui::Button::new((Icon::Fire.atom(), MAKES_AN_EFFECT));

    if ui
        .add_enabled(bench.shelves().is_ok(), button)
        .on_disabled_hover_text("Open a project to keep effects in")
        .clicked()
    {
        bench.makes_an_effect(folder);
    }

    let button = egui::Button::new((Icon::Talk.atom(), MAKES_A_STORY));

    if ui
        .add_enabled(bench.shelves().is_ok(), button)
        .on_disabled_hover_text("Open a project to keep stories in")
        .clicked()
    {
        bench.makes_a_story(folder);
    }

    for of in Begun::ALL {
        let button = egui::Button::new((glyph_of_the_new(of).atom(), of.menu()));

        if ui
            .add_enabled(bench.shelves().is_ok(), button)
            .on_disabled_hover_text("Open a project to keep files in")
            .clicked()
        {
            bench.asks.push(Ask::NewFile {
                of,
                within: folder.map(str::to_owned),
            });
        }
    }
}

const fn glyph_of_the_new(of: Begun) -> Icon {
    match of {
        Begun::Script => Icon::Script,
        Begun::Words => Icon::Font,
        Begun::Cast => Icon::Person,
    }
}

fn shows_in_the_files(ui: &mut Ui, bench: &mut Bench, file: &str) {
    if ui
        .button((Icon::Folder.atom(), SHOWS_IT_IN_THE_FILES))
        .clicked()
    {
        bench.asks.push(Ask::ShowInFiles(file.to_owned()));
    }
}

fn replaces_in_the_scene(ui: &mut Ui, bench: &mut Bench, found: &Found) {
    let may_be_named = bench.document.is_some()
        && !matches!(
            found.kind,
            Kind::Values | Kind::Data | Kind::Words | Kind::Clip
        );

    if may_be_named && ui.button((Icon::Folder.atom(), REPLACES_IT)).clicked() {
        bench.asks.push(Ask::ReplaceFile(Some(found.file.clone())));
        ui.close();
    }
}

fn asks_of(ui: &mut Ui, bench: &mut Bench, found: &Found) {
    let may_be_asked = Field::ALL
        .into_iter()
        .any(|field| field.suits(Path::new(&found.file)));

    if may_be_asked
        && ui
            .button((Icon::Adjust.atom(), SAYS_WHAT_IS_ASKED))
            .clicked()
    {
        bench.opens_what_is_asked_of(&found.file);
    }
}

fn makes_from(ui: &mut Ui, bench: &mut Bench, found: &Found) {
    if found.kind == Kind::Values && ui.button((Icon::Edit.atom(), "Open")).clicked() {
        bench.asks.push(Ask::OpenShared(Some(found.file.clone())));
    }

    if found.kind == Kind::Effect && ui.button((Icon::Edit.atom(), "Open")).clicked() {
        bench.asks.push(Ask::OpenNodes(found.file.clone()));
    }

    if found.kind == Kind::Story && ui.button((Icon::Edit.atom(), "Open")).clicked() {
        bench.asks.push(Ask::OpenStory(found.file.clone()));
    }

    if found.kind == Kind::Clip {
        if ui.button((Icon::Edit.atom(), "Open")).clicked() {
            bench.asks.push(Ask::OpenClip(found.file.clone()));
        }

        if bench.shelves().is_ok() && ui.button((Icon::Edit.atom(), RENAMES_IT)).clicked() {
            bench.asks.push(Ask::RenameClip(found.file.clone()));
        }
    }

    if is_a_figure(&found.file) && ui.button((Icon::Edit.atom(), "Open")).clicked() {
        bench.asks.push(Ask::OpenFigure(found.file.clone()));
    }

    if found.kind == Kind::Picture
        && bench.shelves().is_ok()
        && ui
            .button((Icon::Person.atom(), MAKES_A_FIGURE_OF_IT))
            .on_hover_text(
                "A file beside the picture with a piece and a joint for each slice, or for each part that stands apart",
            )
            .clicked()
    {
        bench.makes_a_figure_of(&found.file);
    }

    let said = match found.kind {
        Kind::Picture => MAKES_ONE_OF_IT,
        Kind::Material => MAKES_ONE_AFTER_IT,
        _ => return,
    };

    if found.kind == Kind::Material && ui.button((Icon::Edit.atom(), "Open")).clicked() {
        bench.asks.push(Ask::OpenMaterial(found.file.clone()));
    }

    let may_be_of_nodes = found.kind == Kind::Material
        && bench
            .document
            .as_ref()
            .and_then(|document| document.material(&found.file))
            .is_none_or(|material| material.nodes().is_some());

    if may_be_of_nodes
        && ui
            .button((Icon::Hierarchy.atom(), OPENS_ITS_NODES))
            .clicked()
    {
        bench.asks.push(Ask::OpenNodes(found.file.clone()));
    }

    if found.kind == Kind::Material {
        let has_a_wearer = bench.chosen.iter().any(|id| bench.wears_a_material(id));
        let button = egui::Button::new((Icon::Model.atom(), IS_WORN_BY_THE_CHOSEN));

        if ui.add_enabled(has_a_wearer, button).clicked() {
            let by = bench.chosen.clone();

            bench.has_worn(&by, EVERY_SLOT, &found.file);
        }
    }

    if bench.shelves().is_err() || !ui.button((Icon::Ball.atom(), said)).clicked() {
        return;
    }

    let beside = folder_beside(bench, &found.file);

    if found.kind == Kind::Picture {
        bench.makes_a_material_of(&found.file, beside.as_deref());
    } else {
        bench.makes_a_material_after(&found.file, beside.as_deref());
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

struct Crumb<'a> {
    said: &'a str,
    is_the_top: bool,
    is_last: bool,
    is_bare: bool,
}

fn crumb(ui: &mut Ui, shown: &Crumb<'_>) -> Response {
    let Crumb {
        said,
        is_the_top,
        is_last,
        is_bare,
    } = *shown;

    let wide = if is_bare {
        look::CONTROL
    } else {
        crumb_width(ui, said, is_the_top) - look::ICON
    };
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
        ui.painter().rect_filled(rect, look::ROUND, look::HOVERED);
    }

    if is_the_top {
        let at = words.left_center() + vec2(look::ICON * 0.5, 0.0);

        Icon::Folder.paint(ui.painter(), at, look::QUIET);
        words.min.x += look::ICON + look::GAP;
    }

    let is_cut_short = is_bare || look::named_in(ui, words, said, colour, look::medium());
    let response = if is_cut_short {
        response.on_hover_text(said)
    } else {
        response
    };

    look::ring(ui, &response, rect);
    look::named(ui, &response, said);

    response
}

fn looks_again(ui: &mut Ui, bench: &mut Bench) {
    const SAID: &str = "Look for files again";

    if look::icon_button(ui, Icon::Refresh, SAID)
        .on_hover_text(SAID)
        .clicked()
    {
        bench.files.look_again();
    }
}

fn unreadable_said(bench: &Bench, file: &str) -> Option<String> {
    places_of(bench, file)
        .filter_map(|path| bench.scripts.elsewhere.of(&crate::scripts::whole(&path)))
        .map(|wrong| format!("does not read at line {}: {}", wrong.line, wrong.says))
        .next()
}

fn stands_in_said(bench: &Bench, file: &str) -> Option<&'static str> {
    bench
        .files
        .stands_in_for_a_clip_of_its_model(file)
        .then_some(STANDS_IN)
}

fn of_the_game_said(bench: &Bench, file: &str) -> Option<&'static str> {
    bench.files.is_of_the_game(file).map(|is| match is {
        OfTheGame::AsItIs => OF_THE_GAME,
        OfTheGame::Changed => CHANGED_BY_THE_MOD,
    })
}

fn is_of_the_game_alone(bench: &Bench, item: &Item) -> bool {
    match item {
        Item::Folder(name) => bench.files.is_a_folder_of_the_game_alone(name),
        Item::File(found) => bench.files.is_of_the_game(&found.file) == Some(OfTheGame::AsItIs),
    }
}

fn told_of(bench: &Bench, item: &Item) -> String {
    let name = item.name();

    match item {
        Item::Folder(folder) if bench.files.is_a_folder_of_the_game_alone(folder) => {
            format!("{name}, folder, {OF_THE_GAME}")
        }

        Item::Folder(_) => format!("{name}, folder"),

        Item::File(found) => {
            let kind = found.kind.of_one();
            let changed = changed_in_git(bench, &found.file)
                .map(|changed| git::letter_of(changed).2.to_owned());
            let locked = lock_in_git(bench, &found.file).map(locks::whose);
            let voices = bench.files.voices_of(&found.file).map(what_voices_it_has);

            let stands_in = stands_in_said(bench, &found.file).map(str::to_owned);

            [
                Some(format!("{name}, {kind}")),
                of_the_game_said(bench, &found.file).map(str::to_owned),
                stands_in,
                unreadable_said(bench, &found.file),
                voices,
                changed,
                locked,
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(", ")
        }
    }
}

pub fn places_of(bench: &Bench, file: &str) -> impl Iterator<Item = PathBuf> + use<> {
    let beside = bench
        .document
        .as_ref()
        .map(|document| document.path().with_file_name("").join(file));
    let in_the_project = bench
        .project
        .as_ref()
        .map(|project| project.folder.join(file));

    [beside, in_the_project].into_iter().flatten()
}

fn changed_in_git(bench: &Bench, file: &str) -> Option<Changed> {
    places_of(bench, file).find_map(|path| bench.versions.kind_of(&path))
}

fn lock_in_git<'a>(bench: &'a Bench, file: &str) -> Option<&'a Lock> {
    places_of(bench, file).find_map(|path| bench.versions.lock_of(&path))
}

#[cfg(test)]
mod tests {
    use super::{Item, items_of};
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
}
