use egui::{Id as Salt, Ui};
use laurus_scene::{AnyOf, Kind, MOST_ENTITIES, MOST_FILES, MOST_NAMES, Value};

use super::{Offers, at_its_end, beside_its_end, names_a_file, text};
use crate::{
    bench::{Bench, FieldOf, FieldOfAFile},
    glyph::Icon,
    look,
};

struct OneOf<'a> {
    at: usize,
    all: &'a AnyOf,
    named: (&'a str, &'a str),
    kind: Kind,
}

impl OneOf<'_> {
    fn said(&self) -> String {
        let (part, field) = self.named;

        let of = look::spoken(if matches!(self.kind, Kind::Entities | Kind::Names) {
            field
        } else {
            part
        });

        match self.at {
            0 => of,
            _ => format!("{of} {}", self.at + 1),
        }
    }

    fn typed(&self, ui: &mut Ui, bench: &Bench) -> Option<Value> {
        let (part, field) = self.named;
        let held = self.all.each().nth(self.at).unwrap_or_default();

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
            entities: (self.kind == Kind::Entities)
                .then_some(bench.document.as_ref())
                .flatten()
                .map(|document| &document.scene().entities),
            is_a_key: false,
            may_be_of_lines: false,
            called: self.said(),
        };

        ui.name_inputs(self.said(), |ui| text(ui, held, &offers, bench))
    }

    fn show(&self, ui: &mut Ui, bench: &Bench) -> Option<AnyOf> {
        let may_be_taken_out = self.all.is_several() && self.at < self.all.len();
        let with = |typed| match typed {
            Some(Value::Text(one)) => Some(self.all.clone().with(self.at, one.trim())),
            _ => None,
        };

        if !may_be_taken_out {
            return with(ui.horizontal(|ui| self.typed(ui, bench)).inner);
        }

        ui.horizontal(|ui| {
            let (is_taken_out, room) = at_its_end(ui, look::CONTROL, |ui| {
                look::icon_button(ui, Icon::Remove, &format!("Take out {}", self.said()))
                    .on_hover_text("Take this out of them")
                    .clicked()
            });

            if is_taken_out {
                return Some(self.all.clone().with(self.at, ""));
            }

            with(beside_its_end(ui, room, |ui| self.typed(ui, bench)))
        })
        .inner
    }
}

pub fn show(
    ui: &mut Ui,
    held: &str,
    named: (&str, &str),
    kind: Kind,
    bench: &Bench,
) -> Option<Value> {
    let most = if kind == Kind::Entities {
        MOST_ENTITIES
    } else {
        MOST_FILES
    };

    rows(ui, &AnyOf::read(held), (named, kind, most), bench).map(|all| Value::Text(all.written()))
}

pub fn names(ui: &mut Ui, held: &[String], named: (&str, &str), bench: &Bench) -> Option<Value> {
    let all = held
        .iter()
        .fold(AnyOf::default(), |all, name| all.and(name));

    rows(ui, &all, (named, Kind::Names, MOST_NAMES), bench)
        .map(|all| Value::Texts(all.each().map(str::to_owned).collect()))
}

fn rows(
    ui: &mut Ui,
    all: &AnyOf,
    (named, kind, most): ((&str, &str), Kind, usize),
    bench: &Bench,
) -> Option<AnyOf> {
    let rows = (all.len() + 1).min(most);

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;

        (0..rows)
            .filter_map(|at| {
                let row = OneOf {
                    at,
                    all,
                    named,
                    kind,
                };

                ui.push_id(Salt::unique("one of several").with(at), |ui| {
                    row.show(ui, bench)
                })
                .inner
            })
            .last()
    })
    .inner
}
