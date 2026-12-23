use egui::{Ui, collapsing_header::CollapsingState};
use laurus_scene::{Effect, Part as _, Value};

use super::{
    Edited,
    coded::{edited_as, takes},
    label, label_in, lets_go, subheading,
};
use crate::{bench::Bench, glyph::Icon, look, offering::Offer};

pub const WHAT_IT_OFFERS: &str = "What it offers";
pub const TAKES_IT_AWAY: &str = "Take away the value";
const IS_OF_ANOTHER_KIND: &str =
    "The value below it is of another kind, so the effect goes by what is usual";
const IS_OFFERED_NO_LONGER: &str = "The effect offers no value of this name any more";

pub struct Set {
    pub name: String,
    pub value: Option<Value>,
}

fn row(ui: &mut Ui, offer: &Offer, bench: &Bench) -> Option<Option<Value>> {
    let Offer {
        property,
        value,
        are_alike,
        is_said,
        is_of_another_kind,
    } = offer;
    let said = look::spoken(&property.name);
    let (kind, range) = edited_as(&property.kind);

    let edited = Edited {
        part: Effect::NAME,
        name: &property.name,
        said: &said,
        kind,
        usual: range,
        whole: false,
    };

    ui.horizontal(|ui| {
        let named = if *is_of_another_kind {
            label_in(ui, &said, look::WARNING).on_hover_text(IS_OF_ANOTHER_KIND)
        } else {
            label(ui, &said, *are_alike, *is_said)
        };
        let across = named.rect.with_max_x(ui.max_rect().right());
        let within = named.rect;

        named.on_hover_text(format!("{}\n\n{}", property.hint, takes(&property.kind)));

        let is_let_go = *is_said && lets_go(ui, &said, within, ui.rect_contains_pointer(across));
        let changed = edited.show(ui, value, bench);

        if is_let_go {
            return Some(None);
        }

        changed.map(Some)
    })
    .inner
}

fn is_taken_away(ui: &mut Ui, name: &str) -> bool {
    let said = look::spoken(name);

    ui.horizontal(|ui| {
        label_in(ui, &said, look::WARNING).on_hover_text(IS_OFFERED_NO_LONGER);

        look::icon_button(ui, Icon::Remove, &format!("{TAKES_IT_AWAY} {said}"))
            .on_hover_text(format!("{IS_OFFERED_NO_LONGER}. Take it away"))
            .clicked()
    })
    .inner
}

pub fn rows(ui: &mut Ui, bench: &Bench) -> Option<Set> {
    let offering = &bench.offering;

    if offering.is_nothing() {
        return None;
    }

    let id = ui.make_persistent_id(("group", Effect::NAME, WHAT_IT_OFFERS));
    let mut section = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let mut set = None;

    subheading(ui, &mut section, WHAT_IT_OFFERS);
    section.show_body_unindented(ui, |ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;

        for offer in &offering.offers {
            let name = &offer.property.name;
            let went = ui
                .push_id(("offered", name), |ui| row(ui, offer, bench))
                .inner;

            if let Some(value) = went {
                set = Some(Set {
                    name: name.clone(),
                    value,
                });
            }
        }

        for name in &offering.offered_no_longer {
            let goes = ui
                .push_id(("no longer", name), |ui| is_taken_away(ui, name))
                .inner;

            if goes {
                set = Some(Set {
                    name: name.clone(),
                    value: None,
                });
            }
        }
    });

    set
}
