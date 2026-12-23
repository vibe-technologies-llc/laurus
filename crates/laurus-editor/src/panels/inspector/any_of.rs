use egui::{Id as Salt, Ui};
use laurus_scene::{AnyOf, MOST_FILES, Value};

use super::{Offers, at_its_end, beside_its_end, names_a_file, text};
use crate::{
    bench::{Bench, FieldOf, FieldOfAFile},
    glyph::Icon,
    look,
};

struct OneOf<'a> {
    at: usize,
    files: &'a AnyOf,
    named: (&'a str, &'a str),
}

impl OneOf<'_> {
    fn said(&self) -> String {
        let (part, _) = self.named;
        let of = look::spoken(part);

        match self.at {
            0 => of,
            _ => format!("{of} {}", self.at + 1),
        }
    }

    fn typed(&self, ui: &mut Ui, bench: &Bench) -> Option<Value> {
        let (part, field) = self.named;
        let held = self.files.files().nth(self.at).unwrap_or_default();

        let offers = Offers {
            files: names_a_file(part, field).map(|takes| FieldOfAFile {
                of: FieldOf::Among {
                    part: part.to_owned(),
                    field: field.to_owned(),
                    at: self.at,
                },
                takes,
            }),
            names: Vec::new(),
            entities: None,
            is_a_key: false,
            may_be_of_lines: false,
            called: self.said(),
        };

        ui.name_inputs(self.said(), |ui| text(ui, held, &offers, bench))
    }

    fn show(&self, ui: &mut Ui, bench: &Bench) -> Option<AnyOf> {
        let may_be_taken_out = self.files.is_several() && self.at < self.files.len();
        let with = |typed| match typed {
            Some(Value::Text(file)) => Some(self.files.clone().with(self.at, file.trim())),
            _ => None,
        };

        if !may_be_taken_out {
            return with(ui.horizontal(|ui| self.typed(ui, bench)).inner);
        }

        ui.horizontal(|ui| {
            let (is_taken_out, room) = at_its_end(ui, look::CONTROL, |ui| {
                look::icon_button(ui, Icon::Remove, &format!("Take out {}", self.said()))
                    .on_hover_text("Take this file out of them")
                    .clicked()
            });

            if is_taken_out {
                return Some(self.files.clone().with(self.at, ""));
            }

            with(beside_its_end(ui, room, |ui| self.typed(ui, bench)))
        })
        .inner
    }
}

pub fn show(ui: &mut Ui, held: &str, named: (&str, &str), bench: &Bench) -> Option<Value> {
    let files = AnyOf::read(held);
    let rows = (files.len() + 1).min(MOST_FILES);

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;

        (0..rows)
            .filter_map(|at| {
                let row = OneOf {
                    at,
                    files: &files,
                    named,
                };

                ui.push_id(Salt::unique("one of several").with(at), |ui| {
                    row.show(ui, bench)
                })
                .inner
            })
            .last()
    })
    .inner
    .map(|files| Value::Text(files.written()))
}
