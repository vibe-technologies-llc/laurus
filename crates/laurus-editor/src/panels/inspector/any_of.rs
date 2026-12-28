use egui::{Id as Salt, Key, Modifiers, Pos2, Ui};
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

    fn typed(&self, ui: &mut Ui, bench: &Bench) -> (Option<Value>, Option<isize>, Salt, Salt) {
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
            is_marked: false,
            may_be_of_lines: false,
            called: self.said(),
        };

        let salt = ui.scope_id().with("typed");
        let field = salt.with("field");

        let move_by = ui.memory(|memory| memory.has_focus(field)).then(|| {
            let move_by = ui.input_mut(|input| {
                if input.consume_key(Modifiers::COMMAND, Key::ArrowUp) {
                    Some(-1)
                } else if input.consume_key(Modifiers::COMMAND, Key::ArrowDown) {
                    Some(1)
                } else {
                    None
                }
            });

            if move_by.is_some() {
                ui.memory_mut(|memory| memory.surrender_focus(field));
                ui.data_mut(|data| data.remove_temp::<String>(salt));
            }

            move_by
        });

        (
            ui.name_inputs(self.said(), |ui| text(ui, held, &offers, bench)),
            move_by.flatten(),
            field,
            salt,
        )
    }

    fn show(&self, ui: &mut Ui, bench: &Bench) -> (Option<AnyOf>, egui::Rect, Salt, Salt) {
        let may_be_taken_out = self.all.is_several() && self.at < self.all.len();
        let with = |typed| match typed {
            Some(Value::Text(one)) => Some(self.all.clone().with(self.at, one.trim())),
            _ => None,
        };

        let shown = if !may_be_taken_out {
            ui.horizontal(|ui| {
                let (typed, move_by, field, salt) = self.typed(ui, bench);
                (with(typed), move_by, field, salt)
            })
        } else {
            ui.horizontal(|ui| {
                let (is_taken_out, room) = at_its_end(ui, look::CONTROL, |ui| {
                    look::icon_button(ui, Icon::Remove, &format!("Take out {}", self.said()))
                        .on_hover_text("Take this out of them")
                        .clicked()
                });

                if is_taken_out {
                    return (
                        Some(self.all.clone().with(self.at, "")),
                        None,
                        ui.scope_id().with("typed").with("field"),
                        ui.scope_id().with("typed"),
                    );
                }

                let (typed, move_by, field, salt) =
                    beside_its_end(ui, room, |ui| self.typed(ui, bench));
                (with(typed), move_by, field, salt)
            })
        };
        let rect = shown.response.rect;
        let (shown, move_by, field, salt) = shown.inner;

        if let Some(by) = move_by
            && let Some(to) = self
                .at
                .checked_add_signed(by)
                .filter(|to| *to < self.all.len())
        {
            return (Some(self.all.clone().moved(self.at, to)), rect, field, salt);
        }

        (shown, rect, field, salt)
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
    let spacing = look::CONTROL + look::SMALL;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;

        let first = ui.cursor().top();
        let dragging = ui.scope_id().with("dragging one of several");

        (0..rows)
            .filter_map(|at| {
                let row = OneOf {
                    at,
                    all,
                    named,
                    kind,
                };

                ui.push_id(Salt::unique("one of several").with(at), |ui| {
                    let pointer = ui.input(|input| {
                        (
                            input.pointer.interact_pos(),
                            input.pointer.primary_pressed(),
                            input.pointer.primary_released(),
                            input.pointer.primary_down(),
                        )
                    });
                    let dragging_at =
                        ui.data(|data| data.get_temp::<(usize, Pos2)>(dragging).map(|(at, _)| at));
                    let (shown, rect, field, salt) = row.show(ui, bench);

                    let shown = if dragging_at.is_some() && (pointer.2 || pointer.3) {
                        None
                    } else {
                        shown
                    };

                    if pointer.1
                        && let Some(at) = pointer.0.filter(|at| rect.contains(*at))
                    {
                        ui.data_mut(|data| data.insert_temp(dragging, (row.at, at)));
                    }

                    let moved = if pointer.2 {
                        let source = ui.data(|data| data.get_temp::<(usize, Pos2)>(dragging));

                        source.and_then(|(from, start)| {
                            if from != row.at {
                                return None;
                            }

                            ui.data_mut(|data| data.remove_temp::<(usize, Pos2)>(dragging));

                            let at = pointer.0?;

                            if start.distance_sq(at) <= 4.0 {
                                return None;
                            }

                            let to = ((at.y - first + spacing * 0.5) / spacing)
                                .floor()
                                .clamp(0.0, row.all.len().saturating_sub(1) as f32)
                                as usize;

                            if to == row.at {
                                return None;
                            }

                            ui.memory_mut(|memory| memory.surrender_focus(field));
                            ui.data_mut(|data| data.remove_temp::<String>(salt));
                            Some(row.all.clone().moved(row.at, to))
                        })
                    } else {
                        None
                    };

                    shown.or(moved)
                })
                .inner
            })
            .last()
    })
    .inner
}
