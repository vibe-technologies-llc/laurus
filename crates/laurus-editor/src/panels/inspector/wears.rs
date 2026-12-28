use std::collections::BTreeSet;

use egui::{Id as Salt, Sense, Ui, vec2};
use laurus_scene::{EVERY_SLOT, Value, Wears};

use super::{Offers, text};
use crate::{
    bench::{Bench, FieldOf, FieldOfAFile},
    files::Kind,
    glyph::Icon,
    look,
};

pub const ALL_OF_IT: &str = "All of it";
pub const AS_THE_REST: &str = "as the rest";

struct Slot<'a> {
    slot: Option<&'a str>,
    wears: &'a Wears,
}

impl Slot<'_> {
    fn said(&self) -> &str {
        self.slot.unwrap_or(ALL_OF_IT)
    }

    fn is_let_go(&self, ui: &mut Ui) -> bool {
        let is_said = self.wears.said_of(self.slot).is_some();
        let colour = if is_said { look::TEXT } else { look::QUIET };

        let (line, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), look::CONTROL), Sense::hover());
        let resets = line.with_min_x(line.right() - look::CONTROL);

        look::name(ui, line.with_max_x(resets.left()), self.said(), colour);

        is_said
            && self.slot.is_some()
            && look::icon_seen_when(
                ui,
                resets,
                (Icon::Undo, &format!("{} {AS_THE_REST}", self.said())),
                ui.rect_contains_pointer(line),
            )
            .on_hover_text("Wear what all of it wears")
            .clicked()
    }

    fn show(&self, ui: &mut Ui, bench: &Bench) -> Option<Wears> {
        let is_let_go = self.is_let_go(ui);
        let held = self.slot.map_or_else(
            || self.wears.said_of(EVERY_SLOT),
            |slot| self.wears.on(slot),
        );
        let offers = Offers {
            files: Some(FieldOfAFile {
                of: FieldOf::Slot(self.slot.map(str::to_owned)),
                takes: Kind::Material,
            }),
            names: Vec::new(),
            entities: None,
            is_a_key: false,
            is_marked: false,
            may_be_of_lines: false,
            called: format!("what {} wears", self.said()),
        };

        let typed = ui
            .horizontal(|ui| {
                ui.name_inputs(format!("Material of {}", self.said()), |ui| {
                    text(ui, held.unwrap_or_default(), &offers, bench)
                })
            })
            .inner;

        match typed {
            _ if is_let_go => Some(self.wears.clone().without(self.slot)),

            Some(Value::Text(file)) => Some(match self.slot {
                Some(_) => self.wears.clone().with(self.slot, file.trim()),
                None if file.trim().is_empty() => self.wears.clone().without(EVERY_SLOT),

                None => {
                    let mut wears = self.wears.clone();

                    wears.puts(EVERY_SLOT, file.trim());
                    wears
                }
            }),

            _ => None,
        }
    }
}

pub fn show(ui: &mut Ui, held: &str, bench: &Bench) -> Option<Value> {
    let wears = Wears::read(held);
    let slots: BTreeSet<&str> = bench
        .slots
        .iter()
        .map(String::as_str)
        .chain(wears.slots())
        .collect();

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;

        [EVERY_SLOT]
            .into_iter()
            .chain(slots.into_iter().map(Some))
            .filter_map(|slot| {
                let row = Slot {
                    slot,
                    wears: &wears,
                };

                ui.push_id(Salt::unique("slot").with(slot), |ui| row.show(ui, bench))
                    .inner
            })
            .last()
    })
    .inner
    .map(|wears| Value::Text(wears.written()))
}
