use std::{collections::BTreeSet, mem};

use egui::{Button, Rect, RichText, ScrollArea, Sense, Ui, vec2};
use laurus_scene::{Id, Place, Written};

use crate::{
    bench::{Ask, Bench},
    document::{Document, called_anew},
    glyph::Icon,
    look::{self, INDENT, ROW},
};

struct Row {
    id: Id,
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
    made_of: Option<u64>,
}

#[derive(Clone)]
struct Carried(BTreeSet<Id>);

pub fn glyph_of(written: &Written) -> Icon {
    const KNOWN: [(&str, Icon); 11] = [
        ("view", Icon::Camera),
        ("lamp", Icon::Lamp),
        ("walker", Icon::Person),
        ("model", Icon::Model),
        ("sound", Icon::Sound),
        ("script", Icon::Script),
        ("solid", Icon::Model),
        ("button", Icon::Select),
        ("words", Icon::Words),
        ("picture", Icon::Picture),
        ("panel", Icon::Panel),
    ];

    KNOWN
        .into_iter()
        .find(|(part, _)| written.parts.contains_key(*part))
        .map_or(Icon::Entity, |(_, glyph)| glyph)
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
        ui.horizontal(|ui| {
            let width = ui.available_width() - look::ICON - 2.0 * look::PAD - look::GAP;

            if look::search(ui, &mut self.sought, width).changed() {
                self.made_of = None;
            }

            ui.menu_button(Icon::Add.atom(), |ui| add_menu(ui, bench))
                .response
                .on_hover_text("Add an entity");
        });

        ui.add_space(look::SMALL);
        self.follows_what_is_called_anew(bench);
        self.opens_down_to_the_foremost(bench);

        let Some(document) = &bench.document else {
            look::empty(ui, "No scene open", "Open a scene with Ctrl+O");
            return;
        };

        if self.made_of != Some(document.revision()) {
            self.rows = rows_of(document, &self.open, &self.sought);
            self.made_of = Some(document.revision());
        }

        let whole = ui.add(
            Button::selectable(
                bench.chosen.is_empty(),
                (Icon::Scene.atom(), "Scene settings", egui::Atom::grow()),
            )
            .min_size(vec2(ui.available_width(), ROW))
            .truncate(),
        );

        if whole.clicked() {
            bench.choose_nothing();
        }

        if let Some(carried) = whole.dnd_release_payload::<Carried>() {
            hangs(bench, &carried.0, None);
        }

        ui.separator();
        ui.spacing_mut().item_spacing.y = look::TIGHT;

        if self.rows.is_empty() {
            if self.sought.is_empty() {
                look::empty(ui, "No entities", "Use + to add one");
            } else {
                look::empty(ui, "No matching entities", "Try a name, ID or part");
            }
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

        scroll.show_rows(ui, ROW, self.rows.len(), |ui, rows| {
            for place in rows {
                let row = &self.rows[place];

                if self.row(ui, row, bench) {
                    opened = Some(row.id.clone());
                }
            }

            let rest = ui.allocate_response(ui.available_size(), Sense::click());

            if rest.clicked() {
                bench.choose_nothing();
            }

            if let Some(carried) = rest.dnd_release_payload::<Carried>() {
                hangs(bench, &carried.0, None);
            }
        });

        if let Some(id) = opened {
            if !self.open.remove(&id) {
                self.open.insert(id);
            }

            self.made_of = None;
        }
    }

    fn follows_what_is_called_anew(&mut self, bench: &mut Bench) {
        for [before, now] in bench.called_anew.drain(..) {
            self.open = mem::take(&mut self.open)
                .into_iter()
                .map(|id| called_anew(&id, [&before, &now]).unwrap_or(id))
                .collect();
            self.made_of = None;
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

        self.made_of = None;
    }

    fn row(&self, ui: &mut Ui, row: &Row, bench: &mut Bench) -> bool {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        let is_chosen = bench.chosen.contains(&row.id);
        let painter = ui.painter_at(rect);

        look::row(ui, &response, is_chosen);

        let inset = (row.depth as f32 * INDENT).min((rect.width() - 4.0 * INDENT).max(0.0));
        let turn_at = rect.left_center() + vec2(look::GAP + INDENT * 0.5 + inset, 0.0);
        let icon_at = turn_at + vec2(INDENT + look::TIGHT, 0.0);
        let mut opens = false;

        if row.depth > 0 {
            painter.vline(
                turn_at.x - INDENT,
                rect.expand(look::THIN).y_range(),
                look::stroke(look::BORDER),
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

        let colour = match (is_chosen, row.is_placed) {
            (true, _) => look::BRIGHT,
            (false, true) => look::HIGHLIGHT,
            (false, false) => look::TEXT,
        };

        row.glyph.paint(
            &painter,
            icon_at,
            if is_chosen { look::ACCENT } else { look::QUIET },
        );

        let mut text = rect.shrink(look::SMALL);

        text.min.x = icon_at.x + look::ICON * 0.5 + look::PAD;
        look::name(ui, text, &row.named, colour);

        let response = response.on_hover_text(format!("{}    Double-click to frame (F)", row.id));

        if opens {
            return true;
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

        if response.drag_started() && !is_chosen {
            bench.choose(&row.id, holds_control);
        }

        response.dnd_set_drag_payload(Carried(bench.chosen.clone()));

        if response.dnd_hover_payload::<Carried>().is_some() {
            painter.rect_stroke(
                rect,
                look::ROUND,
                look::stroke(look::FOCUS),
                egui::StrokeKind::Inside,
            );
        }

        if let Some(carried) = response.dnd_release_payload::<Carried>() {
            hangs(bench, &carried.0, Some(&row.id));
        }

        if response.secondary_clicked() && !is_chosen {
            bench.choose(&row.id, false);
        }

        response.context_menu(|ui| chosen_menu(ui, bench));

        false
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

fn hangs(bench: &mut Bench, hung: &BTreeSet<Id>, from: Option<&Id>) {
    if let Some(document) = &mut bench.document {
        document.hang(hung, from);
        bench.scrolls_to_the_foremost = true;
    }
}

pub fn add_menu(ui: &mut Ui, bench: &mut Bench) {
    const KINDS: [(&str, &str, &[&str]); 9] = [
        ("Nothing yet", "entity", &[]),
        ("Lamp", "lamp", &["lamp"]),
        ("Spotlight", "spotlight", &["lamp", "spot"]),
        ("View", "view", &["view"]),
        ("Solid box", "solid", &["solid"]),
        ("Smoke or mist", "murk", &["murk"]),
        ("Sound", "sound", &["sound"]),
        ("Script", "script", &["script"]),
        ("Person", "person", &["walker", "person"]),
    ];

    for (said, like, parts) in KINDS {
        if ui.button(said).clicked() {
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
    ui.menu_button("Interface", |ui| interface_menu(ui, bench));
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
        if ui.button(said).clicked()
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

    if ui.button("Take off what it hangs from").clicked() {
        let chosen = bench.chosen.clone();

        hangs(bench, &chosen, None);
    }

    ui.separator();

    if ui
        .add(egui::Button::new(RichText::new("Delete").color(look::WRONG)).shortcut_text("Del"))
        .clicked()
    {
        bench.delete_the_chosen();
    }
}
