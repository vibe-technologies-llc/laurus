#[cfg(test)]
mod tests;

use std::sync::Arc;

use egui::{Button, Rect, RichText, Ui, Vec2, pos2};
use laurus_scene::{Differs, Id, Piece, Said};

use super::{at_its_end, beside_its_end, label_in, width_of_a_label};
use crate::{
    bench::Bench,
    commands::{Command, OF_ITS_PREFAB},
    document::WhatDiffers,
    glyph::Icon,
    look,
};

pub const SOURCE: &str = "Source";
const ADDED_TO: &str = "Added to";
const DIFFERS: &str = "Differs from its prefab";
const MOST_ROWS: usize = 12;
const MOST_FIELDS_NAMED: usize = 3;
const MOST_LETTERS_OF_A_VALUE: usize = 80;

pub enum Pressed {
    Asks(Command),
    TakesBack(Vec<Piece>),
    GoesTo(Id),
}

pub struct Origin<'a> {
    bench: &'a Bench,
    id: &'a Id,
    differs: Arc<WhatDiffers>,
}

struct Listed {
    said: String,
    names: String,
    hint: String,
    goes_to: Option<Id>,
    pieces: Vec<Piece>,
}

fn cut_short(value: &str) -> String {
    match value.char_indices().nth(MOST_LETTERS_OF_A_VALUE) {
        Some((end, _)) => format!("{}…", &value[..end]),
        None => value.to_owned(),
    }
}

fn spoken(said: &Said) -> String {
    match said {
        Said::Name => "Name".to_owned(),
        Said::From => "Source".to_owned(),
        Said::Parent => "Parent".to_owned(),
        Said::Order => "Order".to_owned(),
        Said::Gone => "Deleted".to_owned(),
        Said::Part { part } => look::spoken(part),

        Said::Field { part, field } => {
            format!(
                "{} {}",
                look::spoken(part),
                look::spoken(field).to_lowercase()
            )
        }
    }
}

fn what_the_prefab_says(differs: &Differs, said: &Said) -> String {
    let Some(prefab) = &differs.said else {
        return "The prefab no longer has it, and the change waits for it to come back".to_owned();
    };
    let says = |what: Option<String>| match what {
        Some(what) => format!("The prefab says {}", cut_short(&what)),
        None => "The prefab says nothing of it".to_owned(),
    };

    match said {
        Said::Name => says(prefab.name.clone()),
        Said::From => says(prefab.from.clone()),
        Said::Parent => says(prefab.parent.as_ref().map(Id::to_string)),
        Said::Order => says(prefab.order.as_ref().map(|order| format!("after {order}"))),
        Said::Gone => "The prefab has it".to_owned(),

        Said::Part { part } if prefab.parts.contains_key(part) => {
            "The prefab has this part".to_owned()
        }

        Said::Part { .. } => "The prefab has no such part".to_owned(),

        Said::Field { part, field } => says(
            prefab
                .parts
                .get(part)
                .and_then(|table| table.get(field))
                .map(ToString::to_string),
        ),
    }
}

fn in_a_few_words(differs: &Differs) -> String {
    let says = differs.says();
    let named: Vec<String> = says.iter().take(MOST_FIELDS_NAMED).map(spoken).collect();

    let rest = says.len() - named.len();

    if differs.said.is_none() {
        "no longer in the prefab".to_owned()
    } else if rest == 0 {
        named.join(", ").to_lowercase()
    } else {
        format!("{} and {rest} more", named.join(", ").to_lowercase())
    }
}

impl Listed {
    fn show(&self, ui: &mut Ui) -> Option<Pressed> {
        ui.push_id(&self.names, |ui| {
            ui.horizontal(|ui| {
                let (is_taken_back, room) = at_its_end(ui, look::CONTROL, |ui| {
                    look::icon_button(ui, Icon::Undo, &format!("Take back {}", self.names))
                        .on_hover_text(format!("{}. Take it back", self.hint))
                        .clicked()
                });
                let is_gone_to = beside_its_end(ui, room, |ui| {
                    let said = RichText::new(&self.said).color(look::TEXT);

                    if self.goes_to.is_some() {
                        ui.add(Button::new(said).frame(false).truncate())
                            .on_hover_text(&self.hint)
                            .clicked()
                    } else {
                        ui.add(egui::Label::new(said).truncate())
                            .on_hover_text(&self.hint);

                        false
                    }
                });

                if is_taken_back {
                    Some(Pressed::TakesBack(self.pieces.clone()))
                } else {
                    self.goes_to
                        .clone()
                        .filter(|_| is_gone_to)
                        .map(Pressed::GoesTo)
                }
            })
            .inner
        })
        .inner
    }
}

impl<'a> Origin<'a> {
    pub fn of(bench: &'a Bench) -> Option<Self> {
        let id = bench.chosen.first().filter(|_| bench.chosen.len() == 1)?;

        Some(Self {
            bench,
            id,
            differs: bench.what_differs_about_the_chosen()?,
        })
    }

    fn says(&self, said: &Said) -> Option<&Differs> {
        self.differs
            .differing
            .get(self.id)
            .filter(|differs| differs.says().contains(said))
    }

    pub fn has_another(&self, part: &str, field: &str) -> bool {
        self.says(&Self::field(part, field)).is_some()
    }

    fn field(part: &str, field: &str) -> Said {
        Said::Field {
            part: part.to_owned(),
            field: field.to_owned(),
        }
    }

    pub fn mark(&self, ui: &mut Ui, row: Rect, (part, field): (&str, &str)) -> Option<Vec<Piece>> {
        let said = Self::field(part, field);
        let differs = self.says(&said)?;
        let right = row.left() + width_of_a_label(ui);
        let within = Rect::from_center_size(
            pos2(right - look::CONTROL * 0.5, row.top() + look::CONTROL * 0.5),
            Vec2::splat(look::CONTROL),
        );
        let name = format!("Take back {field}, which differs from the prefab");

        look::icon_seen_when(ui, within, (Icon::Undo, &name), true)
            .on_hover_text(format!(
                "{}. Take it back",
                what_the_prefab_says(differs, &said)
            ))
            .clicked()
            .then(|| vec![Piece::Of(self.id.clone(), said)])
    }

    fn commands(&self, ui: &mut Ui) -> Option<Command> {
        let mut asked = None;

        for command in OF_ITS_PREFAB {
            let does = ui
                .add_enabled_ui(command.is_possible(self.bench), |ui| {
                    look::icon_button(ui, command.icon, command.said)
                        .on_hover_text(format!("{}\n{}", command.said, command.says))
                })
                .inner;

            if does.clicked() {
                asked = Some(command);
            }
        }

        asked
    }

    pub fn row(&self, ui: &mut Ui) -> Option<Command> {
        let source = self
            .bench
            .document
            .as_ref()
            .and_then(|document| document.source_of(self.id));
        let (named, said) = match source {
            Some(file) => (SOURCE, file),
            None => (ADDED_TO, self.differs.placed.as_str()),
        };
        let width = OF_ITS_PREFAB.len() as f32 * look::CONTROL;

        ui.horizontal(|ui| {
            label_in(ui, named, look::QUIET);

            let (asked, room) = at_its_end(ui, width, |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                self.commands(ui)
            });

            beside_its_end(ui, room, |ui| {
                let said = RichText::new(said).monospace().color(look::TEXT);

                ui.add(egui::Label::new(said).truncate());
            });

            asked
        })
        .inner
    }

    fn of_itself(&self) -> Vec<Listed> {
        let Some(differs) = self.differs.differing.get(self.id) else {
            return Vec::new();
        };

        differs
            .says()
            .into_iter()
            .filter(|said| !matches!(said, Said::Field { .. }))
            .map(|said| Listed {
                said: match &said {
                    Said::Part { part } if differs.change.parts.contains_key(part) => {
                        format!("{} is added", spoken(&said))
                    }

                    Said::Part { .. } => format!("{} is taken out", spoken(&said)),
                    _ => format!("{} differs", spoken(&said)),
                },
                names: spoken(&said).to_lowercase(),
                hint: what_the_prefab_says(differs, &said),
                goes_to: None,
                pieces: vec![Piece::Of(self.id.clone(), said)],
            })
            .collect()
    }

    fn of_what_is_inside(&self) -> impl Iterator<Item = Listed> + '_ {
        let WhatDiffers {
            placed,
            differing,
            added,
            ..
        } = &*self.differs;
        let entities = self
            .bench
            .document
            .as_ref()
            .map(|document| &document.scene().entities);
        let is_there = move |id: &Id| entities.is_some_and(|entities| entities.contains_key(id));

        let otherwise = differing.iter().map(move |(id, differs)| {
            let within = id.as_said_in(placed).unwrap_or_else(|| id.clone());

            Listed {
                said: format!("{within}: {}", in_a_few_words(differs)),
                names: within.to_string(),
                hint: format!("{id} differs from what the prefab says"),
                goes_to: is_there(id).then(|| id.clone()),
                pieces: vec![Piece::Entity(id.clone())],
            }
        });
        let added = added.iter().map(|id| Listed {
            said: format!("{id}: added"),
            names: id.to_string(),
            hint: format!("{id} is the scene's own; taking it back deletes it"),
            goes_to: Some(id.clone()),
            pieces: vec![Piece::Entity(id.clone())],
        });

        otherwise.chain(added)
    }

    pub fn rows(&self, ui: &mut Ui) -> Option<Pressed> {
        let is_the_whole = *self.id == self.differs.placed;
        let count = if is_the_whole {
            self.differs.differing.len() + self.differs.added.len()
        } else {
            0
        };
        let listed: Vec<Listed> = if is_the_whole {
            self.of_what_is_inside().take(MOST_ROWS).collect()
        } else {
            self.of_itself()
        };

        if listed.is_empty() {
            return None;
        }

        ui.label(RichText::new(DIFFERS).color(look::QUIET));

        let mut pressed = None;

        for one in &listed {
            pressed = one.show(ui).or(pressed);
        }

        if count > listed.len() {
            let rest = format!("and {} more", count - listed.len());

            ui.label(RichText::new(rest).color(look::QUIET));
        }

        pressed
    }
}
