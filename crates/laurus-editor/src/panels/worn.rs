use std::collections::BTreeSet;

use egui::{RichText, Ui};
use laurus_runtime::{FoundStyle, Sees, Style, Styles, Wears};
use laurus_scene::{Id, Part, Parts, Registered, Value};

use crate::{document::Document, glyph::Icon, look};

pub struct Worn<'a> {
    nearest_first: Vec<(Id, &'a Parts)>,
    lacks: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    GoesToTheStyle,
    LeavesItToTheStyle,
}

impl<'a> Worn<'a> {
    pub fn by(document: &'a Document, chosen: &BTreeSet<Id>) -> Option<Self> {
        let entities = &document.scene().entities;
        let only = chosen.first().filter(|_| chosen.len() == 1)?;

        let wears: Wears = entities.get(only)?.part()?;

        let styles = Styles::worn(
            &wears.style,
            Some(only),
            Sees::AsItIsMade,
            |asking, named| {
                let id = named
                    .may_mean_to(asking)
                    .find(|id| entities.contains_key(id))?;
                let style = entities.get(&id)?.part::<Style>();

                Some(FoundStyle {
                    of: id.clone(),
                    id: Some(id),
                    rests_on: style.as_ref().map(|style| style.rests_on.clone()),
                    otherwise: style.map(|style| style.otherwise),
                })
            },
        );

        Some(Self {
            nearest_first: styles
                .nearest_first
                .into_iter()
                .filter_map(|id| {
                    let parts = &entities.get(&id)?.parts;

                    Some((id, parts))
                })
                .collect(),
            lacks: styles
                .lacks
                .map(|(style, lacks)| format!("{style}, {lacks}. It is shown as written.")),
        })
    }

    pub fn gives(&self, part: &Registered, field: &str) -> Option<(&Id, Value)> {
        if !part.looks.contains(&field) {
            return None;
        }

        self.nearest_first.iter().find_map(|(id, parts)| {
            let table = parts.get(part.name)?;

            Some((
                id,
                table
                    .contains_key(field)
                    .then(|| part.within(table, field))??,
            ))
        })
    }

    pub fn says_what_it_lacks(&self, ui: &mut Ui, part: &str) {
        if let Some(lacks) = self.lacks.as_ref().filter(|_| part == Wears::NAME) {
            ui.label(RichText::new(lacks).small().color(look::WARNING));
        }
    }
}

pub fn button(ui: &mut Ui, field: &str, style: &Id, is_said_here: bool) -> Option<Pressed> {
    let (icon, named, says, pressed) = if is_said_here {
        (
            Icon::Remove,
            format!("Leave {field} to {style}"),
            format!("Said here. Leave it to {style}"),
            Pressed::LeavesItToTheStyle,
        )
    } else {
        (
            Icon::of_part(Style::NAME),
            format!("{field} from {style}"),
            format!("From {style}. Go to it"),
            Pressed::GoesToTheStyle,
        )
    };

    look::icon_button(ui, icon, &named)
        .on_hover_text(says)
        .clicked()
        .then_some(pressed)
}
