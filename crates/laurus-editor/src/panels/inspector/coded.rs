use egui::{RichText, Ui};
use laurus_core::{Property, PropertyKind};
use laurus_runtime::Severity;
use laurus_scene::{Kind, Material, MaterialFile, Resolved, Value, Values, nodes::is_held};

use super::{Edited, label_in, lets_go};
use crate::{
    bench::{Ask, Bench},
    coding::Known,
    glyph::Icon,
    look,
};

pub const VALUES: &str = "values";
pub const LEAVES_IT_TO_THE_CODE: &str = "Take the value away";
const MOST_SAID: usize = 4;

pub struct Set {
    pub name: String,
    pub value: Option<Value>,
}

pub struct GivenTo<'a> {
    pub own: &'a MaterialFile,
    pub whole: &'a Resolved,
}

pub fn heeded_beside(material: &Material) -> Vec<&'static str> {
    ["after", crate::bench::CODE]
        .into_iter()
        .chain(material.said_though_worked_out_by_code())
        .collect()
}

fn usual_of(kind: &PropertyKind) -> Value {
    match kind {
        PropertyKind::Number { usual, .. } => Value::Number(f64::from(*usual)),
        PropertyKind::Colour { usual } => Value::Three(usual.map(f64::from)),
        PropertyKind::Switch { usual } => Value::Flag(*usual),
        PropertyKind::Picture { .. } => Value::Text(String::new()),
    }
}

fn edited_as(kind: &PropertyKind) -> (Kind, Option<[f64; 2]>) {
    match kind {
        PropertyKind::Number { least, most, .. } => {
            let limits = [f64::from(*least), f64::from(*most)];

            (Kind::number(limits[0], limits[1], ""), Some(limits))
        }

        PropertyKind::Colour { .. } => (Kind::Colour, None),
        PropertyKind::Switch { .. } => (Kind::Flag, None),
        PropertyKind::Picture { .. } => (Kind::Text, None),
    }
}

fn takes(kind: &PropertyKind) -> String {
    match kind {
        PropertyKind::Number { usual, least, most } => {
            format!("From {least} to {most}, {usual} unless it is set")
        }

        PropertyKind::Colour { usual: [r, g, b] } => {
            format!("A colour, linear, {r} {g} {b} unless it is set")
        }

        PropertyKind::Switch { usual: true } => "On unless it is set".to_owned(),
        PropertyKind::Switch { usual: false } => "Off unless it is set".to_owned(),
        PropertyKind::Picture { of } => format!("A picture of {}", of.name()),
    }
}

fn fits(value: &&Value, usual: &Value) -> bool {
    std::mem::discriminant(*value) == std::mem::discriminant(usual)
}

fn row(
    ui: &mut Ui,
    property: &Property,
    (own, whole): (&Values, &Values),
    bench: &Bench,
) -> Option<Set> {
    let usual = usual_of(&property.kind);
    let is_said = own.contains_key(&property.name);
    let value = whole
        .get(&property.name)
        .filter(|value| fits(value, &usual))
        .unwrap_or(&usual);

    let said = look::spoken(&property.name);
    let (kind, range) = edited_as(&property.kind);

    let edited = Edited {
        part: VALUES,
        name: &property.name,
        said: &said,
        kind,
        usual: range,
        whole: false,
    };

    ui.push_id((VALUES, property.name.as_str()), |ui| {
        ui.horizontal(|ui| {
            let named = label_in(ui, &said, if is_said { look::TEXT } else { look::QUIET });
            let across = named.rect.with_max_x(ui.max_rect().right());
            let named =
                named.on_hover_text(format!("{}\n\n{}", property.hint, takes(&property.kind)));

            let is_let_go =
                is_said && lets_go(ui, &said, named.rect, ui.rect_contains_pointer(across));
            let changed = edited.show(ui, value, bench);

            if is_let_go {
                return Some(None);
            }

            changed.map(Some)
        })
        .inner
    })
    .inner
    .map(|value| Set {
        name: property.name.clone(),
        value,
    })
}

fn is_heeded(name: &str, value: &Value, properties: &[Property]) -> bool {
    properties
        .iter()
        .any(|property| property.name == name && fits(&value, &usual_of(&property.kind)))
}

fn unheeded_row(ui: &mut Ui, name: &str) -> Option<Set> {
    let said = look::spoken(name);

    ui.push_id(("unheeded", name), |ui| {
        ui.horizontal(|ui| {
            label_in(ui, &said, look::WARNING)
                .on_hover_text("The code has no property of this name that takes such a value");

            look::icon_button(
                ui,
                Icon::Remove,
                &format!("{LEAVES_IT_TO_THE_CODE} of {said}"),
            )
            .on_hover_text(LEAVES_IT_TO_THE_CODE)
            .clicked()
        })
        .inner
    })
    .inner
    .then(|| Set {
        name: name.to_owned(),
        value: None,
    })
}

pub fn says_what_is_wrong(ui: &mut Ui, known: &Known, (opens, asks): (&Ask, &mut Vec<Ask>)) {
    for message in known.says.iter().take(MOST_SAID) {
        let colour = match message.severity {
            Severity::Error => look::WRONG,
            Severity::Warning => look::WARNING,
        };
        let said = RichText::new(message.to_string()).small().color(colour);

        if ui
            .add(egui::Label::new(said).wrap().sense(egui::Sense::click()))
            .on_hover_text(match opens {
                Ask::OpenNodes(_) => "Click to open the nodes",
                _ => "Click to open the code",
            })
            .clicked()
        {
            asks.push(opens.clone());
        }
    }

    if known.is_wrong() && known.worked.is_some() {
        ui.label(
            RichText::new("What it was before goes on being shown")
                .small()
                .color(look::QUIET),
        );
    }
}

pub fn rows(
    ui: &mut Ui,
    properties: &[Property],
    GivenTo { own, whole }: &GivenTo<'_>,
    bench: &Bench,
) -> Option<Set> {
    let mut set = None;

    ui.spacing_mut().item_spacing.y = look::SMALL;

    for property in properties
        .iter()
        .filter(|property| !is_held(&property.name) && property.shared.is_none())
    {
        set = row(ui, property, (own.values(), &whole.values), bench).or(set);
    }

    for (name, value) in own.values() {
        if !is_heeded(name, value, properties) {
            set = unheeded_row(ui, name).or(set);
        }
    }

    set
}
