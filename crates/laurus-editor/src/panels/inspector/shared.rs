use egui::{Id as Salt, RichText, ScrollArea, Ui};
use laurus_core::SharedKind;
use laurus_scene::{Kind, SharedIs, SharedValue, Value, may_name_a_shared_value};

use super::{
    headline_in,
    material::name_of,
    noded::{NODE, Row},
    picker, within,
};
use crate::{
    bench::{Ask, Bench},
    glyph::Icon,
    look::{self, Blank},
    panels::canvas::side::{choose, name_row, row},
};

pub const TITLE: &str = "Shared values";
pub const CLOSES_THEM: &str = "Close the shared values";
pub const FINDS_THEM: &str = "Show their file among the files";
pub const ADDS_ONE: &str = "Add a shared value";
pub const REMOVES_IT: &str = "Remove the value";
pub const IS_HELD: &str = "Has a range";
pub const ALTERS_LIGHT: &str = "Alters light";
const WHAT_THEY_ARE: &str = "Each is read by its name by any material of nodes or of code, and changed here for all of them at once. A script, a cutscene or a part called sets gives one another value while a game plays.";
const WHAT_ALTERS_LIGHT: &str = "Off where nothing is lit otherwise by it: the light gathered so far is kept as it changes, which costs nothing.";
const FARTHEST: f64 = 1e9;
const LABEL_SHARE: f32 = 0.36;
const WIDEST_LABEL: f32 = 112.0;

enum Asks {
    Is { value: SharedValue, by_hand: bool },
    Called(String),
    Goes,
}

#[derive(Clone, Default)]
struct OpensOn(Option<String>);

pub fn opens_with(name: &str) -> String {
    format!("What {name} is")
}

const fn icon_of(kind: SharedKind) -> Icon {
    match kind {
        SharedKind::Number => Icon::Adjust,
        SharedKind::Colour => Icon::Paint,
        SharedKind::Switch => Icon::Check,
    }
}

const fn number(limits: [f64; 2]) -> Kind {
    Kind::number(limits[0], limits[1], "")
}

fn of_the_value(ui: &mut Ui, bench: &Bench, name: &str, value: &SharedValue) -> Option<SharedIs> {
    let (kind, usual) = match &value.is {
        SharedIs::Number { least, most, .. } => (
            number([least.unwrap_or(-FARTHEST), most.unwrap_or(FARTHEST)]),
            least.zip(*most).map(|(least, most)| [least, most]),
        ),
        SharedIs::Colour(_) => (Kind::Colour, None),
        SharedIs::Switch(_) => (Kind::Flag, None),
    };

    let shown = Row {
        part: NODE,
        name,
        said: name,
        kind,
        usual,
        is_whole: false,
    };

    match (shown.show(ui, &value.is.usual(), bench)?, &value.is) {
        (Value::Number(usual), SharedIs::Number { least, most, .. }) => Some(SharedIs::Number {
            usual,
            least: *least,
            most: *most,
        }),
        (Value::Three(three), _) => Some(SharedIs::Colour(three)),
        (Value::Flag(is_on), _) => Some(SharedIs::Switch(is_on)),
        _ => None,
    }
}

fn a_number(ui: &mut Ui, bench: &Bench, said: &str, wide: f32, held: f64) -> Option<f64> {
    row(ui, said, wide, |ui| {
        let shown = Row {
            part: NODE,
            name: said,
            said,
            kind: number([-FARTHEST, FARTHEST]),
            usual: None,
            is_whole: false,
        };

        shown.show(ui, &Value::Number(held), bench)
    })
    .and_then(|value| match value {
        Value::Number(number) => Some(number),
        _ => None,
    })
}

fn of_its_range(ui: &mut Ui, bench: &Bench, is: &SharedIs, wide: f32) -> Option<SharedIs> {
    let SharedIs::Number { usual, least, most } = *is else {
        return None;
    };

    let mut is_held = least.is_some() || most.is_some();

    let is_turned = row(ui, IS_HELD, wide, |ui| {
        look::switch(ui, &mut is_held, IS_HELD).changed()
    });

    if is_turned {
        return Some(SharedIs::Number {
            usual,
            least: is_held.then(|| usual.min(0.0)),
            most: is_held.then(|| usual.max(1.0)),
        });
    }

    let ends = [("From", least), ("To", most)].map(|(said, end)| {
        let end = end?;

        a_number(ui, bench, said, wide, end)
    });
    let [least, most] = match ends {
        [Some(least), _] => [Some(least), most],
        [None, Some(most)] => [least, Some(most)],
        [None, None] => return None,
    };
    let is_a_range = least.zip(most).is_none_or(|(least, most)| least < most);

    is_a_range.then(|| {
        let usual = least.map_or(usual, |least| usual.max(least));

        SharedIs::Number {
            usual: most.map_or(usual, |most| usual.min(most)),
            least,
            most,
        }
    })
}

fn of_what_it_is(
    ui: &mut Ui,
    bench: &Bench,
    (name, value): (&str, &SharedValue),
    wide: f32,
) -> Option<Asks> {
    let mut asks = None;

    let mut becomes = |is: SharedIs, by_hand: bool| {
        asks = Some(Asks::Is {
            value: SharedValue {
                is,
                ..value.clone()
            },
            by_hand,
        });
    };

    row(ui, "Is", wide, |ui| {
        let held = value.is.kind();
        let mut chosen = held.name().to_owned();
        let choices = SharedKind::ALL.map(SharedKind::name);

        let response = choose(ui, "what it is", &mut chosen, &choices, "");

        look::named_as(ui, &response, egui::Role::ComboBox, &opens_with(name));

        if response.changed()
            && let Some(kind) = SharedKind::named(&chosen).filter(|kind| *kind != held)
        {
            becomes(SharedIs::beginning_as(kind), false);
        }
    });

    if let Some(is) = of_its_range(ui, bench, &value.is, wide) {
        becomes(is, true);
    }

    let hint = row(ui, "Hint", wide, |ui| {
        let shown = Row {
            part: NODE,
            name: "hint",
            said: "Hint",
            kind: Kind::Text,
            usual: None,
            is_whole: false,
        };

        shown.show(ui, &Value::Text(value.hint.clone()), bench)
    });

    let mut lights = value.lights;

    let is_turned = row(ui, ALTERS_LIGHT, wide, |ui| {
        look::switch(ui, &mut lights, ALTERS_LIGHT)
            .on_hover_text(WHAT_ALTERS_LIGHT)
            .changed()
    });

    if let Some(Value::Text(hint)) = hint {
        asks = Some(Asks::Is {
            value: SharedValue {
                hint,
                ..value.clone()
            },
            by_hand: false,
        });
    }

    if is_turned {
        asks = Some(Asks::Is {
            value: SharedValue {
                lights,
                ..value.clone()
            },
            by_hand: false,
        });
    }

    asks
}

fn one(
    ui: &mut Ui,
    bench: &Bench,
    (name, value): (&str, &SharedValue),
    is_free: impl Fn(&str) -> bool,
    opens_on: &mut Option<String>,
) -> Option<Asks> {
    let is_open = opens_on.as_deref() == Some(name);
    let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);

    let changed = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = look::GAP;

            let (label, response) =
                ui.allocate_exact_size(egui::vec2(wide, look::CONTROL), egui::Sense::hover());

            look::name(ui, label, name, look::TEXT);
            response.on_hover_text(if value.hint.is_empty() {
                name
            } else {
                &value.hint
            });

            let icon = icon_of(value.is.kind());

            if look::icon_toggle(ui, icon, &opens_with(name), is_open)
                .on_hover_text(opens_with(name))
                .clicked()
            {
                *opens_on = (!is_open).then(|| name.to_owned());
            }

            of_the_value(ui, bench, name, value)
        })
        .inner;
    let mut asks = changed.map(|is| Asks::Is {
        value: SharedValue {
            is,
            ..value.clone()
        },
        by_hand: true,
    });

    if !is_open {
        return asks;
    }

    ui.indent(name, |ui| {
        let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);

        let anew = name_row(
            ui,
            Salt::unique("name of a shared value").with(name),
            wide,
            name,
            |typed| {
                if !may_name_a_shared_value(typed) {
                    Some("Letters, digits, dashes and underscores, a letter first".to_owned())
                } else if typed != name && !is_free(typed) {
                    Some("Another value is called that".to_owned())
                } else {
                    None
                }
            },
        );

        if let Some(asked) = of_what_it_is(ui, bench, (name, value), wide) {
            asks = Some(asked);
        }

        if let Some(anew) = anew {
            *opens_on = Some(anew.clone());
            asks = Some(Asks::Called(anew));
        }

        if ui.button((Icon::Delete.atom(), REMOVES_IT)).clicked() {
            asks = Some(Asks::Goes);
        }
    });

    asks
}

fn heading(ui: &mut Ui, file: &str) -> [bool; 2] {
    let row = ui.available_rect_before_wrap();
    let row = row.with_max_y(row.top() + look::SECTION);
    let buttons = row.with_min_x(row.right() - 2.0 * look::CONTROL - look::TIGHT);

    headline_in(
        ui,
        ui.available_width() - buttons.width() - look::SMALL,
        Icon::Adjust,
        TITLE,
    );

    let pressed = ui
        .scope_builder(
            egui::UiBuilder::new()
                .max_rect(buttons)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                [(Icon::Folder, FINDS_THEM), (Icon::Remove, CLOSES_THEM)].map(|(icon, said)| {
                    look::icon_button(ui, icon, said)
                        .on_hover_text(said)
                        .clicked()
                })
            },
        )
        .inner;

    ui.add(egui::Label::new(RichText::new(file).small().color(look::QUIET)).truncate())
        .on_hover_text(name_of(file));

    pressed
}

fn adds(ui: &mut Ui) -> Option<SharedKind> {
    let mut adds = None;

    ui.menu_button((Icon::Add.atom(), ADDS_ONE), |ui| {
        for kind in SharedKind::ALL {
            let said = look::spoken(kind.name());

            if ui.button((icon_of(kind).atom(), said)).clicked() {
                adds = Some(kind);
                ui.close();
            }
        }
    });

    adds
}

pub fn show(ui: &mut Ui, bench: &mut Bench) {
    let there = bench
        .stands_of_what_is_shared()
        .zip(bench.what_is_shared().cloned());

    let Some((stands, says)) = there else {
        look::blank(
            ui,
            Blank {
                icon: Some(Icon::Adjust),
                title: "The shared values are gone",
                line: "The project names no file of them, or it is no longer here",
            },
            |_| (),
        );

        return;
    };

    let salt = Salt::unique("the shared value that is open");
    let mut opens_on = ui
        .data(|data| data.get_temp::<OpensOn>(salt))
        .unwrap_or_default()
        .0;
    let mut asked = None;
    let mut added = None;
    let mut pressed = [false; 2];

    ui.spacing_mut().scroll.floating_allocated_width = 0.0;

    ScrollArea::vertical()
        .id_salt("shared values")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            within(ui, look::GAP, |ui| {
                ui.spacing_mut().item_spacing.y = look::SMALL;
                pressed = heading(ui, &stands.file);
                ui.label(RichText::new(WHAT_THEY_ARE).small().color(look::QUIET));
            });

            within(ui, look::PAD, |ui| {
                ui.spacing_mut().item_spacing.y = look::SMALL;

                for (name, value) in says.values() {
                    let asks = ui
                        .push_id(("shared", name), |ui| {
                            let is_free = |other: &str| says.get(other).is_none();

                            one(ui, bench, (name, value), is_free, &mut opens_on)
                        })
                        .inner;

                    asked = asks.map(|asks| (name.to_owned(), asks)).or(asked.take());
                }

                ui.add_space(look::SMALL);
                added = adds(ui);
            });
        });

    let hand = bench.hand();

    bench.picks = None;

    match asked {
        Some((name, Asks::Is { value, by_hand })) => {
            bench.has_a_shared_value_be(&name, value, by_hand.then_some(hand));
        }

        Some((name, Asks::Called(anew))) => {
            bench.calls_a_shared_value(&name, &anew);
        }

        Some((name, Asks::Goes)) => {
            bench.removes_a_shared_value(&name);
            opens_on = None;
        }

        None => {}
    }

    if let Some(kind) = added {
        opens_on = bench.adds_a_shared_value(kind).or(opens_on);
    }

    ui.data_mut(|data| data.insert_temp(salt, OpensOn(opens_on)));

    if picker::is_given_up(ui.ctx())
        && let Some(document) = &mut bench.document
    {
        document.takes_back(hand);
    }

    match pressed {
        [true, _] => bench.asks.push(Ask::Reveal(stands.file)),
        [_, true] => bench.closes_what_is_shared(),
        _ => {}
    }
}
