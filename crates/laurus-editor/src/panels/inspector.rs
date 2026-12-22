use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use egui::{
    Color32, ComboBox, DragValue, FontId, Frame, Id as Salt, Margin, Rect, RichText, Role,
    ScrollArea, Sense, Slider, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo,
    collapsing_header::CollapsingState, pos2, vec2,
};
use laurus_runtime::Lane;
use laurus_scene::{
    Field, Id, Keyed, Keys as Keyframes, Kind, Onward, Parts, Registered, Value, Written,
};

use crate::{
    bench::{Ask, Bench, FieldOfAFile},
    document::{Beside, Document, PARTS_OF_THE_WHOLE, Unfit},
    dragging::{Does, Dragging, Load, Mark, Refused, Would},
    files::Kind as FileKind,
    glyph::Icon,
    look,
    moving::{MOTION, Preview},
    panels::{
        beside::{self, InTheGame, Keeps, value_row},
        picker,
        spoken::{Keys, what_a_key_says},
        timeline::{said_of_a_way, told},
        tree::glyph_of,
        viewport::Sight,
        worn::{self, Pressed, Worn},
    },
    speaking::is_a_key,
    timing::kind_of as kind_of_a_lane,
};

const LABEL_SHARE: f32 = 0.36;
const WIDEST_LABEL: f32 = 152.0;
const NARROWEST_AXIS: f32 = 52.0;
const FILE: &str = "file";
pub const OPENS_THE_SCRIPT: &str = "Open the script";
const SCRIPT: &str = "script";
const GIVEN: &str = "given";
const PARENT: &str = "Parent";
const FARTHEST: f64 = 1e7;
const THINNEST: f64 = 1e-4;
const NAMES_BEFORE_THEY_ARE_COUNTED: usize = 4;
const AXES: [&str; 3] = ["X", "Y", "Z"];
const DIGITS_SHOWN: usize = 4;

struct Change {
    part: &'static str,
    field: String,
    value: To,
}

enum To {
    This(Value),
    WhatItsStyleSays,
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

    fn says(&self, field: &str) -> bool {
        self.tables.iter().any(|parts| {
            parts
                .get(self.registered.name)
                .is_some_and(|table| table.contains_key(field))
        })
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
        look::quiet(ui, "No scene open");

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
    let worn = Worn::by(document, &bench.chosen);
    let mut kept = None;
    let mut goes_to = None;
    let mut headed = Headed::default();
    let mut change = None;
    let mut removed = None;
    let mut opens = None;
    let mut added = None;
    let mut preview = bench.preview.clone();

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;

        within(ui, look::GAP, |ui| {
            headed = heading(
                ui,
                document,
                (&bench.chosen, bench.foremost.as_ref()),
                &bench.dragging,
            );
            kept = beside::heading(ui, &in_the_game);
        });

        for registered in &shared {
            let shown = Shown {
                registered,
                tables: tables.clone(),
            };
            let id = ui.make_persistent_id(("part", registered.name));
            let mut section = CollapsingState::load_with_default_open(ui.ctx(), id, true);

            let script = (registered.name == SCRIPT)
                .then(|| file_of_every(&tables))
                .flatten();

            match band(ui, &mut section, registered.name, script.as_deref()) {
                Some(Banded::Removes) => removed = Some(registered.name),
                Some(Banded::OpensTheScript) => opens = script,
                None => {}
            }

            section.show_body_unindented(ui, |ui| {
                within_apart(ui, [look::SMALL, look::PAD], |ui| {
                    if let Some(beside) = in_the_game.here() {
                        let keeps = beside::part_row(ui, beside, registered);

                        kept = keeps.or(kept.take());
                    }

                    let mut playing = in_the_game
                        .here()
                        .map(|beside| Playing { beside, kept: None });

                    let outcome = fields(ui, &shown, (bench, worn.as_ref()), playing.as_mut());

                    match outcome {
                        Some(Outcome::Changed(made)) => change = Some(made),
                        Some(Outcome::GoesTo(style)) => goes_to = Some(style),
                        None => {}
                    }

                    if let Some(worn) = &worn {
                        worn.says_what_it_lacks(ui, registered.name);
                    }

                    if let Some(written) = playing.and_then(|playing| playing.kept) {
                        kept = Some(Keeps::This(written));
                    }

                    if registered.name == MOTION {
                        played_here(ui, bench, document, &mut preview);
                    }
                });
            });
        }

        within(ui, look::PAD, |ui| {
            if let Some(beside) = in_the_game.here() {
                let keeps = beside::added_rows(ui, beside);

                kept = keeps.or(kept.take());
            }

            ui.menu_button((Icon::Add.atom(), "Add part"), |ui| {
                look::long_menu(ui, |ui| {
                    for part in document.registry().parts() {
                        let fits =
                            PARTS_OF_THE_WHOLE.contains(&part.name) == bench.chosen.is_empty();
                        let is_there = shared.iter().any(|there| there.name == part.name);

                        if fits
                            && !is_there
                            && ui
                                .button((Icon::of_part(part.name).atom(), look::spoken(part.name)))
                                .clicked()
                        {
                            added = Some(part.name);
                        }
                    }
                });
            });
        });

        let unknown: BTreeSet<&String> = tables
            .iter()
            .flat_map(|parts| parts.keys())
            .filter(|name| document.registry().part(name).is_none())
            .collect();

        within(ui, 0.0, |ui| {
            for name in unknown {
                let said = format!("{name} is no part of this build. It is kept as written.");

                ui.label(RichText::new(said).color(look::QUIET));
            }

            if bench.chosen.is_empty() {
                let keeps = beside::made_by_the_game(ui, &bench.made);

                kept = keeps.or(kept.take());
            }
        });
    });

    bench.preview = preview;
    bench.picks = None;

    if let Some(file) = opens {
        bench.asks.push(Ask::OpenScript(file));
    }

    if let Some(DroppedOn(Some((into, files)))) = ui.data_mut(|data| data.remove_temp(Salt::NULL)) {
        bench.brings_into_a_field(files, into);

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

    if let Some(from) = headed.hangs_from {
        document.hang(&bench.chosen, Some(&from));
    }

    match change {
        Some(Change {
            part,
            field,
            value: To::This(value),
        }) => document.set(&bench.chosen, part, &field, &value, Some(hand)),

        Some(Change { part, field, .. }) => document.leaves_unsaid(&bench.chosen, part, &field),
        None => {}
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

    if let Some(style) = goes_to {
        bench.choose(&style, false);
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
    hangs_from: Option<Id>,
}

fn within<Shown>(ui: &mut Ui, above: f32, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    within_apart(ui, [above, above], shows)
}

fn within_apart<Shown>(
    ui: &mut Ui,
    [above, below]: [f32; 2],
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> Shown {
    Frame::new()
        .inner_margin(Margin {
            left: look::PAD as i8,
            right: look::PAD as i8,
            top: above as i8,
            bottom: below as i8,
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = look::SMALL;
            shows(ui)
        })
        .inner
}

enum Banded {
    Removes,
    OpensTheScript,
}

fn file_of_every(tables: &[&Parts]) -> Option<String> {
    let mut files = tables
        .iter()
        .map(|parts| parts.get(SCRIPT)?.get(FILE)?.as_str());

    let first = files.next()??;

    files
        .all(|file| file == Some(first))
        .then(|| first.to_owned())
        .filter(|file| !file.is_empty())
}

fn band(
    ui: &mut Ui,
    section: &mut CollapsingState,
    part: &str,
    script: Option<&str>,
) -> Option<Banded> {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::SECTION), Sense::click());
    let title = look::spoken(part);
    let turn_at = pos2(rect.left() + look::PAD + look::ICON * 0.5, rect.center().y);
    let kind_at = turn_at + vec2(look::ICON + look::TIGHT, 0.0);
    let (icon, is_open) = if section.is_open() {
        (Icon::Open, true)
    } else {
        (Icon::Closed, false)
    };
    let (fill, colour) = if response.hovered() {
        (look::HOVERED, look::BRIGHT)
    } else {
        (look::RAISED, look::TEXT)
    };
    let actions = if script.is_some() { 2.0 } else { 1.0 };

    let named = rect
        .with_min_x(kind_at.x + look::ICON * 0.5 + look::GAP)
        .with_max_x(rect.right() - look::SMALL - actions * (look::CONTROL + look::TIGHT));

    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), is_open, &title));
    ui.painter().rect_filled(rect, 0.0, fill);
    icon.paint(ui.painter(), turn_at, look::DIM);
    Icon::of_part(part).paint(ui.painter(), kind_at, look::QUIET);

    let response = if look::named_in(ui, named, &title, colour, look::strong()) {
        response.on_hover_text(&title)
    } else {
        response
    };

    look::ring(ui, &response, rect);

    if response.clicked() {
        section.toggle(ui);
    }

    let removes = Rect::from_center_size(
        pos2(
            rect.right() - look::SMALL - look::CONTROL * 0.5,
            rect.center().y,
        ),
        Vec2::splat(look::CONTROL),
    );

    let opens = removes.translate(vec2(-(look::CONTROL + look::TIGHT), 0.0));
    let opens_the_script = script.is_some_and(|file| {
        ui.scope_builder(UiBuilder::new().max_rect(opens), |ui| {
            look::icon_button(ui, Icon::Edit, OPENS_THE_SCRIPT)
                .on_hover_text(format!("Open {file} in the Scripts pane"))
                .clicked()
        })
        .inner
    });
    let removes = ui
        .scope_builder(UiBuilder::new().max_rect(removes), |ui| {
            look::icon_button(ui, Icon::Remove, &format!("Remove {part}")).clicked()
        })
        .inner;

    if removes {
        Some(Banded::Removes)
    } else {
        opens_the_script.then_some(Banded::OpensTheScript)
    }
}

fn headline(ui: &mut Ui, icon: Icon, said: &str) {
    let room = vec2(ui.available_width(), look::SECTION);
    let (within, response) = ui.allocate_exact_size(room, Sense::hover());
    let font = egui::TextStyle::Heading.resolve(ui.style());
    let middle = within.left_center() + vec2(look::SMALL + look::ICON / 2.0, 0.0);

    let words = within.with_min_x(middle.x + look::ICON / 2.0 + look::GAP);

    icon.paint(ui.painter(), middle, look::QUIET);

    if look::said_in(ui, words, said, look::TEXT, font) {
        response.on_hover_text(said);
    }
}

fn heading(
    ui: &mut Ui,
    document: &Document,
    (chosen, foremost): (&BTreeSet<Id>, Option<&Id>),
    dragging: &Dragging,
) -> Headed {
    let Some(foremost) = foremost else {
        headline(ui, Icon::Scene, "Scene settings");

        return Headed::default();
    };

    if chosen.len() > 1 {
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
        let counted = format!("{} selected", chosen.len());

        headline(ui, Icon::Entity, &counted);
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

            let field = Salt::unique("named").with(foremost);
            let mut short = look::ends_short(
                egui::TextStyle::Heading.resolve(ui.style()),
                ui.visuals().widgets.inactive.text_color(),
            );
            let edit = TextEdit::singleline(&mut name)
                .id(field)
                .prefix(glyph_of(written).toned(look::QUIET))
                .hint_text(RichText::new(foremost.as_str()).heading())
                .font(egui::TextStyle::Heading)
                .min_size(vec2(0.0, look::SECTION))
                .desired_width(f32::INFINITY);

            let edit = if look::is_typed_in(ui, field) {
                edit
            } else {
                edit.layouter(&mut short)
            };

            ui.add(edit)
        })
        .inner;

    edited.widget_info(|| WidgetInfo::text_edit(ui.is_enabled(), "", &name, "Name"));

    let called = id_row(ui, document, foremost);

    let hung = written.parent.as_ref().map(Id::as_str).unwrap_or_default();
    let row = ui.horizontal(|ui| {
        label_in(ui, PARENT, look::QUIET, 0.0);
        ui.add(egui::Label::new(RichText::new(hung).monospace().color(look::TEXT)).truncate());
    });
    let across = row.response.rect.with_max_x(ui.max_rect().right());

    let hangs_from = hung_from_what_is_dropped(ui, document, chosen, dragging, across);

    if let Some(placed) = written.from.as_deref() {
        ui.horizontal(|ui| {
            label_in(ui, "Source", look::QUIET, 0.0);
            ui.add(
                egui::Label::new(RichText::new(placed).monospace().color(look::TEXT)).truncate(),
            );
        });
    }

    Headed {
        named: edited.changed().then_some(name),
        called,
        hangs_from,
    }
}

fn named_in(document: &Document, id: &Id) -> String {
    document
        .scene()
        .entities
        .get(id)
        .and_then(|written| written.name.clone())
        .unwrap_or_else(|| {
            id.as_str()
                .rsplit('/')
                .next()
                .unwrap_or(id.as_str())
                .to_owned()
        })
}

fn hung_from_what_is_dropped(
    ui: &Ui,
    document: &Document,
    chosen: &BTreeSet<Id>,
    dragging: &Dragging,
    within: Rect,
) -> Option<Id> {
    let Load::Entities(ids) = dragging.over(ui, within)? else {
        return None;
    };
    let from = ids.first().filter(|_| ids.len() == 1);

    let would = match from {
        None => Would::Not(Refused::TakesOneEntity),

        Some(from) => match document.would_hang_from_itself(chosen, Some(from)) {
            Some(itself) => Would::Not(Refused::IntoItself(named_in(document, &itself))),
            None if document.hangs_already(chosen, Some(from)) => Would::Not(Refused::AlreadyThere),
            None => Would::Do(Does::HangsFrom(named_in(document, from))),
        },
    };

    match dragging.aims(ui, Mark::Around(within), would)? {
        Load::Entities(ids) => ids.first().cloned(),
        _ => None,
    }
}

fn id_row(ui: &mut Ui, document: &Document, id: &Id) -> Option<Id> {
    let salt = Salt::unique("called").with(id);
    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| id.to_string());

    let fits = document.may_be_called(id, &typed);

    if let Err(given @ Unfit::GivenByItsPrefab { .. }) = &fits {
        ui.horizontal(|ui| {
            label_in(ui, "ID", look::QUIET, 0.0);
            ui.add(
                egui::Label::new(RichText::new(id.as_str()).monospace().color(look::QUIET))
                    .truncate(),
            )
            .on_hover_text(given.to_string());
        });

        return None;
    }

    let response = ui
        .horizontal(|ui| {
            label_in(ui, "ID", look::QUIET, 0.0)
                .on_hover_text("What scripts and other entities name it by");

            let colour = fits.is_err().then_some(look::WRONG);
            let field = salt.with("field");
            let mut short = look::ends_short(
                egui::TextStyle::Monospace.resolve(ui.style()),
                colour.unwrap_or_else(|| ui.visuals().widgets.inactive.text_color()),
            );

            let edit = TextEdit::singleline(&mut typed)
                .id(field)
                .font(egui::TextStyle::Monospace)
                .text_color_opt(colour)
                .desired_width(f32::INFINITY);
            let edit = if look::is_typed_in(ui, field) {
                edit
            } else {
                edit.layouter(&mut short)
            };

            ui.add(edit)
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
        let (icon, said) = if plays {
            (Icon::Pause, "Hold here")
        } else {
            (Icon::Play, "Play here, without a game")
        };
        let mut seconds = preview.as_ref().map_or(0.0, |preview| preview.seconds);

        let is_turned = look::icon_button(ui, icon, said)
            .on_hover_text(said)
            .clicked();
        let is_drawn =
            look::slider(ui, Slider::new(&mut seconds, 0.0..=lasts).suffix(" s")).changed();

        if is_turned || is_drawn {
            *preview = Some(Preview {
                of: of.clone(),
                seconds,
                plays: is_turned && !plays,
            });
        }

        if preview.is_some()
            && look::icon_button(ui, Icon::Remove, "Show where it begins")
                .on_hover_text("Show where it begins")
                .clicked()
        {
            *preview = None;
        }
    });
}

enum Outcome {
    Changed(Change),
    GoesTo(Id),
}

fn fields(
    ui: &mut Ui,
    shown: &Shown<'_>,
    (bench, worn): (&Bench, Option<&Worn<'_>>),
    mut playing: Option<&mut Playing<'_>>,
) -> Option<Outcome> {
    let mut change = None;
    let mut goes_to = None;
    let part = shown.registered.name;

    for field in shown.registered.fields {
        let Some((value, alike)) = shown.value(field.name) else {
            continue;
        };
        let whole =
            matches!(field.kind, Kind::Number { .. }) && shown.takes_only_whole_numbers(field.name);

        let to = match worn.and_then(|worn| worn.gives(shown.registered, field.name)) {
            Some((style, styled)) => {
                let is_said_here = shown.says(field.name);
                let value = if is_said_here { &value } else { &styled };

                let (to, pressed) =
                    worn_row(ui, part, field, (style, is_said_here), value, whole, bench);

                if pressed == Some(Pressed::GoesToTheStyle) {
                    goes_to = Some(style.clone());
                }

                to
            }

            None => row(ui, part, field, &value, alike, whole, bench).map(To::This),
        };

        if let Value::Text(key) = &value
            && alike
            && !key.is_empty()
            && is_a_key(part, field.name)
        {
            let given = match shown.value(GIVEN) {
                Some((Value::Text(given), _)) => given,
                _ => String::new(),
            };

            what_a_key_says(ui, &bench.speaking, key, &given, width_of_a_label(ui));
        }

        if let Some(value) = to {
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
                value: To::This(value),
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
                value: To::This(value),
            });
        }
    }

    change
        .map(Outcome::Changed)
        .or(goes_to.map(Outcome::GoesTo))
}

pub fn width_of_a_label(ui: &Ui) -> f32 {
    (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL)
}

fn label(ui: &mut Ui, name: &str, alike: bool, slot: f32) -> egui::Response {
    let colour = if alike { look::QUIET } else { look::WARNING };
    let response = label_in(ui, name, colour, slot);

    if alike {
        response
    } else {
        response.on_hover_text("Differs between what is selected")
    }
}

fn label_in(ui: &mut Ui, name: &str, colour: Color32, slot: f32) -> egui::Response {
    let kept_free = if slot > 0.0 { slot + look::GAP } else { 0.0 };
    let width = (width_of_a_label(ui) - kept_free).max(0.0);

    let (rect, response) = ui.allocate_exact_size(vec2(width, look::CONTROL), Sense::hover());

    let said = look::spoken(name);

    if look::name(ui, rect, &said, colour) {
        response.on_hover_text(said)
    } else {
        response
    }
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
            let slot = if field.may_be_nothing { look::BOX } else { 0.0 };

            label(ui, field.name, alike, slot).on_hover_text(field.kind.to_string());

            if !field.may_be_nothing {
                return edited(ui, part, field.name, field.kind, value, whole, bench);
            }

            let mut is_said = *value != Value::Nothing;

            if look::tick(ui, &mut is_said, &format!("Set {}", field.name))
                .on_hover_text("Set it here instead of leaving the default")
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
                ui.add_space(look::SMALL);
                ui.label(RichText::new("Default").color(look::DIM));

                None
            }
        })
        .inner
    })
    .inner
}

fn worn_row(
    ui: &mut Ui,
    part: &str,
    field: &Field,
    (style, is_said_here): (&Id, bool),
    value: &Value,
    whole: bool,
    bench: &Bench,
) -> (Option<To>, Option<Pressed>) {
    let colour = if is_said_here { look::QUIET } else { look::DIM };

    ui.push_id((part, field.name), |ui| {
        ui.horizontal(|ui| {
            label_in(ui, field.name, colour, look::CONTROL).on_hover_text(field.kind.to_string());

            let pressed = worn::button(ui, field.name, style, is_said_here);
            let changed = edited(ui, part, field.name, field.kind, value, whole, bench);

            if pressed == Some(Pressed::LeavesItToTheStyle) {
                (Some(To::WhatItsStyleSays), pressed)
            } else {
                (changed.map(To::This), pressed)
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
            let slot = if given == Given::ByTheScript {
                0.0
            } else {
                look::CONTROL
            };

            match given {
                Given::ByTheScene { alike } => label(ui, name, alike, slot),

                Given::ByTheScript => {
                    label_in(ui, name, look::DIM, slot).on_hover_text("As the script has it")
                }

                Given::ToNoOne => label_in(ui, name, look::WARNING, slot)
                    .on_hover_text("The script has no variable of this name"),
            };

            if given == Given::ByTheScript {
                return edited(ui, part, name, kind, value, false, bench);
            }

            if look::icon_button(ui, Icon::Remove, &format!("Leave {name} to the script"))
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
        Kind::Text | Kind::Entity | Kind::Keys => Value::Text(String::new()),
        Kind::OneOf(choices) => Value::Text(choices.first().copied().unwrap_or("").to_owned()),
    }
}

fn speed_at(number: f64, least: f64, most: f64) -> f64 {
    let by_range = (most - least) / 400.0;
    let by_size = number.abs() * 0.01;

    by_size.max(0.005).min(by_range)
}

fn written(number: f64) -> String {
    egui::emath::format_with_decimals_in_range(number, 0..=DIGITS_SHOWN)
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
        .max_decimals(DIGITS_SHOWN)
        .custom_formatter(|number, _| written(number))
        .suffix(RichText::new(spaced).color(look::DIM))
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
    let font = ui.style().drag_value_text_style.resolve(ui.style());
    let letters = names.map(|name| format!("{} ", &name[..1]));
    let wide = |ui: &Ui, text: String| {
        ui.painter()
            .layout_no_wrap(text, font.clone(), look::TEXT)
            .size()
            .x
    };

    let stacked = each < NARROWEST_AXIS
        || held.iter().zip(&letters).any(|(value, letter)| {
            wide(ui, format!("{letter}{}", written(*value))) + 2.0 * look::SMALL > each
        });

    let speed_of = |part: f64| (part.abs() * 0.002).clamp(0.005, 1.0);

    ui.spacing_mut().item_spacing = Vec2::splat(look::SMALL);

    let draw = |ui: &mut Ui| {
        let width = if stacked { ui.available_width() } else { each };

        for (axis, part) in three.iter_mut().enumerate() {
            let before = *part;
            let speed = speed_of(*part);
            let letter = RichText::new(&letters[axis]).color(look::AXES[axis]);

            let response = look::number(
                ui,
                width,
                DragValue::new(part)
                    .prefix(letter)
                    .speed(speed)
                    .range(least..=most)
                    .max_decimals(DIGITS_SHOWN)
                    .custom_formatter(|number, _| written(number))
                    .update_while_editing(false),
            );

            if written(*part) == written(before) {
                *part = before;
            }

            response.on_hover_text(format!("{}  {part}", names[axis]));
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

            look::tick(ui, &mut flag, name)
                .changed()
                .then_some(Value::Flag(flag))
        }

        (Kind::Number { least, most, unit }, Value::Number(held)) => {
            let mut held = *held;

            let drag = number(&mut held, least, most, unit);
            let drag = if whole {
                drag.speed(0.05).max_decimals(0)
            } else {
                drag
            };

            look::number(ui, ui.available_width(), drag)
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
            picker::show(ui, *held, &bench.display, opens).map(Value::Three)
        }

        (Kind::OneOf(choices), Value::Text(held)) => {
            let mut picked = None;

            ui.spacing_mut().button_padding.x = look::SMALL;

            ComboBox::from_id_salt("choice")
                .icon(look::chevron)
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

        (Kind::Keys, Value::Text(held)) => keys(ui, held, bench),

        (_, Value::Text(held)) => {
            let files = names_a_file(part, name).map(|takes| FieldOfAFile {
                part: part.to_owned(),
                field: name.to_owned(),
                takes,
            });
            let called = if name == FILE { part } else { name };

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
                    is_a_key: is_a_key(part, name),
                    called: look::spoken(called),
                },
                bench,
            )
        }

        _ => None,
    }
}

fn keys(ui: &mut Ui, held: &str, bench: &Bench) -> Option<Value> {
    let keys = match Keyframes::read(held) {
        Ok(keys) => keys,

        Err(why) => {
            ui.colored_label(look::WARNING, why.to_string());

            return None;
        }
    };
    let chosen = bench
        .key
        .as_ref()
        .and_then(|key| Some((&key.lane, *keys.get(key.within(&keys)?)?)));

    let Some((lane, key)) = chosen else {
        ui.label(
            RichText::new(match keys.count() {
                1 => "1 key".to_owned(),
                many => format!("{many} keys"),
            })
            .color(look::DIM),
        );

        return None;
    };
    let kind = bench
        .document
        .as_ref()
        .and_then(|document| {
            let lane = document.scene().entities.get(lane)?.part::<Lane>()?;

            kind_of_a_lane(document, &lane.sets)
        })
        .unwrap_or_else(|| kind_of(&key.is.value()));
    let mut changed = key;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;
        ui.label(RichText::new(format!("The key at {}", told(key.at))).color(look::DIM));

        if let Some(is) = edited(ui, "", "value", kind, &key.is.value(), false, bench)
            .and_then(|value| Keyed::of(&value))
        {
            changed.is = is;
        }

        ComboBox::from_id_salt("way")
            .icon(look::chevron)
            .width(ui.available_width())
            .truncate()
            .selected_text(said_of_a_way(key.goes))
            .show_ui(ui, |ui| {
                for way in Onward::ALL {
                    if ui
                        .selectable_label(key.goes == way, said_of_a_way(way))
                        .clicked()
                    {
                        changed.goes = way;
                    }
                }
            });
    });

    let mut keys = keys;

    (changed != key).then(|| {
        keys.put(changed);

        Value::Text(keys.written())
    })
}

fn names_a_file(part: &str, field: &str) -> Option<FileKind> {
    const NAMED: [(&str, &str, FileKind); 18] = [
        ("sound", FILE, FileKind::Sound),
        (SCRIPT, FILE, FileKind::Script),
        ("video", FILE, FileKind::Video),
        ("picture", FILE, FileKind::Picture),
        ("terrain", "heights", FileKind::Picture),
        ("ground", "colour", FileKind::Picture),
        ("ground", "relief", FileKind::Picture),
        ("ground", "rough", FileKind::Picture),
        ("ground", "painted", FileKind::Picture),
        ("strewn", "painted", FileKind::Picture),
        ("strewn", "model", FileKind::Model),
        ("sprite", "picture", FileKind::Picture),
        ("sprite", "normals", FileKind::Picture),
        ("sprite", "glow", FileKind::Picture),
        ("particles", "picture", FileKind::Picture),
        ("tilemap", "tileset", FileKind::Picture),
        ("tilemap", "normals", FileKind::Picture),
        ("tilemap", "glow", FileKind::Picture),
    ];

    NAMED
        .into_iter()
        .find(|(of, named, _)| *of == part && *named == field)
        .map(|(.., kind)| kind)
        .or_else(|| (field == FILE).then_some(FileKind::Model))
}

struct Offers<'a> {
    files: Option<FieldOfAFile>,
    names: Vec<&'a str>,
    entities: Option<&'a BTreeMap<Id, Written>>,
    is_a_key: bool,
    called: String,
}

#[derive(Clone, Default)]
struct DroppedOn(Option<(FieldOfAFile, Vec<PathBuf>)>);

fn takes_what_is_dragged(
    ui: &Ui,
    offers: &Offers<'_>,
    bench: &Bench,
    within: Rect,
) -> Option<String> {
    let load = bench.dragging.over(ui, within)?;
    let sets = || Would::Do(Does::Sets(offers.called.clone()));

    let would = match (load, &offers.files, offers.entities) {
        (Load::File(found), Some(into), _) if found.kind == into.takes => sets(),
        (Load::File(_), Some(into), _) => Would::Not(Refused::TakesAnotherKind(into.takes)),
        (Load::Outside(_), Some(_), _) => sets(),
        (Load::Folder(_), Some(_), _) => Would::Not(Refused::TakesNoFolder),
        (Load::Entities(ids), _, Some(_)) if ids.len() == 1 => sets(),
        (Load::Entities(_), _, Some(_)) => Would::Not(Refused::TakesOneEntity),
        _ => return None,
    };

    match bench.dragging.aims(ui, Mark::Around(within), would)? {
        Load::File(found) => Some(found.file),
        Load::Entities(ids) => ids.first().map(Id::to_string),

        Load::Outside(files) => {
            let into = offers.files.clone()?;

            ui.data_mut(|data| data.insert_temp(Salt::NULL, DroppedOn(Some((into, files)))));

            None
        }

        Load::Folder(_) | Load::Pack { .. } => None,
    }
}

fn text(ui: &mut Ui, held: &str, offers: &Offers<'_>, bench: &Bench) -> Option<Value> {
    let salt: Salt = ui.scope_id().with("typed");
    let has_a_choice =
        offers.files.is_some() || offers.entities.is_some() || !offers.names.is_empty();
    let room_for_a_choice = if has_a_choice {
        look::CONTROL + look::GAP
    } else {
        0.0
    };
    let margin = Margin::symmetric(look::SMALL as i8, look::TIGHT as i8);
    let mut typed = ui
        .data(|data| data.get_temp::<String>(salt))
        .unwrap_or_else(|| held.to_owned());
    let mut picked = None;

    let field = salt.with("field");
    let mut short = look::ends_short(
        FontId::proportional(look::BODY),
        ui.visuals().widgets.inactive.text_color(),
    );
    let keys = offers
        .is_a_key
        .then(|| Keys::offered(ui, &bench.speaking, field, (&typed, held)))
        .flatten();
    let edit = TextEdit::singleline(&mut typed)
        .id(field)
        .margin(margin)
        .desired_width(ui.available_width() - room_for_a_choice);

    let edit = if look::is_typed_in(ui, field) {
        edit
    } else {
        edit.layouter(&mut short)
    };

    let response = ui.add(edit);

    let response = if held.is_empty() {
        response
    } else {
        response.on_hover_text(held)
    };

    if let Some(dropped) = takes_what_is_dragged(ui, offers, bench, response.rect) {
        picked = Some(dropped);
    }

    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(salt, typed.clone()));
    } else {
        ui.data_mut(|data| data.remove_temp::<String>(salt));

        if response.lost_focus() && typed != held {
            picked = Some(typed);
        }
    }

    if let Some(key) = keys.and_then(|keys| keys.taken(ui, &bench.speaking, &response)) {
        ui.data_mut(|data| data.remove_temp::<String>(salt));
        ui.memory_mut(|memory| memory.surrender_focus(field));
        picked = Some(key);
    }

    if !offers.names.is_empty() {
        look::icon_menu(ui, Icon::More, "Choose a name", |ui| {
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
        look::icon_menu(ui, Icon::More, "Choose an entity", |ui| {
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

        look::icon_menu(ui, Icon::More, "Choose a file", |ui| {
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
