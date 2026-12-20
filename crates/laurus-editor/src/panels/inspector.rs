use std::collections::{BTreeMap, BTreeSet};

use egui::{
    Atom, Button, Color32, ComboBox, DragValue, Id as Salt, Rect, RichText, ScrollArea, Sense,
    TextEdit, Ui, collapsing_header::CollapsingState, vec2,
};
use laurus_scene::{Field, Id, Kind, Parts, Registered, Value, Written};

use crate::{
    bench::{Bench, FieldOfAFile},
    bringing::Carried,
    document::{Beside, Document, Unfit},
    files::{Found, Kind as FileKind},
    glyph::{self, Icon},
    look,
    moving::{MOTION, Preview},
    panels::{
        beside::{self, InTheGame, Keeps, value_row},
        picker,
        tree::glyph_of,
        viewport::Sight,
    },
};

const LABEL_SHARE: f32 = 0.36;
const WIDEST_LABEL: f32 = 152.0;
const NARROWEST_AXIS: f32 = 52.0;
const FILE: &str = "file";
const SCRIPT: &str = "script";
const FARTHEST: f64 = 1e7;
const THINNEST: f64 = 1e-4;
const NAMES_BEFORE_THEY_ARE_COUNTED: usize = 4;
const AXES: [&str; 3] = ["X", "Y", "Z"];
const DIGITS_SHOWN: usize = 4;

struct Change {
    part: &'static str,
    field: String,
    value: Value,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Given {
    ByTheScene { alike: bool },
    ByTheScript,
    ToNoOne,
}

struct Shown<'a> {
    registered: &'a Registered,
    tables: Vec<&'a Parts>,
}

impl Shown<'_> {
    fn value(&self, field: &str) -> Option<(Value, bool)> {
        let mut values = self.tables.iter().filter_map(|parts| {
            self.registered
                .within(parts.get(self.registered.name)?, field)
        });

        let first = values.next()?;
        let alike = values.all(|value| value == first);

        Some((first, alike))
    }

    fn takes_only_whole_numbers(&self, field: &str) -> bool {
        let Some(table) = self
            .tables
            .first()
            .and_then(|parts| parts.get(self.registered.name))
        else {
            return false;
        };
        let half = |whole: f64| Value::Number(whole + 0.5);

        self.registered.with(table, field, &half(1.0)).is_err()
            && self
                .registered
                .with(table, field, &Value::Number(1.0))
                .is_ok()
    }

    fn variables(&self) -> Vec<String> {
        let known = |name: &String| {
            self.registered
                .fields
                .iter()
                .any(|field| field.name == name)
        };

        self.tables
            .first()
            .and_then(|parts| parts.get(self.registered.name))
            .into_iter()
            .flat_map(|table| table.keys())
            .filter(|name| !known(name))
            .cloned()
            .collect()
    }
}

pub fn show(ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
    if bench.chosen.is_empty() {
        bench.looks_for_what_the_game_made(sight.map(|sight| sight.stage));
    }

    let Some(document) = &bench.document else {
        look::empty(ui, "No scene open", "Open a scene with Ctrl+O");

        return;
    };

    let tables: Vec<&Parts> = if bench.chosen.is_empty() {
        vec![&document.scene().whole]
    } else {
        bench
            .chosen
            .iter()
            .filter_map(|id| Some(&document.scene().entities.get(id)?.parts))
            .collect()
    };
    let shared: Vec<&Registered> = document
        .registry()
        .parts()
        .filter(|part| tables.iter().all(|parts| parts.contains_key(part.name)))
        .collect();

    let stage = sight.map(|sight| sight.stage);
    let in_the_game = InTheGame::of(bench, stage);
    let mut kept = None;
    let mut headed = Headed::default();
    let mut change = None;
    let mut removed = None;
    let mut added = None;
    let mut preview = bench.preview.clone();

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        headed = heading(ui, document, &bench.chosen, bench.foremost.as_ref());
        kept = beside::heading(ui, &in_the_game);

        ui.add_space(look::GAP);

        for registered in &shared {
            let shown = Shown {
                registered,
                tables: tables.clone(),
            };
            let id = ui.make_persistent_id(("part", registered.name));
            let mut section = CollapsingState::load_with_default_open(ui.ctx(), id, true);

            ui.horizontal(|ui| {
                let icon = if section.is_open() {
                    Icon::Open
                } else {
                    Icon::Closed
                };
                let title = RichText::new(look::spoken(registered.name)).strong();
                let width = ui.available_width() - look::SECTION;

                ui.spacing_mut().item_spacing.x = 0.0;
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;

                let header = Button::new((icon.atom(), title, Atom::grow()))
                    .corner_radius(egui::CornerRadius {
                        ne: 0,
                        se: 0,
                        ..look::ROUND
                    })
                    .min_size(vec2(width.max(0.0), look::SECTION))
                    .truncate();

                if ui.add(header).clicked() {
                    section.toggle(ui);
                }

                ui.visuals_mut().widgets.hovered.fg_stroke.color = look::WRONG;
                ui.visuals_mut().widgets.inactive.fg_stroke.color = look::QUIET;

                if ui
                    .add(
                        Button::new(RichText::new(glyph::REMOVE).heading())
                            .corner_radius(egui::CornerRadius {
                                nw: 0,
                                sw: 0,
                                ..look::ROUND
                            })
                            .min_size(egui::Vec2::splat(look::SECTION)),
                    )
                    .on_hover_text(format!("Remove {}", registered.name))
                    .clicked()
                {
                    removed = Some(registered.name);
                }
            });

            section.show_body_unindented(ui, |ui| {
                ui.add_space(look::TIGHT);

                if let Some(beside) = in_the_game.here() {
                    let keeps = beside::part_row(ui, beside, registered);

                    kept = keeps.or(kept.take());
                }

                let mut playing = in_the_game
                    .here()
                    .map(|beside| Playing { beside, kept: None });

                if let Some(made) = fields(ui, &shown, bench, playing.as_mut()) {
                    change = Some(made);
                }

                if let Some(written) = playing.and_then(|playing| playing.kept) {
                    kept = Some(Keeps::This(written));
                }

                if registered.name == MOTION {
                    played_here(ui, bench, document, &mut preview);
                }

                ui.add_space(look::GAP);
            });
        }

        if let Some(beside) = in_the_game.here() {
            let keeps = beside::added_rows(ui, beside);

            kept = keeps.or(kept.take());
        }

        ui.menu_button((Icon::Add.atom(), "Add a part"), |ui| {
            let of_the_whole = ["sky", "clouds", "fog", "wind"];

            for part in document.registry().parts() {
                let fits = of_the_whole.contains(&part.name) == bench.chosen.is_empty();
                let is_there = shared.iter().any(|there| there.name == part.name);

                if fits && !is_there && ui.button(look::spoken(part.name)).clicked() {
                    added = Some(part.name);
                }
            }
        });

        let unknown: BTreeSet<&String> = tables
            .iter()
            .flat_map(|parts| parts.keys())
            .filter(|name| document.registry().part(name).is_none())
            .collect();

        for name in unknown {
            ui.label(
                RichText::new(format!(
                    "{name}: no part of this build; it is kept as it is"
                ))
                .color(look::QUIET),
            );
        }

        if bench.chosen.is_empty() {
            let keeps = beside::made_by_the_game(ui, &bench.made);

            kept = keeps.or(kept.take());
        }
    });

    bench.preview = preview;
    bench.picks = None;

    if let Some(DroppedOn(Some(into))) = ui.data_mut(|data| data.remove_temp(Salt::NULL))
        && let Some(dropped) = bench.bringing.carried.dropped.take()
    {
        bench.brings_into_a_field(dropped, into);

        return;
    }

    if let (Some(kept), Some(stage)) = (kept, stage) {
        bench.keeps(kept, stage);

        return;
    }

    let hand = bench.hand();
    let Some(document) = &mut bench.document else {
        return;
    };

    if let (Some(name), Some(id)) = (headed.named, &bench.foremost) {
        document.rename(id, &name, hand);
    }

    if let Some(Change { part, field, value }) = change {
        document.set(&bench.chosen, part, &field, &value, Some(hand));
    }

    if picker::is_given_up(ui.ctx()) {
        document.takes_back(hand);
    }

    if let Some(part) = removed {
        document.take_part(&bench.chosen, part);
    }

    if let Some(part) = added {
        document.put_part(&bench.chosen, part);
    }

    if let (Some(anew), Some(id)) = (headed.called, bench.foremost.clone()) {
        bench.calls(&id, &anew, stage);
    }
}

struct Playing<'a> {
    beside: &'a Beside,
    kept: Option<Written>,
}

impl Playing<'_> {
    fn field(&mut self, ui: &mut Ui, part: &Registered, field: &Field) {
        if let Some(value) = self.beside.field(part, field.name)
            && value_row(ui, &value, field.kind)
        {
            self.kept = self.beside.with_the_field(part, field.name, &value);
        }
    }

    fn variable(&mut self, ui: &mut Ui, part: &Registered, name: &str, shown: &Value) {
        if part.name == SCRIPT
            && let Some(value) = self.beside.variables.get(name)
            && value != shown
            && value_row(ui, value, kind_of(value))
        {
            self.kept = self.beside.with_the_field(part, name, value);
        }
    }
}

#[derive(Default)]
struct Headed {
    named: Option<String>,
    called: Option<Id>,
}

fn heading(
    ui: &mut Ui,
    document: &Document,
    chosen: &BTreeSet<Id>,
    foremost: Option<&Id>,
) -> Headed {
    let Some(foremost) = foremost else {
        ui.heading("Scene settings");
        ui.label(RichText::new("Select an entity to inspect its parts.").color(look::QUIET));

        return Headed::default();
    };

    if chosen.len() > 1 {
        ui.heading(format!("{} selected", chosen.len()));

        let named: Vec<&str> = chosen
            .iter()
            .take(NAMES_BEFORE_THEY_ARE_COUNTED)
            .map(Id::as_str)
            .collect();
        let rest = chosen.len() - named.len();
        let more = if rest > 0 {
            format!(" and {rest} more")
        } else {
            String::new()
        };

        ui.label(RichText::new(format!("{}{more}", named.join(", "))).color(look::QUIET));

        return Headed::default();
    }

    let Some(written) = document.scene().entities.get(foremost) else {
        return Headed::default();
    };
    let mut name = written.name.clone().unwrap_or_default();

    let edited = ui
        .scope(|ui| {
            ui.visuals_mut().weak_text_color = Some(look::TEXT);

            ui.add(
                TextEdit::singleline(&mut name)
                    .prefix(glyph_of(written).atom())
                    .hint_text(RichText::new(foremost.as_str()).heading())
                    .font(egui::TextStyle::Heading)
                    .min_size(vec2(0.0, look::SECTION))
                    .desired_width(f32::INFINITY),
            )
            .on_hover_text(format!("Entity name\nID   {foremost}"))
        })
        .inner;

    let called = id_row(ui, document, foremost);

    if let Some(parent) = &written.parent {
        ui.label(
            RichText::new(format!("Parent   {parent}"))
                .small()
                .color(look::QUIET),
        );
    }

    if let Some(from) = &written.from {
        ui.label(
            RichText::new(format!("Source   {from}"))
                .small()
                .color(look::QUIET),
        );
    }

    Headed {
        named: edited.changed().then_some(name),
        called,
    }
}

fn id_row(ui: &mut Ui, document: &Document, id: &Id) -> Option<Id> {
    let salt = Salt::unique("called").with(id);
    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| id.to_string());

    let fits = document.may_be_called(id, &typed);

    if let Err(given @ Unfit::GivenByItsPrefab { .. }) = &fits {
        ui.label(
            RichText::new(format!("ID   {id}"))
                .monospace()
                .color(look::QUIET),
        )
        .on_hover_text(given.to_string());

        return None;
    }

    let response = ui
        .horizontal(|ui| {
            label_in(ui, "ID", look::QUIET)
                .on_hover_text("What scripts and other entities name it by");

            let colour = match &fits {
                Err(_) => Some(look::WRONG),
                Ok(anew) => (anew != id).then_some(look::HIGHLIGHT),
            };

            ui.add(
                TextEdit::singleline(&mut typed)
                    .font(egui::TextStyle::Monospace)
                    .text_color_opt(colour)
                    .desired_width(f32::INFINITY),
            )
        })
        .inner;

    if let Err(unfit) = &fits {
        ui.label(RichText::new(unfit.to_string()).small().color(look::WRONG));
    }

    let (is_given_up, is_given) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.key_pressed(egui::Key::Enter),
        )
    });

    if response.lost_focus() && is_given && fits.is_err() {
        response.request_focus();
    } else if !response.has_focus() {
        ui.data_mut(|data| data.remove_temp::<String>(salt));

        return document
            .may_be_called(id, &typed)
            .ok()
            .filter(|anew| response.lost_focus() && !is_given_up && anew != id);
    }

    ui.data_mut(|data| data.insert_temp(salt, typed));

    None
}

fn played_here(ui: &mut Ui, bench: &Bench, document: &Document, preview: &mut Option<Preview>) {
    let Some((of, lasts)) = bench.moves.whose().zip(bench.moves.lasts(document)) else {
        return;
    };

    if bench.plays {
        return;
    }

    ui.horizontal(|ui| {
        let plays = preview.as_ref().is_some_and(|preview| preview.plays);
        let (glyph, said) = if plays {
            (glyph::PAUSE, "Hold it here")
        } else {
            (glyph::PLAY, "Play it here, without a game")
        };
        let mut seconds = preview.as_ref().map_or(0.0, |preview| preview.seconds);

        let is_turned = ui.button(glyph).on_hover_text(said).clicked();
        let is_drawn = ui
            .add(egui::Slider::new(&mut seconds, 0.0..=lasts).suffix(" s"))
            .changed();

        if is_turned || is_drawn {
            *preview = Some(Preview {
                of: of.clone(),
                seconds,
                plays: is_turned && !plays,
            });
        }

        if preview.is_some()
            && ui
                .button(glyph::REMOVE)
                .on_hover_text("Show the moment it begins at")
                .clicked()
        {
            *preview = None;
        }
    });
}

fn fields(
    ui: &mut Ui,
    shown: &Shown<'_>,
    bench: &Bench,
    mut playing: Option<&mut Playing<'_>>,
) -> Option<Change> {
    ui.visuals_mut().widgets.inactive.weak_bg_fill = look::INPUT;
    ui.visuals_mut().widgets.inactive.bg_stroke = look::stroke(look::LINE);

    let mut change = None;
    let part = shown.registered.name;

    for field in shown.registered.fields {
        let Some((value, alike)) = shown.value(field.name) else {
            continue;
        };
        let whole =
            matches!(field.kind, Kind::Number { .. }) && shown.takes_only_whole_numbers(field.name);

        if let Some(value) = row(ui, part, field, &value, alike, whole, bench) {
            change = Some(Change {
                part,
                field: field.name.to_owned(),
                value,
            });
        }

        if let Some(playing) = &mut playing {
            playing.field(ui, shown.registered, field);
        }
    }

    let offered = bench.offers(part);
    let given = shown.variables();
    let known = |name: &str| offered.iter().any(|(offered, _)| offered == name);

    for (name, first) in offered {
        let (value, given) = match shown.value(name) {
            Some((value, alike)) if given.contains(name) => (value, Given::ByTheScene { alike }),
            _ => (first.clone(), Given::ByTheScript),
        };

        let row = variable_row(ui, (part, name), &value, given, bench);

        if let Some(playing) = &mut playing {
            playing.variable(ui, shown.registered, name, &value);
        }

        if let Some(value) = row {
            change = Some(Change {
                part,
                field: name.clone(),
                value,
            });
        }
    }

    for variable in given.into_iter().filter(|name| !known(name)) {
        let Some((value, alike)) = shown.value(&variable) else {
            continue;
        };

        if let Some(value) = variable_row(
            ui,
            (part, &variable),
            &value,
            if offered.is_empty() {
                Given::ByTheScene { alike }
            } else {
                Given::ToNoOne
            },
            bench,
        ) {
            change = Some(Change {
                part,
                field: variable,
                value,
            });
        }
    }

    change
}

pub fn width_of_a_label(ui: &Ui) -> f32 {
    (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL)
}

fn label(ui: &mut Ui, name: &str, alike: bool) -> egui::Response {
    let colour = if alike { look::QUIET } else { look::WARNING };
    let response = label_in(ui, name, colour);

    if alike {
        response
    } else {
        response.on_hover_text("Not the same in all that is chosen")
    }
}

fn label_in(ui: &mut Ui, name: &str, colour: Color32) -> egui::Response {
    let width = width_of_a_label(ui);
    let galley = ui.painter().layout(
        look::spoken(name),
        egui::TextStyle::Body.resolve(ui.style()),
        colour,
        width,
    );

    let (rect, response) = ui.allocate_exact_size(
        vec2(width, look::CONTROL.max(galley.size().y)),
        Sense::hover(),
    );
    let start = egui::Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;

    ui.painter().galley(start, galley, colour);
    response
}

fn row(
    ui: &mut Ui,
    part: &str,
    field: &Field,
    value: &Value,
    alike: bool,
    whole: bool,
    bench: &Bench,
) -> Option<Value> {
    ui.push_id((part, field.name), |ui| {
        ui.horizontal(|ui| {
            label(ui, field.name, alike).on_hover_text(field.kind.to_string());

            if !field.may_be_nothing {
                return edited(ui, part, field.name, field.kind, value, whole, bench);
            }

            let mut is_said = *value != Value::Nothing;

            if look::checkbox(ui, &mut is_said, "")
                .on_hover_text("Override the default")
                .changed()
            {
                return Some(if is_said {
                    unsaid(field.kind)
                } else {
                    Value::Nothing
                });
            }

            if is_said {
                edited(ui, part, field.name, field.kind, value, whole, bench)
            } else {
                ui.label(RichText::new("Default").color(look::DIM));

                None
            }
        })
        .inner
    })
    .inner
}

fn variable_row(
    ui: &mut Ui,
    (part, name): (&str, &str),
    value: &Value,
    given: Given,
    bench: &Bench,
) -> Option<Value> {
    if *value == Value::Nothing {
        return None;
    }

    let kind = kind_of(value);

    ui.push_id((part, name), |ui| {
        ui.horizontal(|ui| {
            match given {
                Given::ByTheScene { alike } => label(ui, name, alike),

                Given::ByTheScript => {
                    label_in(ui, name, look::DIM).on_hover_text("As the script has it")
                }

                Given::ToNoOne => label_in(ui, name, look::WARNING)
                    .on_hover_text("The script has no variable of this name"),
            };

            if given == Given::ByTheScript {
                return edited(ui, part, name, kind, value, false, bench);
            }

            if ui
                .small_button(glyph::REMOVE)
                .on_hover_text("Leave it to the script")
                .clicked()
            {
                return Some(Value::Nothing);
            }

            edited(ui, part, name, kind, value, false, bench)
        })
        .inner
    })
    .inner
}

const fn kind_of(value: &Value) -> Kind {
    match value {
        Value::Flag(_) => Kind::Flag,
        Value::Number(_) => Kind::number(-1e12, 1e12, ""),
        Value::Three(_) => Kind::Place,
        Value::Nothing | Value::Text(_) => Kind::Text,
    }
}

fn unsaid(kind: Kind) -> Value {
    match kind {
        Kind::Flag => Value::Flag(true),

        Kind::Number { least, most, .. } if least > 0.0 => {
            Value::Number((least * most).sqrt().round().clamp(least, most))
        }

        Kind::Number { least, most, .. } => Value::Number(0.0_f64.clamp(least, most)),
        Kind::Place => Value::Three([0.0; 3]),
        Kind::Size | Kind::Colour => Value::Three([1.0; 3]),
        Kind::Text | Kind::Entity => Value::Text(String::new()),
        Kind::OneOf(choices) => Value::Text(choices.first().copied().unwrap_or("").to_owned()),
    }
}

fn speed_at(number: f64, least: f64, most: f64) -> f64 {
    let by_range = (most - least) / 400.0;
    let by_size = number.abs() * 0.01;

    by_size.max(0.005).min(by_range)
}

fn said(ui: &Ui, number: f64) -> String {
    ui.style().number_formatter.format(number, 0..=DIGITS_SHOWN)
}

fn number<'a>(number: &'a mut f64, least: f64, most: f64, unit: &str) -> DragValue<'a> {
    let spaced = if unit.is_empty() || unit == "°" || unit == "×" {
        unit.to_owned()
    } else {
        format!(" {unit}")
    };

    let speed = speed_at(*number, least, most);

    DragValue::new(number)
        .speed(speed)
        .range(least..=most)
        .max_decimals(4)
        .suffix(spaced)
        .update_while_editing(false)
}

pub fn three(
    ui: &mut Ui,
    held: [f64; 3],
    [least, most]: [f64; 2],
    names: [&str; 3],
) -> Option<[f64; 3]> {
    let mut three = held;
    let each = (ui.available_width() - 2.0 * look::SMALL) / 3.0;
    let stacked = each < NARROWEST_AXIS
        || held.iter().any(|value| {
            let text = said(ui, *value);
            let font = ui.style().drag_value_text_style.resolve(ui.style());

            ui.painter().layout_no_wrap(text, font, look::TEXT).size().x + 2.0 * look::SMALL > each
        });

    ui.spacing_mut().item_spacing.x = look::SMALL;
    ui.spacing_mut().button_padding.x = look::SMALL;

    let draw = |ui: &mut Ui| {
        let width = if stacked { ui.available_width() } else { each };

        for (axis, part) in three.iter_mut().enumerate() {
            let before = *part;
            let speed = (part.abs() * 0.002).clamp(0.005, 1.0);
            let response = ui.add_sized(
                vec2(width, look::CONTROL),
                DragValue::new(part)
                    .min_size(vec2(width, look::CONTROL))
                    .clip_text(true)
                    .speed(speed)
                    .range(least..=most)
                    .max_decimals(DIGITS_SHOWN)
                    .update_while_editing(false),
            );

            if said(ui, *part) == said(ui, before) {
                *part = before;
            }

            let response = response.on_hover_text(format!("{}   {part}", names[axis]));
            let line = response.rect;

            ui.painter().line_segment(
                [
                    line.left_top() + vec2(look::TIGHT, look::SMALL),
                    line.left_bottom() + vec2(look::TIGHT, -look::SMALL),
                ],
                egui::Stroke::new(look::RULE, look::AXES[axis]),
            );
        }

        (three != held).then_some(three)
    };

    if stacked {
        ui.vertical(draw).inner
    } else {
        ui.horizontal(draw).inner
    }
}

fn edited(
    ui: &mut Ui,
    part: &str,
    name: &str,
    kind: Kind,
    value: &Value,
    whole: bool,
    bench: &Bench,
) -> Option<Value> {
    match (kind, value) {
        (Kind::Flag, Value::Flag(flag)) => {
            let mut flag = *flag;

            look::checkbox(ui, &mut flag, "")
                .changed()
                .then_some(Value::Flag(flag))
        }

        (Kind::Number { least, most, unit }, Value::Number(held)) => {
            let mut held = *held;
            let wide = vec2(ui.available_width(), look::CONTROL);
            let drag = number(&mut held, least, most, unit);
            let drag = if whole {
                drag.speed(0.05).max_decimals(0)
            } else {
                drag
            };

            ui.add(drag.min_size(wide).clip_text(true))
                .changed()
                .then_some(Value::Number(if whole { held.round() } else { held }))
        }

        (Kind::Place, Value::Three(held)) => {
            three(ui, *held, [-FARTHEST, FARTHEST], AXES).map(Value::Three)
        }

        (Kind::Size, Value::Three(held)) => {
            three(ui, *held, [THINNEST, FARTHEST], AXES).map(Value::Three)
        }

        (Kind::Colour, Value::Three(held)) => {
            let opens = bench
                .picks
                .as_ref()
                .is_some_and(|picks| picks.0 == part && picks.1 == name);
            let picked = picker::show(ui, *held, &bench.display, opens);

            let channels = held.map(|part| format!("{part:.2}")).join("  ");

            ui.add(
                egui::Label::new(RichText::new(&channels).monospace().color(look::QUIET))
                    .truncate(),
            )
            .on_hover_text(channels);

            picked.map(Value::Three)
        }

        (Kind::OneOf(choices), Value::Text(held)) => {
            let mut picked = None;

            ComboBox::from_id_salt("choice")
                .width(ui.available_width())
                .truncate()
                .selected_text(held)
                .show_ui(ui, |ui| {
                    for choice in choices {
                        if ui.selectable_label(held == choice, *choice).clicked() {
                            picked = Some(Value::Text((*choice).to_owned()));
                        }
                    }
                });

            picked
        }

        (_, Value::Text(held)) => {
            let files = (name == FILE).then(|| FieldOfAFile {
                part: part.to_owned(),
                field: name.to_owned(),
                takes: match part {
                    "sound" => FileKind::Sound,
                    "script" => FileKind::Script,
                    "picture" => FileKind::Picture,
                    _ => FileKind::Model,
                },
            });

            text(
                ui,
                held,
                &Offers {
                    files,
                    names: bench.moves.names(part, name),
                    entities: (kind == Kind::Entity)
                        .then_some(bench.document.as_ref())
                        .flatten()
                        .map(|document| &document.scene().entities),
                },
                bench,
            )
        }

        _ => None,
    }
}

struct Offers<'a> {
    files: Option<FieldOfAFile>,
    names: Vec<&'a str>,
    entities: Option<&'a BTreeMap<Id, Written>>,
}

#[derive(Clone, Default)]
struct DroppedOn(Option<FieldOfAFile>);

fn takes_what_is_carried(ui: &Ui, carried: &Carried, within: Rect, into: &FieldOfAFile) {
    if carried.is_over(ui, within) {
        ui.painter().rect_stroke(
            within,
            look::ROUND,
            egui::Stroke::new(look::RULE, look::ACCENT),
            egui::StrokeKind::Inside,
        );
    }

    if carried.is_dropped_on(ui, within) {
        ui.data_mut(|data| data.insert_temp(Salt::NULL, DroppedOn(Some(into.clone()))));
    }
}

fn text(ui: &mut Ui, held: &str, offers: &Offers<'_>, bench: &Bench) -> Option<Value> {
    let salt: Salt = ui.scope_id().with("typed");
    let has_a_choice =
        offers.files.is_some() || offers.entities.is_some() || !offers.names.is_empty();
    let room_for_a_choice = if has_a_choice {
        look::SECTION + look::GAP
    } else {
        0.0
    };
    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| held.to_owned());
    let mut picked = None;

    let is_changed = typed != held;
    let response = ui.add(
        TextEdit::singleline(&mut typed)
            .desired_width(ui.available_width() - room_for_a_choice)
            .text_color_opt(is_changed.then_some(look::HIGHLIGHT)),
    );

    let response = if held.is_empty() {
        response
    } else {
        response.on_hover_text(held)
    };

    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(salt, typed.clone()));
    } else {
        ui.data_mut(|data| data.remove_temp::<String>(salt));

        if response.lost_focus() && typed != held {
            picked = Some(typed);
        }
    }

    if !offers.names.is_empty() {
        ui.menu_button(glyph::MORE, |ui| {
            ScrollArea::vertical()
                .max_height(look::MENU)
                .show(ui, |ui| {
                    for name in &offers.names {
                        if ui.selectable_label(*name == held, *name).clicked() {
                            picked = Some((*name).to_owned());
                            ui.close();
                        }
                    }
                });
        });
    }

    if let Some(entities) = offers.entities {
        ui.menu_button(glyph::MORE, |ui| {
            ScrollArea::vertical().max_height(look::MENU).show_rows(
                ui,
                look::CONTROL,
                entities.len(),
                |ui, rows| {
                    ui.set_min_width(look::MENU * 0.5);

                    for id in entities.keys().skip(rows.start).take(rows.len()) {
                        if ui
                            .selectable_label(id.as_str() == held, id.as_str())
                            .clicked()
                        {
                            picked = Some(id.to_string());
                            ui.close();
                        }
                    }
                },
            );
        });
    }

    if let Some(into) = &offers.files {
        let kind = into.takes;

        takes_what_is_carried(ui, &bench.bringing.carried, response.rect, into);

        if let Some(found) = response.dnd_release_payload::<Found>()
            && found.kind == kind
        {
            picked = Some(found.file.clone());
        }

        ui.menu_button(glyph::MORE, |ui| {
            ui.set_min_width(look::MENU);
            ScrollArea::vertical()
                .max_height(look::MENU)
                .show(ui, |ui| {
                    for found in bench.files.of(kind) {
                        if ui
                            .selectable_label(found.file == held, &found.file)
                            .clicked()
                        {
                            picked = Some(found.file.clone());
                            ui.close();
                        }
                    }
                });
        });
    }

    picked.map(Value::Text)
}
