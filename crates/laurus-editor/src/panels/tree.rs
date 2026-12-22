use std::{collections::BTreeSet, mem};

use egui::{Rect, Response, Role, ScrollArea, Sense, Ui, WidgetInfo, pos2, vec2};
use laurus_scene::{Id, Place, Written};

use crate::{
    bench::{Ask, Bench},
    document::{Among, Document, Placed, Toward, called_anew},
    dragging::{Does, Load, Mark, Refused, Where, Would, below_the_rows},
    glyph::Icon,
    look::{self, INDENT, Marked, ROW},
};

const ROOM: &str = "room below the rows";
const OPENS_AFTER: f64 = 0.6;
const SHARE_OF_A_ROW_BETWEEN: f32 = 0.25;
const POINTS_A_SECOND_IT_SCROLLS: f32 = 480.0;
const MOST_A_FRAME_SCROLLS: f32 = 0.05;

struct Row {
    id: Id,
    parent: Option<Id>,
    depth: usize,
    has_children: bool,
    named: String,
    glyph: Icon,
    is_placed: bool,
}

#[derive(Default)]
pub struct Tree {
    open: BTreeSet<Id>,
    sought: String,
    rows: Vec<Row>,
    made_of: Option<Made>,
    lingers: Option<(Id, f64)>,
}

struct Made {
    document: u64,
    revision: u64,
    open: BTreeSet<Id>,
    sought: String,
}

impl Made {
    fn of(document: &Document, open: &BTreeSet<Id>, sought: &str) -> Self {
        Self {
            document: document.serial(),
            revision: document.revision(),
            open: open.clone(),
            sought: sought.to_owned(),
        }
    }

    fn is_of(&self, document: &Document, open: &BTreeSet<Id>, sought: &str) -> bool {
        self.document == document.serial()
            && self.revision == document.revision()
            && self.open == *open
            && self.sought == sought
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lands {
    On,
    Above,
    Below,
}

#[derive(Default)]
struct Rowed {
    opens: bool,
    lingers: bool,
}

pub fn glyph_of(written: &Written) -> Icon {
    const FIRST_SAID: [&str; 38] = [
        "style",
        "cutscene",
        "dolly",
        "point",
        "act",
        "cue",
        "line",
        "prompt",
        "lane",
        "view",
        "spot",
        "lamp",
        "walker",
        "person",
        "terrain",
        "tilemap",
        "sprite",
        "shape",
        "water",
        "strewn",
        "ground",
        "region",
        "video",
        "button",
        "words",
        "picture",
        "panel",
        "label",
        "model",
        "sound",
        "murk",
        "particles",
        "solid",
        "body",
        "hinge",
        "rope",
        "script",
        "motion",
    ];

    FIRST_SAID
        .into_iter()
        .find(|part| written.parts.contains_key(*part))
        .map_or(Icon::Entity, Icon::of_part)
}

fn rows_of(document: &Document, open: &BTreeSet<Id>, sought: &str) -> Vec<Row> {
    let children = document.children();
    let entities = &document.scene().entities;
    let sought = sought.to_lowercase();
    let mut rows = Vec::new();

    let row = |id: &Id, depth| {
        let written = entities.get(id)?;
        let own = id.as_str().rsplit('/').next().unwrap_or(id.as_str());

        Some(Row {
            id: id.clone(),
            parent: written.parent.clone(),
            depth,
            has_children: children.contains_key(&Some(id)),
            named: written.name.clone().unwrap_or_else(|| own.to_owned()),
            glyph: glyph_of(written),
            is_placed: written.from.is_some(),
        })
    };

    if !sought.is_empty() {
        return entities
            .iter()
            .filter(|(id, written)| {
                id.as_str().contains(&sought)
                    || written
                        .name
                        .as_ref()
                        .is_some_and(|name| name.to_lowercase().contains(&sought))
                    || written.parts.keys().any(|part| *part == sought)
            })
            .filter_map(|(id, _)| row(id, 0))
            .collect();
    }

    let mut reached: Vec<(&Id, usize)> = children
        .get(&None)
        .into_iter()
        .flatten()
        .rev()
        .map(|id| (*id, 0))
        .collect();

    while let Some((id, depth)) = reached.pop() {
        rows.extend(row(id, depth));

        if open.contains(id) {
            reached.extend(
                children
                    .get(&Some(id))
                    .into_iter()
                    .flatten()
                    .rev()
                    .map(|child| (*child, depth + 1)),
            );
        }
    }

    rows
}

impl Tree {
    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        ui.spacing_mut().item_spacing.y = 0.0;

        look::head(ui, |ui| {
            let width = ui.available_width() - look::CONTROL - look::GAP;

            look::search(ui, &mut self.sought, width);

            look::icon_menu(ui, Icon::Add, "Add entity", |ui| add_menu(ui, bench));
        });

        self.follows_what_is_called_anew(bench);
        self.opens_down_to_the_foremost(bench);

        let Some(document) = &bench.document else {
            look::quiet(ui, "No scene open");
            return;
        };

        let is_current = self
            .made_of
            .as_ref()
            .is_some_and(|made| made.is_of(document, &self.open, &self.sought));

        if !is_current {
            self.rows = rows_of(document, &self.open, &self.sought);
            self.made_of = Some(Made::of(document, &self.open, &self.sought));
        }

        let whole = scene_row(ui, bench.chosen.is_empty());

        if whole.clicked() {
            bench.choose_nothing();
        }

        at_the_root(ui, bench, whole.rect, (Among::ByItsId, Where::AtTheRoot));

        look::rule(ui);

        if self.rows.is_empty() {
            let said = if self.sought.is_empty() {
                "No entities"
            } else {
                "No matches"
            };

            look::quiet(ui, said);
        }

        let mut scroll = ScrollArea::vertical().auto_shrink(false);

        if bench.scrolls_to_the_foremost {
            bench.scrolls_to_the_foremost = false;

            let place = self
                .rows
                .iter()
                .position(|row| Some(&row.id) == bench.foremost.as_ref());

            if let Some(place) = place {
                let pitch = ROW + ui.spacing().item_spacing.y;
                let middle = (ui.available_height() - ROW) * 0.5;

                scroll = scroll.vertical_scroll_offset((place as f32 * pitch - middle).max(0.0));
            }
        }

        let mut opened = None;
        let mut lingers = None;

        let shown = scroll.show_rows(ui, ROW, self.rows.len(), |ui, rows| {
            scrolls_near_an_edge(ui, bench);

            for place in rows {
                let row = &self.rows[place];
                let rowed = self.row(ui, row, bench);

                if rowed.opens {
                    opened = Some(row.id.clone());
                }

                if rowed.lingers {
                    lingers = Some(row.id.clone());
                }
            }
        });

        if let Some(rest) = below_the_rows(&shown) {
            let room = ui.interact(rest, ui.scope_id().with(ROOM), Sense::click());

            if room.clicked() {
                bench.choose_nothing();
            }

            at_the_root(ui, bench, rest, (Among::Last, Where::LastAtTheRoot));
        }

        if let Some(id) = opened
            && !self.open.remove(&id)
        {
            self.open.insert(id);
        }

        self.lingers_over(ui, lingers);
    }

    fn lingers_over(&mut self, ui: &Ui, lingers: Option<Id>) {
        let now = ui.input(|input| input.time);

        self.lingers = match (lingers, self.lingers.take()) {
            (Some(id), Some((was, since))) if id == was => {
                if now - since >= OPENS_AFTER {
                    self.open.insert(id);

                    None
                } else {
                    ui.ctx().request_repaint();

                    Some((id, since))
                }
            }

            (Some(id), _) => {
                ui.ctx().request_repaint();

                Some((id, now))
            }

            (None, _) => None,
        };
    }

    fn follows_what_is_called_anew(&mut self, bench: &mut Bench) {
        for [before, now] in bench.called_anew.drain(..) {
            self.open = mem::take(&mut self.open)
                .into_iter()
                .map(|id| called_anew(&id, [&before, &now]).unwrap_or(id))
                .collect();
        }
    }

    fn opens_down_to_the_foremost(&mut self, bench: &Bench) {
        let (Some(document), Some(foremost), true) = (
            &bench.document,
            &bench.foremost,
            bench.scrolls_to_the_foremost,
        ) else {
            return;
        };
        let entities = &document.scene().entities;

        let mut above = entities
            .get(foremost)
            .and_then(|written| written.parent.as_ref());

        while let Some(id) = above {
            self.open.insert(id.clone());
            above = entities.get(id).and_then(|written| written.parent.as_ref());
        }
    }

    fn row(&self, ui: &mut Ui, row: &Row, bench: &mut Bench) -> Rowed {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        let is_chosen = bench.chosen.contains(&row.id);
        let marked = match (is_chosen, bench.foremost.as_ref() == Some(&row.id)) {
            (true, true) => Marked::Foremost,
            (true, false) => Marked::Chosen,
            (false, _) => Marked::Not,
        };
        let painter = ui.painter_at(rect);

        look::band(ui, &response, marked);

        let deepest = ((rect.width() - 4.0 * INDENT).max(0.0) / INDENT).floor();
        let depth = (row.depth as f32).min(deepest);
        let first_turn = rect.left() + look::SMALL + INDENT * 0.5;

        let turn_at = pos2(first_turn + depth * INDENT, rect.center().y);
        let icon_at = turn_at + vec2(INDENT, 0.0);
        let mut opens = false;

        for level in 0..depth as usize {
            painter.vline(
                first_turn + level as f32 * INDENT,
                rect.y_range(),
                look::hairline(ui.ctx(), look::LINE),
            );
        }

        if row.has_children {
            let turn = ui.interact(
                Rect::from_center_size(turn_at, vec2(INDENT, ROW)),
                response.id.with("turn"),
                Sense::click(),
            );
            let icon = if self.open.contains(&row.id) {
                Icon::Open
            } else {
                Icon::Closed
            };

            icon.paint(
                &painter,
                turn_at,
                if turn.hovered() {
                    look::BRIGHT
                } else {
                    look::QUIET
                },
            );
            opens = turn.clicked();
        }

        let (colour, drawn) = if is_chosen {
            (look::BRIGHT, look::TEXT)
        } else {
            (look::TEXT, look::QUIET)
        };

        row.glyph.paint(&painter, icon_at, drawn);

        let mut text = rect;

        text.min.x = icon_at.x + look::ICON * 0.5 + look::GAP;
        text.max.x -= look::PAD;

        if row.is_placed {
            let mark_at = pos2(text.max.x - look::ICON * 0.5, rect.center().y);

            Icon::Scene.paint(&painter, mark_at, look::DIM);
            text.max.x -= look::ICON + look::GAP;
        }

        let is_cut_short = look::name(ui, text, &row.named, colour);

        let response = if row.id.as_str() != row.named {
            response.on_hover_text(row.id.as_str())
        } else if is_cut_short {
            response.on_hover_text(&row.named)
        } else {
            response
        };

        if opens {
            return Rowed {
                opens,
                lingers: false,
            };
        }

        let holds_control = ui.input(|input| input.modifiers.command);
        let holds_shift = ui.input(|input| input.modifiers.shift);

        if response.clicked() {
            if holds_shift {
                self.choose_up_to(row, bench);
            } else {
                bench.choose(&row.id, holds_control);
            }
        }

        if response.double_clicked() {
            bench.choose(&row.id, false);
            bench.asks.push(Ask::Frame);
        }

        let carried = if is_chosen {
            bench.chosen.clone()
        } else {
            BTreeSet::from([row.id.clone()])
        };

        response.dnd_set_drag_payload(Load::Entities(carried));

        let is_open = self.open.contains(&row.id);
        let lingers = onto_a_row(ui, bench, row, rect, icon_at.x - look::ICON * 0.5, is_open);

        if response.secondary_clicked() && !is_chosen {
            bench.choose(&row.id, false);
        }

        response.context_menu(|ui| chosen_menu(ui, bench));

        Rowed {
            opens: false,
            lingers: lingers && row.has_children && !is_open,
        }
    }

    fn choose_up_to(&self, row: &Row, bench: &mut Bench) {
        let from = self
            .rows
            .iter()
            .position(|other| Some(&other.id) == bench.foremost.as_ref());
        let to = self.rows.iter().position(|other| other.id == row.id);

        let (Some(from), Some(to)) = (from, to) else {
            return bench.choose(&row.id, false);
        };
        let foremost = bench.foremost.clone();

        bench.choose_all(
            self.rows[from.min(to)..=from.max(to)]
                .iter()
                .map(|row| row.id.clone())
                .collect(),
        );
        bench.foremost = foremost;
    }
}

fn scene_row(ui: &mut Ui, is_chosen: bool) -> Response {
    const SAID: &str = "Scene settings";

    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let (marked, colour, drawn) = if is_chosen {
        (Marked::Foremost, look::BRIGHT, look::TEXT)
    } else {
        (Marked::Not, look::TEXT, look::QUIET)
    };
    let icon_at = pos2(rect.left() + look::SMALL + INDENT * 0.5, rect.center().y);

    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), is_chosen, SAID));
    look::band(ui, &response, marked);
    Icon::Scene.paint(ui.painter(), icon_at, drawn);
    look::name(
        ui,
        rect.with_min_x(icon_at.x + look::ICON * 0.5 + look::GAP),
        SAID,
        colour,
    );

    response
}

fn named(document: &Document, id: &Id) -> String {
    document
        .scene()
        .entities
        .get(id)
        .and_then(|written| written.name.clone())
        .unwrap_or_else(|| {
            id.as_str()
                .rsplit('/')
                .next()
                .unwrap_or(id.as_str())
                .to_owned()
        })
}

fn would_land(
    bench: &Bench,
    load: &Load,
    (under, among): (Option<&Id>, &Among),
    spot: Where,
    placed: Placed,
) -> Option<Would> {
    match load {
        Load::Pack { .. } => None,

        Load::File(_) | Load::Outside(_) | Load::Folder(_) => Some(
            load.refused_by_a_scene()
                .map_or(Would::Do(Does::Places(spot)), Would::Not),
        ),

        Load::Entities(ids) => {
            let document = bench.document.as_ref()?;

            Some(match document.would_hang_from_itself(ids, under) {
                Some(itself) => Would::Not(Refused::IntoItself(named(document, &itself))),

                None if document.stand_already(ids, under, among) => {
                    Would::Not(Refused::AlreadyThere)
                }

                None => Would::Do(Does::Moves(spot, placed)),
            })
        }
    }
}

fn lands(bench: &mut Bench, load: Load, (under, among): (Option<Id>, Among), placed: Placed) {
    match load {
        Load::File(found) => bench.place_under(&found, under, among),
        Load::Outside(files) => bench.brings_into_the_tree(files, under, among),

        Load::Entities(ids) => {
            if let Some(document) = &mut bench.document {
                document.hang_placed(&ids, under.as_ref(), &among, placed);
                bench.scrolls_to_the_foremost = true;
            }
        }

        Load::Folder(_) | Load::Pack { .. } => {}
    }
}

fn placed_by(ui: &Ui) -> Placed {
    if ui.input(|input| input.modifiers.shift) {
        Placed::AsWritten
    } else {
        Placed::WhereItStands
    }
}

fn at_the_root(ui: &Ui, bench: &mut Bench, rect: Rect, (among, spot): (Among, Where)) {
    let placed = placed_by(ui);
    let Some(load) = bench.dragging.over(ui, rect) else {
        return;
    };

    let Some(would) = would_land(bench, load, (None, &among), spot, placed) else {
        return;
    };

    if let Some(load) = bench.dragging.aims(ui, Mark::Around(rect), would) {
        lands(bench, load, (None, among), placed);
    }
}

fn onto_a_row(
    ui: &Ui,
    bench: &mut Bench,
    row: &Row,
    rect: Rect,
    starts: f32,
    is_open: bool,
) -> bool {
    let placed = placed_by(ui);
    let (Some(load), Some(at)) = (bench.dragging.over(ui, rect), bench.dragging.at()) else {
        return false;
    };
    let edge = rect.height() * SHARE_OF_A_ROW_BETWEEN;
    let opens_below = is_open && row.has_children;

    let lands_where = if at.y < rect.top() + edge {
        Lands::Above
    } else if at.y > rect.bottom() - edge && !opens_below {
        Lands::Below
    } else {
        Lands::On
    };
    let Some(document) = &bench.document else {
        return false;
    };

    let (under, among, spot, mark) = match lands_where {
        Lands::On => (
            Some(row.id.clone()),
            Among::ByItsId,
            Where::Under(named(document, &row.id)),
            Mark::Around(rect),
        ),

        Lands::Above | Lands::Below => {
            let beside = row.id.clone();
            let named = named(document, &row.id);

            let (y, among, spot) = if lands_where == Lands::Above {
                (rect.top(), Among::Before(beside), Where::Above(named))
            } else {
                (rect.bottom(), Among::After(beside), Where::Below(named))
            };

            (
                row.parent.clone(),
                among,
                spot,
                Mark::Between {
                    at: pos2(starts, y),
                    to: rect.right(),
                },
            )
        }
    };

    let Some(would) = would_land(bench, load, (under.as_ref(), &among), spot, placed) else {
        return false;
    };

    if let Some(load) = bench.dragging.aims(ui, mark, would) {
        lands(bench, load, (under, among), placed);
    }

    lands_where == Lands::On
}

fn scrolls_near_an_edge(ui: &Ui, bench: &Bench) {
    let (Some(_), Some(at)) = (bench.dragging.load(), bench.dragging.at()) else {
        return;
    };
    let seen = ui.clip_rect();

    if !seen.x_range().contains(at.x) || !seen.y_range().contains(at.y) {
        return;
    }

    let passed = ui.input(|input| input.stable_dt).min(MOST_A_FRAME_SCROLLS);
    let by = POINTS_A_SECOND_IT_SCROLLS * passed;

    if at.y < seen.top() + ROW {
        ui.scroll_with_delta(vec2(0.0, by));
        ui.ctx().request_repaint();
    } else if at.y > seen.bottom() - ROW {
        ui.scroll_with_delta(vec2(0.0, -by));
        ui.ctx().request_repaint();
    }
}

fn hangs(bench: &mut Bench, hung: &BTreeSet<Id>, from: Option<&Id>) {
    if let Some(document) = &mut bench.document {
        document.hang(hung, from);
        bench.scrolls_to_the_foremost = true;
    }
}

pub fn add_menu(ui: &mut Ui, bench: &mut Bench) {
    const KINDS: [(&str, &str, &[&str], Icon); 11] = [
        ("Empty", "entity", &[], Icon::Entity),
        ("Lamp", "lamp", &["lamp"], Icon::Lamp),
        ("Spotlight", "spotlight", &["lamp", "spot"], Icon::Spot),
        ("View", "view", &["view"], Icon::Camera),
        ("Solid box", "solid", &["solid"], Icon::Solid),
        ("Mist", "murk", &["murk"], Icon::Fog),
        (
            "Smoke, fire or dust",
            "particles",
            &["particles"],
            Icon::Fire,
        ),
        ("Sound", "sound", &["sound"], Icon::Sound),
        ("Cutscene", "cutscene", &["cutscene"], Icon::Timeline),
        ("Script", "script", &["script"], Icon::Script),
        ("Person", "person", &["walker", "person"], Icon::Person),
    ];

    for (said, like, parts, icon) in KINDS {
        if ui.button((icon.atom(), said)).clicked() {
            let mut written = Written::default().with(&Place {
                at: bench.ahead.to_array(),
                ..Place::default()
            });

            for part in parts {
                written.parts.entry((*part).to_owned()).or_default();
            }

            bench.add(like, written);
        }
    }

    ui.separator();

    if bench.edits_a_flat_scene() {
        look::icon_submenu(ui, Icon::Rectangle, "Flat", |ui| flat_menu(ui, bench));
    }

    look::icon_submenu(ui, Icon::Panel, "Interface", |ui| interface_menu(ui, bench));
}

pub const OF_A_FLAT_SCENE: [(&str, &str); 5] = [
    ("Rectangle", "shape = {}"),
    ("Disc", "shape = { form = \"disc\" }"),
    (
        "Polygon",
        "shape = { form = \"polygon\", points = \"-0.5 -0.5, 0.5 -0.5, 0 0.5\" }",
    ),
    (
        "Line",
        "shape = { form = \"line\", points = \"-1 0, 1 0\" }",
    ),
    ("Tilemap", "tilemap = {}"),
];

fn flat_menu(ui: &mut Ui, bench: &mut Bench) {
    for (said, parts) in OF_A_FLAT_SCENE {
        let icon = if said == "Tilemap" {
            Icon::Tiles
        } else {
            Icon::Rectangle
        };

        if ui.button((icon.atom(), said)).clicked()
            && let Ok(parts) = toml::from_str(parts)
        {
            bench.add_to_the_plane(&said.to_lowercase(), parts);
        }
    }
}

pub const OF_AN_INTERFACE: [(&str, &str); 3] = [
    (
        "Panel",
        "panel = { opacity = 0.8, within = 32.0, gap = 12.0, round = 12.0 }",
    ),
    ("Words", "words = { says = \"Words\", size = 28.0 }"),
    (
        "Button",
        "panel = { within = 12.0, round = 8.0 }\nbutton = {}\n\
         words = { says = \"Button\", size = 28.0, stands = \"middle\" }",
    ),
];

fn interface_menu(ui: &mut Ui, bench: &mut Bench) {
    for (said, parts) in OF_AN_INTERFACE {
        let icon = Icon::of_part(&said.to_lowercase());

        if ui.button((icon.atom(), said)).clicked()
            && let Ok(parts) = toml::from_str(parts)
        {
            bench.add_to_the_interface(&said.to_lowercase(), &parts);
        }
    }
}

pub fn chosen_menu(ui: &mut Ui, bench: &mut Bench) {
    if ui
        .add(egui::Button::new("Frame").shortcut_text("F"))
        .clicked()
    {
        bench.asks.push(Ask::Frame);
    }

    for (said, keys) in [("Copy", "Ctrl+C"), ("Cut", "Ctrl+X")] {
        if ui
            .add(egui::Button::new(said).shortcut_text(keys))
            .clicked()
        {
            if said == "Cut" {
                bench.cut_the_chosen(ui.ctx());
            } else {
                bench.copy_the_chosen(ui.ctx());
            }
        }
    }

    if ui
        .add(egui::Button::new("Duplicate").shortcut_text("Ctrl+D"))
        .clicked()
    {
        bench.duplicate_the_chosen();
    }

    for (said, keys, toward) in [
        ("Move up", "Alt+Up", Toward::TheFirst),
        ("Move down", "Alt+Down", Toward::TheLast),
    ] {
        if ui
            .add(egui::Button::new(said).shortcut_text(keys))
            .clicked()
        {
            bench.moves_the_chosen(toward);
        }
    }

    if ui.button("Clear parent").clicked() {
        let chosen = bench.chosen.clone();

        hangs(bench, &chosen, None);
    }

    ui.separator();

    if ui
        .add(egui::Button::new("Delete").shortcut_text("Del"))
        .clicked()
    {
        bench.delete_the_chosen();
    }
}
