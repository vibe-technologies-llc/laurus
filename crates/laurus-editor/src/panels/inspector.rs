mod any_of;
pub mod brought;
mod coded;
pub mod figure;
pub mod material;
pub mod noded;
pub mod offered;
pub mod placed;
pub mod shared;
mod wears;

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use egui::{
    Align, Button, Color32, ComboBox, DragValue, FontId, Frame, Id as Salt, Layout, Margin,
    PopupCloseBehavior, Rect, RichText, Role, ScrollArea, Sense, Slider, Ui, UiBuilder, Vec2,
    WidgetInfo,
    collapsing_header::CollapsingState,
    containers::menu::{MenuButton, MenuConfig},
    pos2, vec2,
};
use laurus_runtime::{Lane, NamedAs, Sets, Spelt};
use laurus_scene::{
    Bend, Block, Effect, Field, Id, Key, Keyed, Keys as Keyframes, Kind, LONGEST_CUTSCENE,
    Material, Model, Onward, Part as _, Particles, Parts, Piece, Registered, Shown as As, Value,
    Written,
};
use laurus_script::{Kind as KindOfARow, Row as RowOfATool};

use self::{
    coded::VALUES,
    noded::{NAMES_AN_EFFECT, NODE, OF_A_STORY, PORTRAIT, VOICE},
    placed::{Origin, Pressed as OfItsPrefab},
};
use crate::{
    bench::{Ask, Bench, FieldOf, FieldOfAFile},
    commands::{Command, MAKES_A_MODEL_OF_BLOCKS, MAKES_AN_EFFECT_OF_IT, OPENS_ITS_FIGURE},
    document::{Among, Beside, Document, PARTS_OF_THE_WHOLE, Unfit},
    dragging::{Does, Dragging, Load, Mark, Refused, Would},
    files::Kind as FileKind,
    glyph::Icon,
    look::{self, Blank, Offered},
    moving::{MARK, MOTION, Preview},
    one_for_another::REPLACES_IT,
    palette::matched,
    panels::{
        beside::{self, InTheGame, Keeps, value_row},
        picker,
        spoken::{Keys, voices_of_a_file, what_a_key_says},
        timeline::{HANDLES_NAMED, range_of_a_handle, said_of_a_way, told},
        tree::glyph_of,
        viewport::Sight,
        worn::{self, Pressed, Worn},
    },
    parts_copied::{COPIES_THE_PART, PASTES_A_PART, PUTS_IT_BACK},
    pictured::Pictured,
    speaking::{is_a_key, is_marked_words},
    timing::{AtTheMoment, exact, kind_of as kind_of_a_lane},
};

const LABEL_SHARE: f32 = 0.36;
const WIDEST_LABEL: f32 = 152.0;
const NARROWEST_AXIS: f32 = 52.0;
const BEGINS_A_LINE: &str = "Shift+Enter begins another line";
const FILE: &str = "file";
pub const OPENS_THE_SCRIPT: &str = "Open the script";
pub const OPENS_THE_MATERIAL: &str = "Open the material";
pub const OPENS_THE_EFFECT: &str = "Open the effect";
pub const OPENS_THE_STORY: &str = "Open the story";
pub const OPENS_ITS_CODE: &str = "Open its code";
pub const WRITES_ITS_CODE: &str = "Work it out by code";
const WHAT_CODE_IS: &str =
    "Write Slang that works the surface out, beside this material and in place of its values";
const SCRIPT: &str = "script";
const WEARS: &str = "wears";
const WORDS: &str = "words";
const KEY: &str = "key";
const GIVEN: &str = "given";
const MARKED: &str = "marked";
const WHICH_VALUE: &str = "value";
const COME_FIRST: [&str; 2] = ["place", "sky"];
const PARENT: &str = "Parent";
const ROOM_FOR_A_MARK: &str = "room for a mark";
const FARTHEST: f64 = 1e7;
const THINNEST: f64 = 1e-4;
const SECONDS: &str = "seconds";
pub const MARKS_THIS_MOMENT: &str = "Mark this moment";
const NAMES_BEFORE_THEY_ARE_COUNTED: usize = 4;
pub const AXES: [&str; 3] = ["X", "Y", "Z"];
const DIGITS_SHOWN: usize = 4;

struct Change {
    part: &'static str,
    field: String,
    value: To,
}

enum To {
    This(Value),
    WhatIsUnsaid,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Given {
    ByTheScene { alike: bool },
    ByTheScript,
    ToNoOne,
}

enum Heeded {
    All,
    Only(Vec<&'static str>),
}

struct Shown<'a> {
    registered: &'a Registered,
    tables: Vec<&'a Parts>,
    said_in: Vec<&'a Parts>,
    heeded: Heeded,
}

impl Heeded {
    fn has(&self, field: &str) -> bool {
        match self {
            Self::All => true,
            Self::Only(fields) => fields.contains(&field),
        }
    }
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
        self.said_in.iter().any(|parts| {
            parts
                .get(self.registered.name)
                .is_some_and(|table| table.contains_key(field))
        })
    }

    fn takes_only_whole_numbers(&self, field: &str, [least, most]: [f64; 2]) -> Option<bool> {
        let table = self.tables.first()?.get(self.registered.name)?;
        let takes = |number| {
            let number = Value::Number(number);

            self.registered.with(table, field, &number).is_ok()
        };

        let whole = 1.0_f64.clamp(least, most).ceil();
        let halves = if whole + 0.5 <= most {
            whole + 0.5
        } else {
            whole - 0.5
        };

        (takes(whole) && halves >= least).then(|| !takes(halves))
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

pub fn show(ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>, pictured: &mut Pictured) {
    if let Some(file) = bench.material.clone()
        && bench.document.is_some()
    {
        material::show(ui, bench, &file, pictured);

        return;
    }

    if bench.figure_open().is_some() {
        figure::show(ui, bench);

        return;
    }

    if bench.asked.is_some() && bench.document.is_some() {
        brought::show(ui, bench);

        return;
    }

    if bench.shows_what_is_shared && bench.document.is_some() {
        shared::show(ui, bench);

        return;
    }

    shows_what_is_chosen(ui, bench, sight);
}

fn shows_what_is_chosen(ui: &mut Ui, bench: &mut Bench, sight: Option<&Sight<'_>>) {
    if bench.chosen.is_empty() {
        bench.looks_for_what_the_game_made(sight.map(|sight| sight.stage));
    }

    let Some(document) = &bench.document else {
        look::blank(
            ui,
            Blank {
                icon: Some(Icon::Adjust),
                title: "No scene open",
                line: "What is selected in a scene is changed here",
            },
            |_| (),
        );

        return;
    };

    let whose: Vec<(Option<&Id>, &Parts)> = if bench.chosen.is_empty() {
        vec![(None, &document.scene().whole)]
    } else {
        bench
            .chosen
            .iter()
            .filter_map(|id| Some((Some(id), &document.scene().entities.get(id)?.parts)))
            .collect()
    };
    let moment = sight
        .and_then(|sight| sight.stage.moment())
        .map(|moment| AtTheMoment::of(document, moment, &bench.chosen))
        .filter(|moment| !moment.drives_nothing());
    let at_the_moment: Vec<Parts> = moment
        .iter()
        .flat_map(|moment| {
            whose
                .iter()
                .map(|(of, parts)| moment.as_it_has(document, *of, parts))
        })
        .collect();

    let tables: Vec<&Parts> = if moment.is_some() {
        at_the_moment.iter().collect()
    } else {
        whose.iter().map(|(_, parts)| *parts).collect()
    };
    let mut shared: Vec<&Registered> = document
        .registry()
        .parts()
        .filter(|part| tables.iter().all(|parts| parts.contains_key(part.name)))
        .collect();

    shared.sort_by_key(|part| !COME_FIRST.contains(&part.name));

    let stage = sight.map(|sight| sight.stage);
    let in_the_game = InTheGame::of(bench, stage);
    let worn = Worn::by(document, &bench.chosen);
    let origin = Origin::of(bench);
    let mut of_its_prefab = None;
    let mut kept = None;
    let mut goes_to = None;
    let mut headed = Headed::default();
    let mut change = None;
    let mut given = None;
    let mut removed = None;
    let mut copied = None;
    let mut puts_back = None;
    let mut pastes = false;
    let mut opens = None;
    let mut asked = None;
    let mut added = None;
    let mut preview = bench.preview.clone();

    ui.spacing_mut().scroll.floating_allocated_width = 0.0;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;

        within(ui, look::GAP, |ui| {
            headed = heading(
                ui,
                document,
                (&bench.chosen, bench.foremost.as_ref()),
                &bench.dragging,
            );

            if let Some(origin) = &origin {
                let asked = origin.row(ui).map(OfItsPrefab::Asks);

                of_its_prefab = origin.rows(ui).or(asked);
            }

            kept = beside::heading(ui, &in_the_game, stage);
        });

        for registered in &shared {
            let shown = Shown {
                registered,
                tables: tables.clone(),
                said_in: tables.clone(),
                heeded: Heeded::All,
            };
            let id = ui.make_persistent_id(("part", registered.name));
            let mut section = CollapsingState::load_with_default_open(ui.ctx(), id, true);

            let script = (registered.name == SCRIPT)
                .then(|| file_of_every(&tables))
                .flatten();

            let beside = if let Some(file) = &script {
                Some(BesideItsName::TheScript(file))
            } else if registered.name == Particles::NAME && MAKES_AN_EFFECT_OF_IT.is_possible(bench)
            {
                Some(BesideItsName::Does(MAKES_AN_EFFECT_OF_IT))
            } else if registered.name == Model::NAME && OPENS_ITS_FIGURE.is_possible(bench) {
                Some(BesideItsName::Does(OPENS_ITS_FIGURE))
            } else if registered.name == Block::NAME && MAKES_A_MODEL_OF_BLOCKS.is_possible(bench) {
                Some(BesideItsName::Does(MAKES_A_MODEL_OF_BLOCKS))
            } else {
                None
            };

            let differs = || document.differs_as_made(&bench.chosen, registered.name);

            match band(ui, &mut section, registered.name, beside, &differs) {
                Some(Banded::Removes) => removed = Some(registered.name),
                Some(Banded::Copies) => copied = Some(registered.name),
                Some(Banded::Pastes) => pastes = true,
                Some(Banded::PutsBack) => puts_back = Some(registered.name),
                Some(Banded::OpensTheScript) => opens = script,
                Some(Banded::Asks(command)) => asked = Some(command),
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

                    let by = GivenBy {
                        worn: worn.as_ref(),
                        moment: moment.as_ref(),
                        origin: origin.as_ref(),
                    };
                    let outcome = fields(ui, &shown, (bench, by), playing.as_mut());

                    match outcome {
                        Some(Outcome::Changed(made)) => change = Some(made),
                        Some(Outcome::GoesTo(of)) => goes_to = Some(of),

                        Some(Outcome::TakesBack(pieces)) => {
                            of_its_prefab = Some(OfItsPrefab::TakesBack(pieces));
                        }

                        None => {}
                    }

                    if registered.name == Effect::NAME {
                        given = offered::rows(ui, bench);
                    }

                    if let Some(worn) = &worn {
                        worn.says_what_it_lacks(ui, registered.name);
                    }

                    if let Some(written) = playing.and_then(|playing| playing.kept) {
                        kept = Some(Keeps::This(written));
                    }

                    if registered.name == MOTION {
                        played_here(ui, bench, document, &mut preview, 0.0);
                    }

                    if registered.name == MARK
                        && let Some(seconds) =
                            marked_where_it_is_held(ui, (bench, document), &shown, &mut preview)
                    {
                        change = Some(Change {
                            part: MARK,
                            field: SECONDS.to_owned(),
                            value: To::This(Value::Number(seconds)),
                        });
                    }
                });
            });
        }

        within(ui, look::PAD, |ui| {
            bench.variables.show(ui);

            if let Some(beside) = in_the_game.here() {
                let keeps = beside::added_rows(ui, beside);

                kept = keeps.or(kept.take());
            }

            added = adds_a_part(
                ui,
                |part| {
                    PARTS_OF_THE_WHOLE.contains(&part.name) == bench.chosen.is_empty()
                        && shared.iter().all(|there| there.name != part.name)
                },
                document,
            );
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

    drop(origin);
    bench.preview = preview;
    bench.picks = None;

    match of_its_prefab {
        Some(OfItsPrefab::Asks(command)) => {
            (command.does)(bench, ui.ctx());

            return;
        }

        Some(OfItsPrefab::TakesBack(pieces)) => {
            if !bench.refuses_at_an_earlier_moment()
                && let Some(placed) = bench.placed_about_the_chosen()
            {
                bench.takes_back_differences(&placed, &pieces);
            }

            return;
        }

        Some(OfItsPrefab::GoesTo(id)) => {
            bench.chooses_and_scrolls_to(&id);

            return;
        }

        None => {}
    }

    if let Some(file) = opens {
        bench.asks.push(Ask::OpenScript(file));
    }

    if let Some(command) = asked {
        (command.does)(bench, ui.ctx());
    }

    if let Some(DroppedOn(Some((into, files)))) = ui.data_mut(|data| data.remove_temp(Salt::NULL)) {
        bench.brings_into_a_field(files, into);

        return;
    }

    if let Some(ReplacesAFile(file)) = ui.data_mut(|data| data.remove_temp(Salt::NULL)) {
        bench.asks.push(Ask::ReplaceFile(Some(file)));

        return;
    }

    if let Some(OpensAFile(opens, file)) = ui.data_mut(|data| data.remove_temp(Salt::NULL)) {
        match opens {
            Opens::AnEffect => bench.asks.push(Ask::OpenNodes(file)),
            Opens::AStory => bench.asks.push(Ask::OpenStory(file)),
            _ => bench.opens_a_material(&file),
        }

        return;
    }

    if let Some(part) = copied {
        bench.copies_a_part(ui.ctx(), part);
    }

    if pastes {
        bench.asks_to_paste_a_part();
    }

    if let Some(part) = puts_back {
        bench.puts_back_as_made(part);
    }

    let is_changed = change.is_some()
        || kept.is_some()
        || given.is_some()
        || removed.is_some()
        || added.is_some()
        || headed.named.is_some()
        || headed.hangs_from.is_some();

    if is_changed && bench.refuses_at_an_earlier_moment() {
        return;
    }

    if let (Some(kept), Some(stage)) = (kept, stage) {
        bench.keeps(kept, stage);

        return;
    }

    let is_keyed = |change: &Change| {
        moment.as_ref().is_some_and(|moment| {
            let is_a_value = matches!(change.value, To::This(_));

            is_a_value && moment.lane_of(change.part, &change.field).is_some()
        })
    };
    let typed_at = moment
        .as_ref()
        .filter(|_| change.as_ref().is_some_and(is_keyed))
        .map(|moment| bench.types_at(moment.at));

    let hand = bench.hand();

    if let Some(offered::Set { name, value }) = given {
        match value {
            Some(value) => bench.gives_the_effects(&name, &value, hand),
            None => bench.leaves_to_the_effects(&name),
        }
    }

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
        }) => {
            if let Some(key) = &mut bench.key {
                key.goes_where_it_is_written(document, &value);
            }

            let is_a_key = moment.as_ref().zip(typed_at).is_some_and(|(moment, at)| {
                moment.is_typed(document, &bench.chosen, (part, &field, &value), (at, hand))
            });

            if !is_a_key {
                document.set(&bench.chosen, part, &field, &value, Some(hand));
            }
        }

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

pub fn within<Shown>(ui: &mut Ui, above: f32, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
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
    Copies,
    Pastes,
    PutsBack,
    OpensTheScript,
    Asks(Command),
}

#[derive(Clone, Copy)]
enum BesideItsName<'a> {
    TheScript(&'a str),
    Does(Command),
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
    beside: Option<BesideItsName<'_>>,
    differs: &dyn Fn() -> bool,
) -> Option<Banded> {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::SECTION), Sense::click());
    let title = look::spoken(part);
    let turn_at = pos2(rect.left() + look::PAD + look::ICON * 0.5, rect.center().y);
    let kind_at = turn_at + vec2(look::ICON + look::TIGHT, 0.0);
    let is_open = section.is_open();
    let lifted = ui.rect_contains_pointer(rect);

    let (drawn, colour) = if lifted || is_open {
        (look::TEXT, look::BRIGHT)
    } else {
        (look::QUIET, look::TEXT)
    };
    let actions = if beside.is_some() { 2.0 } else { 1.0 };

    let named = rect
        .with_min_x(kind_at.x + look::ICON * 0.5 + look::GAP)
        .with_max_x(rect.right() - look::SMALL - actions * (look::CONTROL + look::TIGHT));

    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), is_open, &title));

    if lifted {
        ui.painter().rect_filled(rect, 0.0, look::RAISED);
    }

    ui.painter().hline(
        rect.x_range(),
        rect.top(),
        look::hairline(ui.ctx(), look::LINE),
    );
    look::turn(ui, turn_at, look::DIM, section.is_open());
    Icon::of_part(part).paint(ui.painter(), kind_at, drawn);

    let response = if look::named_in(ui, named, &title, colour, look::strong()) {
        response.on_hover_text(&title)
    } else {
        response
    };

    look::ring(ui, &response, rect);

    if response.clicked() {
        section.toggle(ui);
    }

    let mut of_its_menu = None;

    response.context_menu(|ui| {
        if ui.button((Icon::Copy.atom(), COPIES_THE_PART)).clicked() {
            of_its_menu = Some(Banded::Copies);
            ui.close();
        }

        if ui.button((Icon::Paste.atom(), PASTES_A_PART)).clicked() {
            of_its_menu = Some(Banded::Pastes);
            ui.close();
        }

        if differs() && ui.button((Icon::Undo.atom(), PUTS_IT_BACK)).clicked() {
            of_its_menu = Some(Banded::PutsBack);
            ui.close();
        }
    });

    let removes = Rect::from_center_size(
        pos2(
            rect.right() - look::SMALL - look::CONTROL * 0.5,
            rect.center().y,
        ),
        Vec2::splat(look::CONTROL),
    );

    let opens = removes.translate(vec2(-(look::CONTROL + look::TIGHT), 0.0));
    let is_gone_into = beside.and_then(|beside| {
        let (icon, said, hint, does) = match beside {
            BesideItsName::TheScript(file) => (
                Icon::Edit,
                OPENS_THE_SCRIPT,
                format!("Open {file} in the Scripts pane"),
                Banded::OpensTheScript,
            ),

            BesideItsName::Does(command) => (
                command.icon,
                command.said,
                command.says.to_owned(),
                Banded::Asks(command),
            ),
        };

        ui.scope_builder(UiBuilder::new().max_rect(opens), |ui| {
            look::icon_button(ui, icon, said)
                .on_hover_text(hint)
                .clicked()
        })
        .inner
        .then_some(does)
    });
    let said = format!("Remove {part}");
    let removes = look::icon_seen_when(ui, removes, (Icon::Remove, &said), lifted)
        .on_hover_text(&said)
        .clicked();

    if removes {
        Some(Banded::Removes)
    } else {
        of_its_menu.or(is_gone_into)
    }
}

fn headline(ui: &mut Ui, icon: Icon, said: &str) {
    headline_in(ui, ui.available_width(), icon, said);
}

fn headline_in(ui: &mut Ui, width: f32, icon: Icon, said: &str) {
    let room = vec2(width, look::SECTION);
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
            let edit = look::field(&mut name)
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
        .inner
        .accessible_name("Name");

    let called = id_row(ui, document, foremost);

    let hung = written.parent.as_ref().map(Id::as_str).unwrap_or_default();
    let row = ui.horizontal(|ui| {
        label_in(ui, PARENT, look::QUIET);

        let (said, colour) = if hung.is_empty() {
            ("None", look::DIM)
        } else {
            (hung, look::TEXT)
        };

        ui.add(egui::Label::new(RichText::new(said).monospace().color(colour)).truncate());
    });
    let across = row.response.rect.with_max_x(ui.max_rect().right());

    let hangs_from = hung_from_what_is_dropped(ui, document, chosen, dragging, across);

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

            None if document.stand_already(chosen, Some(from), &Among::ByItsId) => {
                Would::Not(Refused::AlreadyThere)
            }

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
            label_in(ui, "ID", look::QUIET);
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
            label_in(ui, "ID", look::QUIET)
                .on_hover_text("What scripts and other entities name it by");

            let colour = fits.is_err().then_some(look::WRONG);
            let field = salt.with("field");
            let mut short = look::ends_short(
                egui::TextStyle::Monospace.resolve(ui.style()),
                colour.unwrap_or_else(|| ui.visuals().widgets.inactive.text_color()),
            );

            let edit = look::field(&mut typed)
                .id(field)
                .font(egui::TextStyle::Monospace)
                .text_color_opt(colour)
                .desired_width(f32::INFINITY);
            let edit = if look::is_typed_in(ui, field) {
                edit
            } else {
                edit.layouter(&mut short)
            };

            ui.add(edit).accessible_name("ID")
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

fn marked_where_it_is_held(
    ui: &mut Ui,
    (bench, document): (&Bench, &Document),
    mark: &Shown<'_>,
    preview: &mut Option<Preview>,
) -> Option<f64> {
    let marked = match mark.value(SECONDS) {
        Some((Value::Number(seconds), _)) => seconds,
        _ => 0.0,
    };

    bench
        .moves
        .lasts(document)
        .filter(|_| !bench.plays && bench.chosen.len() == 1)?;
    played_here(ui, bench, document, preview, marked as f32);

    let held = preview
        .as_ref()
        .map(|preview| exact(f64::from(preview.seconds)))
        .filter(|seconds| *seconds != marked);

    ui.add_enabled(held.is_some(), Button::new(MARKS_THIS_MOMENT))
        .on_hover_text("Put the mark where the clip is held")
        .on_disabled_hover_text("Move the clip to another moment first")
        .clicked()
        .then_some(held)
        .flatten()
}

fn played_here(
    ui: &mut Ui,
    bench: &Bench,
    document: &Document,
    preview: &mut Option<Preview>,
    begins_at: f32,
) {
    let Some((looked, lasts)) = bench.moves.looked().zip(bench.moves.lasts(document)) else {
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
        let mut seconds = preview
            .as_ref()
            .map_or(begins_at, |preview| preview.seconds);

        let is_turned = look::icon_button(ui, icon, said)
            .on_hover_text(said)
            .clicked();
        let is_drawn = ui.name_inputs("Seconds of the clip", |ui| {
            look::slider(ui, Slider::new(&mut seconds, 0.0..=lasts).suffix(" s")).changed()
        });

        if is_turned || is_drawn {
            *preview = Some(Preview {
                looked: looked.clone(),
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
    TakesBack(Vec<Piece>),
}

fn fields(
    ui: &mut Ui,
    shown: &Shown<'_>,
    (bench, by): (&Bench, GivenBy<'_>),
    mut playing: Option<&mut Playing<'_>>,
) -> Option<Outcome> {
    let mut change = None;
    let mut goes_to = None;
    let mut taken_back = None;
    let part = shown.registered.name;

    for mut group in arranged(shown.registered) {
        group.rows.retain(|(field, _)| shown.heeded.has(field.name));

        if group.rows.is_empty() {
            continue;
        }

        let is_said = || {
            group
                .rows
                .iter()
                .any(|(field, _)| shown.says(field.name) || by.differs(part, field.name))
        };

        let mut rows = |ui: &mut Ui| {
            for (field, shows) in &group.rows {
                let at = Row {
                    part: shown.registered,
                    field,
                    shows,
                };
                let Some(outcome) = at.show(ui, shown, (bench, by), playing.as_deref_mut()) else {
                    continue;
                };

                match outcome {
                    Outcome::Changed(made) => change = Some(made),
                    Outcome::GoesTo(of) => goes_to = Some(of),
                    Outcome::TakesBack(pieces) => taken_back = Some(pieces),
                }
            }
        };

        if group.title.is_empty() {
            rows(ui);

            continue;
        }

        let id = ui.make_persistent_id(("group", part, group.title));
        let mut section =
            CollapsingState::load_with_default_open(ui.ctx(), id, !group.is_folded || is_said());

        subheading(ui, &mut section, group.title);
        section.show_body_unindented(ui, |ui| {
            ui.spacing_mut().item_spacing.y = look::SMALL;
            rows(ui);
        });
    }

    let offered = bench.offers(part);
    let given = shown.variables();
    let known = |name: &str| offered.iter().any(|(offered, _)| offered == name);

    for (name, first) in offered {
        let (value, given) = match shown.value(name) {
            Some((value, alike)) if given.contains(name) => (value, Given::ByTheScene { alike }),
            _ => (first.clone(), Given::ByTheScript),
        };

        let (row, pieces) = marked_as_it_differs(ui, by.origin, (part, name), |ui| {
            variable_row(ui, (part, name), &value, given, bench)
        });

        taken_back = pieces.or(taken_back);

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

        let given = if offered.is_empty() {
            Given::ByTheScene { alike }
        } else {
            Given::ToNoOne
        };

        let (row, pieces) = marked_as_it_differs(ui, by.origin, (part, &variable), |ui| {
            variable_row(ui, (part, &variable), &value, given, bench)
        });

        taken_back = pieces.or(taken_back);

        if let Some(value) = row {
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
        .or(taken_back.map(Outcome::TakesBack))
}

fn marked_as_it_differs<Shown>(
    ui: &mut Ui,
    origin: Option<&Origin<'_>>,
    of: (&str, &str),
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> (Shown, Option<Vec<Piece>>) {
    let Some(origin) = origin.filter(|origin| origin.has_another(of.0, of.1)) else {
        return (shows(ui), None);
    };
    let row = ui.available_rect_before_wrap();
    let spare = Salt::unique(ROOM_FOR_A_MARK);

    ui.data_mut(|data| data.insert_temp(spare, look::CONTROL));

    let shown = shows(ui);

    ui.data_mut(|data| data.remove::<f32>(spare));

    (shown, origin.mark(ui, row, of))
}

struct Arranged<'a> {
    title: &'static str,
    is_folded: bool,
    rows: Vec<(&'a Field, As)>,
}

pub fn label_of(part: &Registered, field: &str) -> String {
    part.shown
        .iter()
        .flat_map(|group| group.fields)
        .find(|shown| shown.field == field)
        .and_then(|shown| shown.label)
        .map_or_else(|| look::spoken(field), str::to_owned)
}

fn named(field: &Field, shows: &As) -> String {
    shows
        .label
        .map_or_else(|| look::spoken(field.name), str::to_owned)
}

#[cfg(test)]
pub fn labels_of(part: &Registered) -> impl Iterator<Item = String> {
    arranged(part)
        .into_iter()
        .flat_map(|group| group.rows)
        .map(|(field, shows)| named(field, &shows))
}

fn arranged(part: &Registered) -> Vec<Arranged<'_>> {
    let mut rest: Vec<&Field> = part.fields.iter().collect();

    let mut groups: Vec<Arranged<'_>> = part
        .shown
        .iter()
        .map(|group| Arranged {
            title: group.title,
            is_folded: group.is_folded,
            rows: group
                .fields
                .iter()
                .filter_map(|shown| {
                    let at = rest.iter().position(|field| field.name == shown.field)?;

                    Some((rest.remove(at), *shown))
                })
                .collect(),
        })
        .collect();
    let plainly = rest
        .into_iter()
        .map(|field| (field, As::plainly(field.name)));

    match groups.first_mut().filter(|group| group.title.is_empty()) {
        Some(first) => first.rows.extend(plainly),

        None => groups.insert(
            0,
            Arranged {
                title: "",
                is_folded: false,
                rows: plainly.collect(),
            },
        ),
    }

    groups
}

fn subheading(ui: &mut Ui, section: &mut CollapsingState, title: &str) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::click());
    let colour = if response.hovered() {
        look::TEXT
    } else {
        look::DIM
    };
    let turn_at = pos2(
        rect.right() - look::ICON * 0.5,
        rect.center().y + look::TIGHT,
    );

    let words = rect
        .with_max_x(turn_at.x - look::ICON)
        .translate(vec2(0.0, look::TIGHT));

    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, ui.is_enabled(), section.is_open(), title)
    });
    look::said_in(
        ui,
        words,
        title,
        look::QUIET,
        FontId::new(look::SMALL_TYPE, look::strong()),
    );
    look::turn(ui, turn_at, colour, section.is_open());
    look::ring(ui, &response, rect);

    if response.clicked() {
        section.toggle(ui);
    }
}

fn adds_a_part(
    ui: &mut Ui,
    fits: impl Fn(&Registered) -> bool,
    document: &Document,
) -> Option<&'static str> {
    let salt = Salt::unique("a part sought");
    let mut added = None;
    let button = Button::new((Icon::Add.atom(), "Add part"))
        .min_size(vec2(ui.available_width(), look::CONTROL));

    let opened = |ui: &mut Ui| {
        ui.set_width(look::MENU);

        let mut sought = ui
            .data(|data| data.get_temp::<String>(salt))
            .unwrap_or_default();

        let field = look::search(ui, &mut sought, ui.available_width());

        field.request_focus();

        let lowered = sought.to_lowercase();
        let mut found: Vec<(i32, &Registered)> = document
            .registry()
            .parts()
            .filter(|part| fits(part))
            .filter_map(|part| {
                let matched = matched(&look::spoken(part.name), part.says, &lowered)?;

                Some((matched.score, part))
            })
            .collect();

        found.sort_by_key(|(score, _)| Reverse(*score));

        let takes_the_first = ui.input(|input| input.key_pressed(egui::Key::Enter));

        look::long_menu(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            for (at, (_, part)) in found.iter().enumerate() {
                let offered = Offered {
                    icon: Icon::of_part(part.name),
                    title: &look::spoken(part.name),
                    line: part.says,
                    is_first: at == 0 && !sought.is_empty(),
                };
                let is_taken = at == 0 && takes_the_first && !sought.is_empty();

                if look::offer(ui, &offered).clicked() || is_taken {
                    added = Some(part.name);
                    ui.close();
                }
            }

            if found.is_empty() {
                look::quiet(ui, "No part of that name");
            }
        });

        ui.data_mut(|data| data.insert_temp(salt, sought));
    };

    let shown = MenuButton::from_button(button)
        .config(MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside))
        .ui(ui, opened);

    if shown.1.is_none() {
        ui.data_mut(|data| data.remove::<String>(salt));
    }

    added
}

pub fn width_of_a_label(ui: &Ui) -> f32 {
    (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL)
}

fn label(ui: &mut Ui, said: &str, alike: bool, is_said: bool) -> egui::Response {
    let colour = match (alike, is_said) {
        (false, _) => look::WARNING,
        (true, true) => look::TEXT,
        (true, false) => look::QUIET,
    };
    let response = label_in(ui, said, colour);

    if alike {
        response
    } else {
        response.on_hover_text("Differs between what is selected")
    }
}

fn label_in(ui: &mut Ui, said: &str, colour: Color32) -> egui::Response {
    let size = vec2(width_of_a_label(ui), look::CONTROL);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let spare = ui
        .data(|data| data.get_temp::<f32>(Salt::unique(ROOM_FOR_A_MARK)))
        .unwrap_or_default();

    let words = rect.with_max_x(rect.right() - spare);

    if look::name(ui, words, said, colour) {
        response.on_hover_text(said)
    } else {
        response
    }
}

fn is_whole(ui: &Ui, of: (&str, &str), asks: impl FnOnce() -> Option<bool>) -> bool {
    let salt = Salt::unique(("whole", of));

    if let Some(known) = ui.data(|data| data.get_temp(salt)) {
        return known;
    }

    let Some(found) = asks() else {
        return false;
    };

    ui.data_mut(|data| data.insert_temp(salt, found));
    found
}

fn at_its_end<Shown>(
    ui: &mut Ui,
    width: f32,
    shows: impl FnOnce(&mut Ui) -> Shown,
) -> (Shown, Rect) {
    let row = ui.available_rect_before_wrap();
    let end = Rect::from_min_size(
        pos2(row.right() - width, row.top()),
        vec2(width, look::CONTROL),
    );
    let mut within = ui.new_child(
        UiBuilder::new()
            .max_rect(end)
            .layout(Layout::left_to_right(Align::Center)),
    );

    let shown = shows(&mut within);

    (shown, row.with_max_x(end.left() - look::SMALL))
}

fn beside_its_end<Shown>(ui: &mut Ui, room: Rect, shows: impl FnOnce(&mut Ui) -> Shown) -> Shown {
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(room)
            .layout(Layout::left_to_right(Align::Center)),
        shows,
    )
    .inner
}

#[derive(Clone, Copy)]
struct GivenBy<'a> {
    worn: Option<&'a Worn<'a>>,
    moment: Option<&'a AtTheMoment>,
    origin: Option<&'a Origin<'a>>,
}

impl GivenBy<'_> {
    fn differs(&self, part: &str, field: &str) -> bool {
        self.origin
            .is_some_and(|origin| origin.has_another(part, field))
    }
}

struct Row<'a> {
    part: &'a Registered,
    field: &'a Field,
    shows: &'a As,
}

struct Told<'a> {
    value: &'a Value,
    alike: bool,
    is_said: bool,
    differs: bool,
    whole: bool,
}

impl Row<'_> {
    fn said(&self) -> String {
        named(self.field, self.shows)
    }

    fn helps(&self, ui: &mut Ui) {
        ui.label(format!("{}\n\n{}", self.field.says, self.field));
    }

    fn edited(&self, ui: &mut Ui, value: &Value, whole: bool, bench: &Bench) -> Option<Value> {
        let written = Edited {
            part: self.part.name,
            name: self.field.name,
            said: &self.said(),
            kind: self.field.kind,
            usual: self.shows.range(self.field),
            whole,
        };

        written.show(ui, value, bench)
    }

    fn show(
        &self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        (bench, by): (&Bench, GivenBy<'_>),
        playing: Option<&mut Playing<'_>>,
    ) -> Option<Outcome> {
        let Self { part, field, .. } = self;
        let (value, alike) = shown.value(field.name)?;

        let whole = matches!(
            field.kind,
            Kind::Number { least, most, .. } if is_whole(ui, (part.name, field.name), || {
                shown.takes_only_whole_numbers(field.name, [least, most])
            })
        );
        let is_said = shown.says(field.name);
        let differs = by.differs(part.name, field.name);
        let mut goes_to = None;

        let driven = by
            .moment
            .and_then(|moment| Some((moment.lane_of(part.name, field.name)?, moment.at)));
        let styled = by
            .worn
            .filter(|_| driven.is_none())
            .and_then(|worn| worn.gives(part, field.name));

        let shows = |ui: &mut Ui| match (driven, styled) {
            (Some(driven), _) => {
                let (changed, goes) = self.driven(ui, driven, (&value, alike), whole, bench);

                if goes {
                    goes_to = Some(driven.0.clone());
                }

                changed.map(To::This)
            }

            (None, Some((style, styled))) => {
                let value = if is_said { &value } else { &styled };

                let (to, pressed) = self.worn(ui, (style, is_said), value, whole, bench);

                if pressed == Some(Pressed::GoesToTheStyle) {
                    goes_to = Some(style.clone());
                }

                to
            }

            (None, None) => self.plain(
                ui,
                &Told {
                    value: &value,
                    alike,
                    is_said,
                    differs,
                    whole,
                },
                bench,
            ),
        };
        let (to, taken_back) = marked_as_it_differs(ui, by.origin, (part.name, field.name), shows);

        if let Value::Text(key) = &value
            && alike
            && !key.is_empty()
            && is_a_key(part.name, field.name)
        {
            let given = match shown.value(GIVEN) {
                Some((Value::Text(given), _)) => given,
                _ => String::new(),
            };
            let is_marked = part.name == WORDS
                && matches!(shown.value(MARKED), Some((Value::Flag(true), true)));

            what_a_key_says(
                ui,
                &bench.speaking,
                key,
                (&given, is_marked),
                width_of_a_label(ui),
            );
        }

        if let Value::Text(files) = &value
            && alike
        {
            for file in files.lines() {
                if let Some(voices) = bench.files.voices_of(file) {
                    voices_of_a_file(ui, (file, voices), width_of_a_label(ui));
                }
            }
        }

        if let Some(playing) = playing {
            playing.field(ui, part, field);
        }

        to.map(|value| {
            Outcome::Changed(Change {
                part: part.name,
                field: field.name.to_owned(),
                value,
            })
        })
        .or(goes_to.map(Outcome::GoesTo))
        .or(taken_back.map(Outcome::TakesBack))
    }

    fn plain(&self, ui: &mut Ui, told: &Told<'_>, bench: &Bench) -> Option<To> {
        let Self { part, field, .. } = self;
        let Told {
            value,
            alike,
            is_said,
            differs,
            whole,
        } = *told;

        ui.push_id((part.name, field.name), |ui| {
            ui.horizontal(|ui| {
                let named = label(ui, &self.said(), alike, is_said);

                let across = named.rect.with_max_x(ui.max_rect().right());
                let named = named.on_hover_ui(|ui| self.helps(ui));

                if !field.may_be_nothing {
                    let is_let_go = is_said
                        && !differs
                        && lets_go(
                            ui,
                            &self.said(),
                            named.rect,
                            ui.rect_contains_pointer(across),
                        );

                    let changed = self.edited(ui, value, whole, bench).map(To::This);

                    return if is_let_go {
                        Some(To::WhatIsUnsaid)
                    } else {
                        changed
                    };
                }

                let mut is_given = *value != Value::Nothing;

                let (ticked, room) = at_its_end(ui, look::BOX, |ui| {
                    look::tick(ui, &mut is_given, &format!("Set {}", field.name))
                        .on_hover_text("Set it here instead of leaving the default")
                        .changed()
                });

                if ticked {
                    return Some(if is_given {
                        To::This(unsaid(field.kind))
                    } else {
                        To::WhatIsUnsaid
                    });
                }

                beside_its_end(ui, room, |ui| {
                    if is_given {
                        self.edited(ui, value, whole, bench).map(To::This)
                    } else {
                        ui.add_space(look::SMALL);
                        ui.label(RichText::new("Default").color(look::DIM));

                        None
                    }
                })
            })
            .inner
        })
        .inner
    }

    fn driven(
        &self,
        ui: &mut Ui,
        (lane, at): (&Id, f64),
        (value, alike): (&Value, bool),
        whole: bool,
        bench: &Bench,
    ) -> (Option<Value>, bool) {
        let Self { part, field, .. } = self;

        ui.push_id((part.name, field.name), |ui| {
            ui.horizontal(|ui| {
                label(ui, &self.said(), alike, true).on_hover_ui(|ui| self.helps(ui));

                let (goes_to_the_lane, room) = at_its_end(ui, look::CONTROL, |ui| {
                    look::icon_button(ui, Icon::Key, &format!("{} set by {lane}", field.name))
                        .on_hover_text(format!(
                            "{lane} sets it. What is typed is a key at {}. Go to it",
                            told(at)
                        ))
                        .clicked()
                });
                let changed = beside_its_end(ui, room, |ui| self.edited(ui, value, whole, bench));

                (changed, goes_to_the_lane)
            })
            .inner
        })
        .inner
    }

    fn worn(
        &self,
        ui: &mut Ui,
        (style, is_said_here): (&Id, bool),
        value: &Value,
        whole: bool,
        bench: &Bench,
    ) -> (Option<To>, Option<Pressed>) {
        let Self { part, field, .. } = self;
        let colour = if is_said_here {
            look::TEXT
        } else {
            look::QUIET
        };

        ui.push_id((part.name, field.name), |ui| {
            ui.horizontal(|ui| {
                label_in(ui, &self.said(), colour).on_hover_ui(|ui| self.helps(ui));

                let mut is_given = *value != Value::Nothing;
                let width = if field.may_be_nothing {
                    look::BOX + look::SMALL + look::CONTROL
                } else {
                    look::CONTROL
                };

                let ((is_ticked, pressed), room) = at_its_end(ui, width, |ui| {
                    ui.spacing_mut().item_spacing.x = look::SMALL;

                    let is_ticked = field.may_be_nothing
                        && look::tick(ui, &mut is_given, &format!("Set {}", field.name))
                            .on_hover_text("Without it, nothing is said in place of the style")
                            .changed();

                    (is_ticked, worn::button(ui, field.name, style, is_said_here))
                });
                let changed = beside_its_end(ui, room, |ui| {
                    if *value == Value::Nothing {
                        ui.add_space(look::SMALL);
                        ui.label(RichText::new("Nothing").color(look::DIM));

                        None
                    } else {
                        self.edited(ui, value, whole, bench)
                    }
                });

                let to = if pressed == Some(Pressed::LeavesItToTheStyle) {
                    Some(To::WhatIsUnsaid)
                } else if is_ticked {
                    Some(To::This(if is_given {
                        unsaid(field.kind)
                    } else {
                        Value::Nothing
                    }))
                } else {
                    changed.map(To::This)
                };

                (to, pressed)
            })
            .inner
        })
        .inner
    }
}

fn lets_go(ui: &mut Ui, field: &str, label: Rect, is_seen: bool) -> bool {
    let within = Rect::from_center_size(
        pos2(label.right() - look::CONTROL * 0.5, label.center().y),
        Vec2::splat(look::CONTROL),
    );

    look::icon_seen_when(ui, within, (Icon::Undo, &format!("Reset {field}")), is_seen)
        .on_hover_text("Back to what it is unless it is set")
        .clicked()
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

    let edited = Edited {
        part,
        name,
        said: &look::spoken(name),
        kind: kind_of(value),
        usual: None,
        whole: false,
    };

    ui.push_id((part, name), |ui| {
        ui.horizontal(|ui| {
            match given {
                Given::ByTheScene { alike } => label(ui, &look::spoken(name), alike, true),

                Given::ByTheScript => label_in(ui, &look::spoken(name), look::QUIET)
                    .on_hover_text("As the script has it"),

                Given::ToNoOne => label_in(ui, &look::spoken(name), look::WARNING)
                    .on_hover_text("The script has no variable of this name"),
            };

            if given == Given::ByTheScript {
                return edited.show(ui, value, bench);
            }

            let (is_let_go, room) = at_its_end(ui, look::CONTROL, |ui| {
                look::icon_button(ui, Icon::Remove, &format!("Leave {name} to the script"))
                    .on_hover_text("Leave it to the script")
                    .clicked()
            });

            if is_let_go {
                return Some(Value::Nothing);
            }

            beside_its_end(ui, room, |ui| edited.show(ui, value, bench))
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
        Value::Texts(_) => Kind::Names,
    }
}

fn groups_offered<'a>(firsts: &[&'a str], bench: &'a Bench) -> Vec<&'a str> {
    let own = bench
        .document
        .iter()
        .flat_map(|document| document.sound_groups().own());

    firsts.iter().copied().chain(own).collect()
}

fn unsaid(kind: Kind) -> Value {
    match kind {
        Kind::Flag => Value::Flag(true),

        Kind::Number { least, most, .. } if least > 0.0 => {
            Value::Number((least * most).sqrt().round().clamp(least, most))
        }

        Kind::Number { least, most, .. } => Value::Number(0.0_f64.clamp(least, most)),
        Kind::Place | Kind::Turn => Value::Three([0.0; 3]),
        Kind::Size | Kind::Colour | Kind::Channels { .. } => Value::Three([1.0; 3]),

        Kind::Text | Kind::Files | Kind::Entity | Kind::Entities | Kind::Keys => {
            Value::Text(String::new())
        }

        Kind::OneOf(choices) | Kind::Group(choices) => {
            Value::Text(choices.first().copied().unwrap_or("").to_owned())
        }

        Kind::Names => Value::Texts(Vec::new()),
    }
}

fn speed_at(number: f64, least: f64, most: f64) -> f64 {
    let by_range = (most - least) / 400.0;
    let by_size = number.abs() * 0.01;

    by_size.max(0.005).min(by_range)
}

pub fn written(number: f64) -> String {
    egui::emath::format_with_decimals_in_range(number, 0..=DIGITS_SHOWN)
}

pub fn after_a_number(unit: &str) -> String {
    if unit.is_empty() || unit == "°" || unit == "×" {
        unit.to_owned()
    } else {
        format!(" {unit}")
    }
}

fn dragged<'a>(number: &'a mut f64, least: f64, most: f64, unit: &str) -> DragValue<'a> {
    let spaced = after_a_number(unit);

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
    (said, names): (&str, [&str; 3]),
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

            response
                .accessible_name(format!("{said} {}", names[axis]))
                .on_hover_text(format!("{}  {part}", names[axis]));
        }

        (three != held).then_some(three)
    };

    if stacked {
        ui.vertical(draw).inner
    } else {
        ui.horizontal(draw).inner
    }
}

struct Edited<'a> {
    part: &'a str,
    name: &'a str,
    said: &'a str,
    kind: Kind,
    usual: Option<[f64; 2]>,
    whole: bool,
}

const A_TOOL: &str = "a tool of one's own";
const CHANNELS: [&str; 3] = ["Red", "Green", "Blue"];
const TURNS: [&str; 3] = ["Bearing", "Pitch", "Roll"];
const HALF_A_TURN: f64 = 180.0;

fn from_zero_to(held: f64, [low, high]: [f64; 2]) -> [f32; 2] {
    let share = |of: f64| ((of - low) / (high - low)).clamp(0.0, 1.0) as f32;

    [share(0.0_f64.clamp(low, high)), share(held)]
}

impl Edited<'_> {
    fn a_number(&self, ui: &mut Ui, held: f64, unit: &str, limits: [f64; 2]) -> Option<Value> {
        let Self { usual, whole, .. } = *self;
        let [least, most] = limits;
        let width = ui.available_width();
        let mut number = held;

        let drag = dragged(&mut number, least, most, unit);
        let drag = match usual {
            Some([low, high]) => drag.speed((high - low) / f64::from(width.max(1.0))),
            None if whole => drag.speed(0.05),
            None => drag,
        };
        let drag = if whole { drag.max_decimals(0) } else { drag };

        let response = match usual {
            Some(usual) => look::number_between(ui, width, from_zero_to(held, usual), drag),
            None => look::number(ui, width, drag),
        };

        response
            .changed()
            .then_some(Value::Number(if whole { number.round() } else { number }))
    }

    fn one_of(&self, ui: &mut Ui, held: &str, choices: &[&str]) -> Option<Value> {
        let mut picked = None;

        let mut offers = |ui: &mut Ui, choice: &str| {
            if look::toggle(ui, held == choice, look::spoken(choice)).clicked() && held != choice {
                picked = Some(Value::Text(choice.to_owned()));
            }
        };

        if look::fit_beside_each_other(ui, choices.iter().map(|choice| look::spoken(choice))) {
            look::segments(ui, |ui| {
                for choice in choices {
                    offers(ui, choice);
                }
            });

            return picked;
        }

        ui.spacing_mut().button_padding.x = look::SMALL;

        ComboBox::from_id_salt("choice")
            .icon(look::chevron)
            .width(ui.available_width())
            .truncate()
            .selected_text(look::spoken(held))
            .show_ui(ui, |ui| {
                for choice in choices {
                    offers(ui, choice);
                }
            });

        picked
    }

    fn show(&self, ui: &mut Ui, value: &Value, bench: &Bench) -> Option<Value> {
        ui.name_inputs(self.said, |ui| self.shows(ui, value, bench))
    }

    fn shows(&self, ui: &mut Ui, value: &Value, bench: &Bench) -> Option<Value> {
        let Self {
            part, name, kind, ..
        } = *self;

        match (kind, value) {
            (Kind::Flag, Value::Flag(flag)) => {
                let mut flag = *flag;

                look::switch(ui, &mut flag, self.said)
                    .changed()
                    .then_some(Value::Flag(flag))
            }

            (Kind::Number { least, most, unit }, Value::Number(held)) => {
                self.a_number(ui, *held, unit, [least, most])
            }

            (Kind::Place, Value::Three(held)) => {
                three(ui, *held, [-FARTHEST, FARTHEST], (self.said, AXES)).map(Value::Three)
            }

            (Kind::Turn, Value::Three(held)) => {
                three(ui, *held, [-HALF_A_TURN, HALF_A_TURN], (self.said, TURNS)).map(Value::Three)
            }

            (Kind::Size, Value::Three(held)) => {
                three(ui, *held, [THINNEST, FARTHEST], (self.said, AXES)).map(Value::Three)
            }

            (Kind::Channels { least, most }, Value::Three(held)) => {
                three(ui, *held, [least, most], (self.said, CHANNELS)).map(Value::Three)
            }

            (Kind::Colour, Value::Three(held)) => {
                let opens = bench
                    .picks
                    .as_ref()
                    .is_some_and(|picks| picks.0 == part && picks.1 == name);

                picker::show(ui, *held, &bench.display, opens).map(Value::Three)
            }

            (Kind::OneOf(choices), Value::Text(held)) => self.one_of(ui, held, choices),

            (Kind::Group(firsts), Value::Text(held)) => {
                self.one_of(ui, held, &groups_offered(firsts, bench))
            }

            (Kind::Names, Value::Texts(held)) => any_of::names(ui, held, (part, name), bench),
            (Kind::Keys, Value::Text(held)) => keys(ui, held, bench),

            (_, Value::Text(held)) if part == Model::NAME && name == WEARS => {
                wears::show(ui, held, bench)
            }

            (Kind::Files | Kind::Entities, Value::Text(held)) => {
                any_of::show(ui, held, (part, name), kind, bench)
            }

            (_, Value::Text(held)) => {
                let files = names_a_file(part, name).map(|takes| FieldOfAFile {
                    of: match part {
                        Material::NAME => FieldOf::Material {
                            field: name.to_owned(),
                        },

                        VALUES => FieldOf::Value {
                            name: name.to_owned(),
                        },

                        NODE => FieldOf::Node,
                        OF_A_STORY => FieldOf::OfAStory,

                        _ => FieldOf::Part {
                            part: part.to_owned(),
                            field: name.to_owned(),
                        },
                    },
                    takes,
                });
                let called = if name == FILE && part != NODE {
                    look::spoken(part)
                } else {
                    self.said.to_owned()
                };

                text(
                    ui,
                    held,
                    &Offers {
                        files,
                        names: names_offered(bench, part, name),
                        entities: (kind == Kind::Entity)
                            .then_some(bench.document.as_ref())
                            .flatten()
                            .map(|document| &document.scene().entities),
                        is_a_key: is_a_key(part, name),
                        is_marked: (part, name) == (WORDS, KEY)
                            && bench
                                .document
                                .as_ref()
                                .zip(bench.foremost.as_ref())
                                .and_then(|(document, foremost)| {
                                    document.scene().entities.get(foremost)
                                })
                                .is_some_and(is_marked_words),
                        may_be_of_lines: may_be_of_lines(part, name),
                        called,
                    },
                    bench,
                )
            }

            _ => None,
        }
    }
}

fn name_of_a_row(ui: &mut Ui, row: &RowOfATool, said: &str) {
    let label = label(ui, said, true, true);

    label.widget_info(|| WidgetInfo::labeled(Role::Label, true, said));

    if !row.says.is_empty() {
        label.on_hover_text(&row.says);
    }
}

pub fn said_of_a_tool(ui: &mut Ui, row: &RowOfATool, said: &str) {
    ui.horizontal(|ui| {
        name_of_a_row(ui, row, &look::spoken(&row.name));
        ui.label(RichText::new(said).color(look::DIM));
    });
}

pub fn row_of_a_tool(ui: &mut Ui, row: &RowOfATool, value: &Value, bench: &Bench) -> Option<Value> {
    let said = look::spoken(&row.name);

    let (kind, whole) = match row.kind {
        KindOfARow::Number { least, most } | KindOfARow::Whole { least, most } => (
            Kind::Number {
                least,
                most,
                unit: "",
            },
            matches!(row.kind, KindOfARow::Whole { .. }),
        ),

        KindOfARow::Flag => (Kind::Flag, false),
        KindOfARow::Colour => (Kind::Colour, false),
        KindOfARow::Entity => (Kind::Entity, false),
        KindOfARow::Text | KindOfARow::OneOf(_) | KindOfARow::Chosen => (Kind::Text, false),
    };

    let edited = Edited {
        part: A_TOOL,
        name: "",
        said: &said,
        kind,
        usual: None,
        whole,
    };

    ui.horizontal(|ui| {
        name_of_a_row(ui, row, &said);

        match (&row.kind, value) {
            (KindOfARow::OneOf(choices), Value::Text(held)) => {
                let choices: Vec<&str> = choices.iter().map(String::as_str).collect();

                ui.name_inputs(&*said, |ui| edited.one_of(ui, held, &choices))
            }

            _ => edited.show(ui, value, bench),
        }
    })
    .inner
}

fn names_offered<'a>(bench: &'a Bench, part: &str, name: &str) -> Vec<&'a str> {
    if (part, name) == (Sets::NAME, WHICH_VALUE) {
        bench.shared.each().map(|(name, _)| name).collect()
    } else {
        bench.moves.names(part, name)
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
        .and_then(|key| Some((&key.lane, keys.get(key.within(&keys)?)?.clone())));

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
    let mut changed = key.clone();

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = look::SMALL;
        ui.horizontal(|ui| {
            ui.label(RichText::new("The key at").color(look::DIM));

            let moment = Edited {
                part: "",
                name: "moment",
                said: "Moment",
                kind: Kind::number(0.0, LONGEST_CUTSCENE, "s"),
                usual: None,
                whole: false,
            };

            if let Some(Value::Number(at)) = moment.show(ui, &Value::Number(key.at), bench) {
                changed.at = exact(at);
            }
        });

        let value = Edited {
            part: "",
            name: "value",
            said: "Value",
            kind,
            usual: None,
            whole: false,
        };

        if let Some(is) = value
            .show(ui, &key.is.value(), bench)
            .and_then(|value| Keyed::of(&value))
        {
            changed.is = is;
        }

        ui.name_inputs("How it goes on to the next key", |ui| {
            ComboBox::from_id_salt("way")
                .icon(look::chevron)
                .width(ui.available_width())
                .truncate()
                .selected_text(said_of_a_way(key.goes))
                .show_ui(ui, |ui| {
                    for way in key.goes.ways() {
                        if ui
                            .selectable_label(key.goes == way, said_of_a_way(way))
                            .clicked()
                        {
                            changed.goes = way;
                        }
                    }
                });
        });

        if let Onward::Bends(bend) = changed.goes {
            let mut handles = bend.handles();

            ui.horizontal(|ui| {
                for (handle, label) in HANDLES_NAMED.into_iter().enumerate() {
                    ui.label(RichText::new(label).color(look::DIM));

                    let given = look::number(
                        ui,
                        look::CONTROL * 2.0,
                        DragValue::new(&mut handles[handle])
                            .speed(0.01)
                            .range(range_of_a_handle(handle))
                            .max_decimals(3),
                    );

                    look::named_as(ui, &given, Role::SpinButton, label);
                }
            });

            let bent = Bend::held(handles);

            if bent != bend {
                changed.goes = Onward::Bends(bent);
            }
        }
    });

    let others: Vec<Key> = keys.iter().filter(|held| **held != key).cloned().collect();
    let is_free = others.iter().all(|other| other.at != changed.at);

    (changed != key && is_free).then(|| {
        let mut keys = Keyframes::default();

        for key in others.into_iter().chain([changed]) {
            keys.put(key);
        }

        Value::Text(keys.written())
    })
}

pub const fn kind_taken_as(takes: NamedAs) -> FileKind {
    match takes {
        NamedAs::Model => FileKind::Model,
        NamedAs::Sound => FileKind::Sound,
        NamedAs::Script => FileKind::Script,
        NamedAs::Picture => FileKind::Picture,
        NamedAs::Video => FileKind::Video,
        NamedAs::Font => FileKind::Font,
        NamedAs::Sky => FileKind::Sky,
        NamedAs::Table => FileKind::Table,
        NamedAs::Profile => FileKind::Profile,
        NamedAs::Material => FileKind::Material,
        NamedAs::Effect => FileKind::Effect,
        NamedAs::Shader => FileKind::Shader,
        NamedAs::Story => FileKind::Story,
    }
}

pub fn names_a_file(part: &str, field: &str) -> Option<FileKind> {
    match (part, field) {
        (VALUES, _) | (NODE, FILE) => Some(FileKind::Picture),
        (NODE, NAMES_AN_EFFECT) => Some(FileKind::Effect),
        (OF_A_STORY, VOICE) => Some(FileKind::Sound),
        (OF_A_STORY, PORTRAIT) => Some(FileKind::Picture),

        _ => laurus_runtime::names_a_file(part, field)
            .filter(|of| of.spelt != Spelt::BySlot)
            .map(|of| kind_taken_as(of.takes))
            .or_else(|| (field == FILE).then_some(FileKind::Model)),
    }
}

fn may_be_of_lines(part: &str, field: &str) -> bool {
    [
        ("flipbook", "clips"),
        ("line", "says"),
        ("navigates", "costs"),
        ("tilemap", "kinds"),
        ("tilemap", "tiles"),
        ("words", "given"),
        ("words", "says"),
    ]
    .contains(&(part, field))
}

struct Offers<'a> {
    files: Option<FieldOfAFile>,
    names: Vec<&'a str>,
    entities: Option<&'a BTreeMap<Id, Written>>,
    is_a_key: bool,
    is_marked: bool,
    may_be_of_lines: bool,
    called: String,
}

#[derive(Clone, Default)]
struct DroppedOn(Option<(FieldOfAFile, Vec<PathBuf>)>);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Opens {
    #[default]
    AMaterial,
    AnEffect,
    AStory,
    ItsCode,
    CodeToBeWritten,
}

#[derive(Clone, Default)]
struct OpensAFile(Opens, String);

#[derive(Clone, Default)]
struct ReplacesAFile(String);

impl Opens {
    const fn of(kind: FileKind, held: &str) -> Option<Self> {
        match (kind, held.is_empty()) {
            (FileKind::Material, false) => Some(Self::AMaterial),
            (FileKind::Effect, false) => Some(Self::AnEffect),
            (FileKind::Story, false) => Some(Self::AStory),
            (FileKind::Shader, false) => Some(Self::ItsCode),
            (FileKind::Shader, true) => Some(Self::CodeToBeWritten),
            _ => None,
        }
    }

    const fn glyph(self) -> Icon {
        match self {
            Self::AMaterial | Self::AnEffect | Self::AStory | Self::ItsCode => Icon::Edit,
            Self::CodeToBeWritten => Icon::Add,
        }
    }

    const fn said(self) -> &'static str {
        match self {
            Self::AMaterial => OPENS_THE_MATERIAL,
            Self::AnEffect => OPENS_THE_EFFECT,
            Self::AStory => OPENS_THE_STORY,
            Self::ItsCode => OPENS_ITS_CODE,
            Self::CodeToBeWritten => WRITES_ITS_CODE,
        }
    }
}

fn takes_what_is_dragged(
    ui: &Ui,
    offers: &Offers<'_>,
    bench: &Bench,
    within: Rect,
) -> Option<String> {
    let load = bench.dragging.over(ui, within)?;
    let sets = || Would::Do(Does::Sets(offers.called.clone()));

    let would = match (load, &offers.files, offers.entities) {
        (Load::File(_) | Load::Outside(_) | Load::Folder(_), Some(into), _) => load
            .refused_by_a_field_of(into.takes)
            .map_or_else(sets, Would::Not),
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
    let opens = offers
        .files
        .as_ref()
        .and_then(|into| Opens::of(into.takes, held));

    let room_for_a_choice =
        f32::from(u8::from(has_a_choice) + u8::from(opens.is_some())) * (look::CONTROL + look::GAP);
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
    let width = ui.available_width() - room_for_a_choice;

    if offers.may_be_of_lines {
        look::begins_a_line(ui, field, &mut typed);
    }

    let is_of_lines = typed.contains('\n');

    let response = if is_of_lines {
        look::lines(ui, field, &mut typed, width)
    } else {
        let edit = look::field(&mut typed)
            .id(field)
            .margin(margin)
            .desired_width(width);

        ui.add(if look::is_typed_in(ui, field) {
            edit
        } else {
            edit.layouter(&mut short)
        })
    };

    let hint = match (held.is_empty(), offers.may_be_of_lines) {
        _ if is_of_lines => String::new(),
        (true, true) => BEGINS_A_LINE.to_owned(),
        (false, true) => format!("{held}\n{BEGINS_A_LINE}"),
        (_, false) => held.to_owned(),
    };
    let response = if hint.is_empty() {
        response
    } else {
        response.on_hover_ui(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(hint);
        })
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

    if let Some(key) =
        keys.and_then(|keys| keys.taken(ui, &bench.speaking, &response, offers.is_marked))
    {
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

    if let Some(opens) = opens
        && look::icon_button(ui, opens.glyph(), opens.said())
            .on_hover_text(match opens {
                Opens::AMaterial => format!("Open {held} here"),
                Opens::AnEffect => format!("Open {held} in the Nodes pane"),
                Opens::AStory => format!("Open {held} in the Story pane"),
                Opens::ItsCode => format!("Open {held} in the Scripts pane"),
                Opens::CodeToBeWritten => WHAT_CODE_IS.to_owned(),
            })
            .clicked()
    {
        ui.data_mut(|data| data.insert_temp(Salt::NULL, OpensAFile(opens, held.to_owned())));
    }

    if let Some(into) = &offers.files {
        let kind = into.takes;
        let is_of_the_scene = matches!(
            into.of,
            FieldOf::Part { .. } | FieldOf::Among { .. } | FieldOf::Slot(_)
        );

        look::icon_menu(ui, Icon::More, "Choose a file", |ui| {
            ui.set_min_width(look::MENU);

            if is_of_the_scene && !held.is_empty() && ui.button(REPLACES_IT).clicked() {
                ui.data_mut(|data| {
                    data.insert_temp(Salt::NULL, ReplacesAFile(held.to_owned()));
                });
                ui.close();
            }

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

#[cfg(test)]
mod tests {
    use super::from_zero_to;

    #[test]
    fn a_number_is_filled_from_its_zero_or_from_the_end_nearest_to_it() {
        assert_eq!(from_zero_to(45.0, [-90.0, 90.0]), [0.5, 0.75]);
        assert_eq!(from_zero_to(-90.0, [-90.0, 90.0]), [0.5, 0.0]);
        assert_eq!(from_zero_to(3.0, [1.0, 5.0]), [0.0, 0.5]);
        assert_eq!(from_zero_to(900.0, [0.0, 100.0]), [0.0, 1.0]);
    }
}
